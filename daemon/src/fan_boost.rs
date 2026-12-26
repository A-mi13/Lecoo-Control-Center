//! Fans at their maximum duty for a few minutes, then back to the saved mode.
//!
//! The timer lives here and not in the client on purpose: closing or crashing
//! the GUI must not leave the fans running flat out. The boost is never saved,
//! so a restarted daemon comes up with the user's own mode.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Result;
use lecoo_types::{
    ec_types::{FanIndex, FanMode},
    settings::CurrentSettings,
};

use crate::ec::{self, EcDevice};
use crate::handlers;

pub const MAX_SECONDS: u16 = 180;

const FANS: [FanIndex; 2] = [FanIndex::Cpu, FanIndex::Gpu];
const RESTORE_ATTEMPTS: u32 = 5;

/// Which boost is running. Every start gets its own number, so the timer of a
/// cancelled one recognises that it's no longer in charge.
#[derive(Default)]
struct Boost {
    last:    u32,
    running: Option<(u32, Instant)>,
}

impl Boost {
    fn start(&mut self, until: Instant) -> u32 {
        self.last = self.last.wrapping_add(1);
        self.running = Some((self.last, until));
        self.last
    }

    /// True if there was something to cancel
    fn cancel(&mut self) -> bool {
        self.running.take().is_some()
    }

    fn is_running(&self, id: u32) -> bool {
        self.running.is_some_and(|(running, _)| running == id)
    }

    /// True if `id` is still the one running, which ends it
    fn expire(&mut self, id: u32) -> bool {
        let mine = self.is_running(id);
        if mine {
            self.running = None;
        }
        mine
    }
}

static BOOST: Mutex<Boost> = Mutex::new(Boost { last: 0, running: None });

fn boost() -> MutexGuard<'static, Boost> {
    BOOST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts a boost or replaces the running one. 0 seconds ends it early.
///
/// The state lock is held from the bookkeeping to the last EC write, here and
/// everywhere else fans are set. Otherwise a mode picked, or a standby entered,
/// between the two would be overwritten by whoever writes the EC last, for good.
pub fn run(ec: &'static EcDevice, seconds: u16) -> Result<()> {
    let state = handlers::get_state()?;
    if seconds == 0 {
        return if cancel() { apply_saved(ec, &state) } else { Ok(()) };
    }

    let duration = Duration::from_secs(seconds.min(MAX_SECONDS) as u64);
    let id = boost().start(Instant::now() + duration);

    let started = turbo(ec).and_then(|()| {
        std::thread::Builder::new()
            .name("fan-boost".into())
            .spawn(move || end_after(ec, id, duration))
            .map(|_| ())
            .map_err(Into::into)
    });
    if started.is_err() {
        cancel();
        let _ = apply_saved(ec, &state);
    }
    started
}

fn turbo(ec: &EcDevice) -> Result<()> {
    for fan in FANS.into_iter().filter(|f| ec.profile.fan(*f).is_some()) {
        ec::apply_fan_mode(ec, &fan, &FanMode::Turbo)?;
    }
    Ok(())
}

fn end_after(ec: &EcDevice, id: u32, duration: Duration) {
    std::thread::sleep(duration);
    for attempt in 1..=RESTORE_ATTEMPTS {
        let Ok(state) = handlers::get_state() else { return };
        // Checked every round: a new boost or a mode picked meanwhile takes over
        if !boost().is_running(id) {
            return;
        }
        match apply_saved(ec, &state) {
            Ok(()) => {
                boost().expire(id);
                return;
            }
            Err(e) => log::error!("Fan boost not ended, attempt {attempt}/{RESTORE_ATTEMPTS}: {e}"),
        }
        drop(state);
        std::thread::sleep(Duration::from_secs(1));
    }
    boost().expire(id);
}

/// None if there is no boost, rounded up so that it never shows 0 while running
pub fn seconds_left() -> Option<u16> {
    let (_, until) = boost().running?;
    Some(until.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u16)
}

/// Forgets the running boost without touching the fans, the caller sets them
/// and holds the state lock. True if there was one
pub fn cancel() -> bool {
    boost().cancel()
}

/// Tries every fan even if one fails. One that can't be put into its saved mode
/// goes to Auto: better the EC's own table than whatever duty was left there.
pub fn apply_saved(ec: &EcDevice, state: &CurrentSettings) -> Result<()> {
    let mut result = Ok(());
    for (fan, mode) in FANS.into_iter().zip([state.fan_mode_cpu, state.fan_mode_gpu]) {
        if ec.profile.fan(fan).is_some()
            && let Err(e) = ec::apply_fan_mode(ec, &fan, &mode)
        {
            if ec::apply_fan_mode(ec, &fan, &FanMode::Auto).is_ok() {
                log::warn!("{fan:?} fan: {e}, using Auto");
            } else {
                result = Err(e);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::Boost;
    use std::time::Instant;

    #[test]
    fn a_boost_expires_once() {
        let mut b = Boost::default();
        let id = b.start(Instant::now());
        assert!(b.expire(id));
        assert!(!b.expire(id));
        assert!(!b.cancel());
    }

    /// Otherwise the first timer would cut the second boost short
    #[test]
    fn a_restarted_boost_ignores_the_old_timer() {
        let mut b = Boost::default();
        let first = b.start(Instant::now());
        let second = b.start(Instant::now());
        assert!(!b.expire(first));
        assert!(b.expire(second));
    }

    /// The user picked a mode meanwhile, the timer must not override it
    #[test]
    fn a_cancelled_boost_does_not_restore_anything() {
        let mut b = Boost::default();
        let id = b.start(Instant::now());
        assert!(b.cancel());
        assert!(!b.expire(id));
    }
}
