use anyhow::{Context, Result, bail};

use libloading::{Library, Symbol};

type IsDriverOpenFn = unsafe extern "system" fn() -> u32;
type Out32Fn = unsafe extern "system" fn(port: i32, data: i32);
type Inp32Fn = unsafe extern "system" fn(port: i32) -> u8;

use windows_service::{
    service::{Service, ServiceAccess, ServiceState},
    service_manager::{ServiceManager, ServiceManagerAccess},
};

use std::{
    thread,
    time::{Duration, Instant},
};

const INPOUT_SERVICE_NAME: &str = "inpoutx64";
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_SERVICE_ALREADY_RUNNING: i32 = 1056;

/// How many times we try to load inpoutx64.dll and open its kernel driver.
/// `ensure_ready` covers a stopped or starting driver service, but a service
/// that reports RUNNING can still refuse the first open on a cold boot. A
/// failed open is final for that loaded copy of the DLL (see `try_open`).
const OPEN_ATTEMPTS: u32 = 10;
const OPEN_BACKOFF: Duration = Duration::from_secs(1);

pub struct RawPortIo {
    _lib:    Library,
    #[allow(unused)]
    is_open: IsDriverOpenFn,
    out32:   Out32Fn,
    inp32:   Inp32Fn,
}

/// Retry `attempt` up to `attempts` times, sleeping `backoff` (via `sleep`)
/// between failures. The first attempt fires immediately so the happy path is
/// never slowed down. Each failure is reported through `on_retry` (so callers
/// can log it) and the final error is returned verbatim once attempts run out.
///
/// Pulled out of `RawPortIo::new` so the retry policy itself is testable
/// without a real DLL or a real kernel driver (see the tests below).
fn retry_with_backoff<T, F, R, S>(
    attempts: u32,
    backoff: Duration,
    mut attempt: F,
    mut on_retry: R,
    mut sleep: S,
) -> Result<T>
where
    F: FnMut(u32) -> Result<T>,
    R: FnMut(u32, &anyhow::Error),
    S: FnMut(Duration),
{
    let total = attempts.max(1);
    let mut last_err = None;
    for i in 1..=total {
        match attempt(i) {
            Ok(v) => return Ok(v),
            Err(e) => {
                if i < total {
                    on_retry(i, &e);
                    sleep(backoff);
                }
                last_err = Some(e);
            }
        }
    }
    Err(last_err.expect("at least one attempt always runs"))
}

impl RawPortIo {
    pub fn new() -> Result<Self> {
        retry_with_backoff(
            OPEN_ATTEMPTS,
            OPEN_BACKOFF,
            |attempt| Self::try_open(attempt),
            |attempt, err| {
                log::warn!(
                    "InpOut driver not ready on attempt {attempt}/{OPEN_ATTEMPTS} \
                     ({err:#}); retrying in {}s",
                    OPEN_BACKOFF.as_secs()
                );
            },
            std::thread::sleep,
        )
        .map_err(|err| {
            log::error!(
                "InpOut driver failed to open after {OPEN_ATTEMPTS} attempts: {err:#}"
            );
            err
        })
    }

    /// A single load-and-open attempt.
    ///
    /// inpoutx64.dll opens its kernel driver from `DllMain` at
    /// `DLL_PROCESS_ATTACH` (i.e. when the library is loaded), not on every
    /// `IsInpOutDriverOpen()` call. So if the open failed because the driver
    /// wasn't up yet, calling `IsInpOutDriverOpen()` again on the *same* loaded
    /// library would keep returning 0 — the open is never re-attempted. The
    /// fix is to drop the `Library` (libloading's `Drop` calls `FreeLibrary`,
    /// which on the last reference unloads the DLL and runs `DLL_PROCESS_DETACH`)
    /// and `Library::new` it again on the next attempt, which triggers a fresh
    /// `LoadLibrary` → `DllMain` → a brand-new open against the (by now hopefully
    /// running) driver. That is why each retry lives entirely inside this
    /// function: the `Library` is constructed and, on failure, dropped here.
    fn try_open(_attempt: u32) -> Result<Self> {
        // The driver service may simply be stopped: start it before loading the
        // DLL, whose DllMain only gets one shot at opening the device.
        Self::ensure_ready()?;

        unsafe {
            let lib = Library::new("inpoutx64.dll").map_err(|_| {
                anyhow::anyhow!("Failed to load inpoutx64.dll. Ensure it's placed next to daemon.exe.")
            })?;

            let is_open_sym: Symbol<IsDriverOpenFn> = lib
                .get(b"IsInpOutDriverOpen\0")
                .context("IsInpOutDriverOpen export not found in DLL")?;
            let out32_sym: Symbol<Out32Fn> = lib.get(b"Out32\0").context("Out32 export not found in DLL")?;
            let inp32_sym: Symbol<Inp32Fn> = lib.get(b"Inp32\0").context("Inp32 export not found in DLL")?;

            let is_open = *is_open_sym;
            let out32 = *out32_sym;
            let inp32 = *inp32_sym;

            if is_open() == 0 {
                // Dropping `lib` here (end of scope on the error path) unloads
                // the DLL so the next attempt re-runs DllMain and re-opens the
                // driver from scratch.
                bail!("InpOut driver failed to open. Try running as Administrator.");
            }

            Ok(Self { _lib: lib, is_open, out32, inp32 })
        }
    }

    fn ensure_ready() -> Result<()> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;

        let service = match manager
            .open_service(INPOUT_SERVICE_NAME, ServiceAccess::QUERY_STATUS | ServiceAccess::START)
        {
            Ok(service) => service,
            Err(error) => {
                if let windows_service::Error::Winapi(winapi_error) = &error {
                    if winapi_error.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST) {
                        return Ok(());
                    }
                }
                return Err(error.into());
            }
        };
        let status = service.query_status()?;

        match status.current_state {
            ServiceState::Running => {
                return Ok(());
            }
            ServiceState::StartPending => {
                Self::wait_until_running(&service)?;
                return Ok(());
            }
            ServiceState::Stopped => {
                Self::start_service(&service)?;
                Self::wait_until_running(&service)?;
                return Ok(());
            }
            ServiceState::StopPending => {
                Self::wait_until_stopped(&service)?;
                Self::start_service(&service)?;
                Self::wait_until_running(&service)?;
                return Ok(());
            }
            state => {
                bail!("Unexpected inpoutx64 service state: {state:?}");
            }
        }
    }

    fn wait_until_running(service: &Service) -> Result<()> {
        let timeout = Duration::from_secs(10);
        let started_at = Instant::now();

        loop {
            let status = service.query_status()?;

            match status.current_state {
                ServiceState::Running => return Ok(()),
                ServiceState::StartPending => {
                    if started_at.elapsed() >= timeout {
                        bail!("Timed out waiting for inpoutx64 to start");
                    }

                    thread::sleep(Duration::from_millis(100));
                }
                state => {
                    bail!("inpoutx64 changed to unexpected state while starting: {state:?}");
                }
            }
        }
    }

    fn wait_until_stopped(service: &Service) -> Result<()> {
        let timeout = Duration::from_secs(10);
        let started_at = Instant::now();

        loop {
            let status = service.query_status()?;

            match status.current_state {
                ServiceState::Stopped => return Ok(()),
                ServiceState::StopPending => {
                    if started_at.elapsed() >= timeout {
                        bail!("Timed out waiting for inpoutx64 to stop");
                    }

                    thread::sleep(Duration::from_millis(100));
                }
                state => {
                    bail!("inpoutx64 changed to unexpected state while stopping: {state:?}");
                }
            }
        }
    }

    fn start_service(service: &Service) -> Result<()> {
        match service.start::<&str>(&[]) {
            Ok(()) => Ok(()),
            Err(error) => {
                if let windows_service::Error::Winapi(winapi_error) = &error {
                    if winapi_error.raw_os_error() == Some(ERROR_SERVICE_ALREADY_RUNNING) {
                        return Ok(());
                    }
                }

                return Err(error.into());
            }
        }
    }

    #[inline(always)]
    pub fn outb(&self, port: u16, val: u8) -> Result<()> {
        unsafe {
            (self.out32)(port as i32, val as i32);
        }
        Ok(())
    }

    #[inline(always)]
    pub fn inb(&self, port: u16) -> Result<u8> {
        unsafe { Ok((self.inp32)(port as i32)) }
    }
}

#[cfg(test)]
mod tests {
    use super::retry_with_backoff;
    use anyhow::{Result, anyhow, bail};
    use std::cell::RefCell;
    use std::time::Duration;

    #[test]
    fn first_attempt_succeeds_without_sleeping() {
        let slept = RefCell::new(Vec::<Duration>::new());
        let retried = RefCell::new(0u32);

        let out: Result<u32> = retry_with_backoff(
            10,
            Duration::from_secs(1),
            |_attempt| Ok(42),
            |_, _| *retried.borrow_mut() += 1,
            |d| slept.borrow_mut().push(d),
        );

        assert_eq!(out.unwrap(), 42);
        assert_eq!(*retried.borrow(), 0, "no retry callback on first success");
        assert!(slept.borrow().is_empty(), "happy path must not sleep");
    }

    #[test]
    fn succeeds_on_a_later_attempt() {
        // Fails the first two attempts (driver not up yet), then opens.
        let slept = RefCell::new(Vec::<Duration>::new());
        let retried = RefCell::new(Vec::<u32>::new());

        let out: Result<u32> = retry_with_backoff(
            10,
            Duration::from_millis(500),
            |attempt| {
                if attempt < 3 {
                    bail!("driver not open yet (attempt {attempt})")
                } else {
                    Ok(attempt)
                }
            },
            |attempt, _err| retried.borrow_mut().push(attempt),
            |d| slept.borrow_mut().push(d),
        );

        assert_eq!(out.unwrap(), 3, "succeeds on the 3rd attempt");
        assert_eq!(*retried.borrow(), vec![1, 2], "retry fired after attempts 1 and 2");
        assert_eq!(slept.borrow().len(), 2, "slept once between each failed attempt");
        assert!(slept.borrow().iter().all(|d| *d == Duration::from_millis(500)));
    }

    #[test]
    fn gives_up_and_returns_the_last_error() {
        let slept = RefCell::new(Vec::<Duration>::new());
        let retried = RefCell::new(0u32);

        let out: Result<u32> = retry_with_backoff(
            5,
            Duration::from_secs(1),
            |attempt| Err(anyhow!("never opens (attempt {attempt})")),
            |_, _| *retried.borrow_mut() += 1,
            |d| slept.borrow_mut().push(d),
        );

        let err = out.unwrap_err();
        assert!(err.to_string().contains("attempt 5"), "final error is the last one: {err}");
        assert_eq!(*retried.borrow(), 4, "5 attempts => 4 inter-attempt retries");
        assert_eq!(slept.borrow().len(), 4, "no sleep after the final failed attempt");
    }

    #[test]
    fn zero_attempts_is_clamped_to_one() {
        let retried = RefCell::new(0u32);
        let out: Result<u32> = retry_with_backoff(
            0,
            Duration::from_secs(1),
            |attempt| Err(anyhow!("boom {attempt}")),
            |_, _| *retried.borrow_mut() += 1,
            |_| {},
        );
        assert!(out.is_err());
        assert_eq!(*retried.borrow(), 0, "a single clamped attempt never triggers a retry");
    }
}
