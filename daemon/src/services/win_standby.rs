//! Tells Modern Standby apart from hibernation and Fast Startup.
//!
//! The service control handler gets one and the same `Suspend` for all of them,
//! and may get none at all for Modern Standby (S0 low power idle, the only sleep
//! these laptops have). Kernel-Power does log the exact transition:
//!   506 - entering Modern Standby
//!   507 - leaving it
//!   42  - a real sleep transition: hibernation or a Fast Startup shutdown
//! so we subscribe to those records instead of guessing from the display state.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, mpsc::Sender};

use crate::services::InternalEvent;

type EvtHandle = isize;

const EVT_SUBSCRIBE_TO_FUTURE_EVENTS: u32 = 1;
const EVT_SUBSCRIBE_ACTION_DELIVER: i32 = 1;
const EVT_RENDER_EVENT_XML: u32 = 1;

const QUERY: &str = "*[System[Provider[@Name='Microsoft-Windows-Kernel-Power'] \
                     and (EventID=42 or EventID=506 or EventID=507)]]";

type Callback = unsafe extern "system" fn(action: i32, context: *const c_void, event: EvtHandle) -> u32;

#[link(name = "wevtapi")]
unsafe extern "system" {
    fn EvtSubscribe(
        session: EvtHandle,
        signal: *mut c_void,
        channel: *const u16,
        query: *const u16,
        bookmark: EvtHandle,
        context: *const c_void,
        callback: Option<Callback>,
        flags: u32,
    ) -> EvtHandle;

    fn EvtRender(
        context: EvtHandle,
        fragment: EvtHandle,
        flags: u32,
        buffer_size: u32,
        buffer: *mut c_void,
        buffer_used: *mut u32,
        property_count: *mut u32,
    ) -> i32;
}

static SENDER: OnceLock<Sender<InternalEvent>> = OnceLock::new();
static IN_STANDBY: AtomicBool = AtomicBool::new(false);

/// True between events 506 and 507
pub fn in_standby() -> bool {
    IN_STANDBY.load(Ordering::Relaxed)
}

/// A resume notification from the service manager. Normally 507 has cleared the
/// flag already, this covers a record that never arrived
pub fn mark_awake() {
    IN_STANDBY.store(false, Ordering::Relaxed);
}

/// Lives as long as the process: the handle is never closed on purpose.
pub fn watch(tx: Sender<InternalEvent>) {
    if SENDER.set(tx).is_err() {
        return;
    }
    if subscribe(on_event, EVT_SUBSCRIBE_TO_FUTURE_EVENTS) == 0 {
        // Only the sleep LED depends on it
        log::warn!("Modern Standby detection is unavailable: {}", std::io::Error::last_os_error());
    }
}

fn subscribe(callback: Callback, flags: u32) -> EvtHandle {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (channel, query) = (wide("System"), wide(QUERY));
    unsafe {
        EvtSubscribe(
            0,
            std::ptr::null_mut(),
            channel.as_ptr(),
            query.as_ptr(),
            0,
            std::ptr::null(),
            Some(callback),
            flags,
        )
    }
}

unsafe extern "system" fn on_event(action: i32, _context: *const c_void, event: EvtHandle) -> u32 {
    if action != EVT_SUBSCRIBE_ACTION_DELIVER {
        return 0;
    }
    let Some(id) = render(event).as_deref().and_then(event_id) else { return 0 };
    let Some(tx) = SENDER.get() else { return 0 };

    match id {
        506 => {
            IN_STANDBY.store(true, Ordering::Relaxed);
            let _ = tx.send(InternalEvent::StandbyEntered);
        }
        507 => {
            IN_STANDBY.store(false, Ordering::Relaxed);
            let _ = tx.send(InternalEvent::StandbyLeft);
        }
        // Dozing off from standby into hibernation
        42 if IN_STANDBY.swap(false, Ordering::Relaxed) => {
            let _ = tx.send(InternalEvent::SystemHibernating);
        }
        _ => {}
    }
    0
}

/// The event handle belongs to the subscription, it must not be closed here
fn render(event: EvtHandle) -> Option<String> {
    let mut buf = vec![0u16; 4096];
    let (mut used, mut props) = (0u32, 0u32);

    for _ in 0..2 {
        let size = (buf.len() * 2) as u32;
        let ok = unsafe {
            EvtRender(0, event, EVT_RENDER_EVENT_XML, size, buf.as_mut_ptr().cast(), &mut used, &mut props)
        };
        if ok != 0 {
            let len = (used as usize / 2).min(buf.len());
            return Some(String::from_utf16_lossy(&buf[..len]));
        }
        // Too small: `used` holds the size it wants
        if (used as usize) <= buf.len() * 2 {
            return None;
        }
        buf.resize((used as usize).div_ceil(2), 0);
    }
    None
}

/// `<EventID>506</EventID>`, older providers add a Qualifiers attribute
fn event_id(xml: &str) -> Option<u32> {
    let tail = &xml[xml.find("<EventID")?..];
    let value = &tail[tail.find('>')? + 1..];
    value[..value.find('<')?].trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn reads_the_event_id_from_rendered_xml() {
        let xml = "<Event xmlns='x'><System><Provider Name='Microsoft-Windows-Kernel-Power' Guid='{0}'/>\
                   <EventID>506</EventID><Version>4</Version></System></Event>";
        assert_eq!(event_id(xml), Some(506));
        assert_eq!(event_id("<EventID Qualifiers='0'>42</EventID>"), Some(42));
        assert_eq!(event_id("<EventID>"), None);
        assert_eq!(event_id("<Event/>"), None);
    }

    static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    unsafe extern "system" fn collect(action: i32, _: *const c_void, event: EvtHandle) -> u32 {
        if action == EVT_SUBSCRIBE_ACTION_DELIVER {
            SEEN.lock().unwrap().push(render(event).as_deref().and_then(event_id).unwrap_or(0));
        }
        0
    }

    /// Replays the machine's own log through the real API. Needs a laptop that
    /// has slept at least once, so it's not for CI:
    /// `cargo test -p lecoo-ec-daemon replays -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn replays_the_real_system_log() {
        const START_AT_OLDEST: u32 = 2;
        assert_ne!(subscribe(collect, START_AT_OLDEST), 0, "{}", std::io::Error::last_os_error());
        std::thread::sleep(std::time::Duration::from_secs(5));

        let seen = SEEN.lock().unwrap();
        println!("{} events, last: {:?}", seen.len(), &seen[seen.len().saturating_sub(12)..]);
        assert!(seen.contains(&506) && seen.contains(&507));
        assert!(seen.iter().all(|id| [42, 506, 507].contains(id)));
    }
}
