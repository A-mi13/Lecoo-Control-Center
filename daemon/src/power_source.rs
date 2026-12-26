//! Switches the power profile when the charger is plugged in or pulled out.
//!
//! Acts on the change only. Windows repeats its power status event for every
//! battery percent, and reacting to each of those would keep overriding a
//! profile the user picked by hand.

use std::sync::{Mutex, PoisonError};

use lecoo_types::{ec_types::PowerProfile, settings::CurrentSettings};

use crate::ec::{self, EcDevice};
use crate::handlers::{self, DaemonState};

static LAST_AC: Mutex<Option<bool>> = Mutex::new(None);

/// True if the source differs from the last one seen
fn changed(last: &mut Option<bool>, ac: bool) -> bool {
    last.replace(ac) != Some(ac)
}

fn wanted(state: &CurrentSettings, ac: bool) -> Option<PowerProfile> {
    if ac { state.profile_on_ac } else { state.profile_on_battery }
}

/// Call with every power event
pub fn on_event(ec: &EcDevice, ac: bool) {
    if changed(&mut LAST_AC.lock().unwrap_or_else(PoisonError::into_inner), ac) {
        apply(ec, ac);
    }
}

/// Startup and wake-up: the charger may have been moved while nobody was looking
pub fn sync(ec: &EcDevice) {
    if let Some(ac) = crate::services::ac_online() {
        on_event(ec, ac);
    }
}

/// The user has just changed the rule, so follow it right away
pub fn apply_now(ec: &EcDevice) {
    if let Some(ac) = crate::services::ac_online() {
        *LAST_AC.lock().unwrap_or_else(PoisonError::into_inner) = Some(ac);
        apply(ec, ac);
    }
}

fn apply(ec: &EcDevice, ac: bool) {
    if ec.profile.power.is_none() {
        return;
    }
    let Ok(mut state) = handlers::get_state() else { return };
    let Some(profile) = wanted(&state, ac) else { return };
    if state.power_profile == profile {
        return;
    }

    match ec::apply_power_profile(ec, &profile) {
        Ok(_) => {
            log::info!("{} power, profile {profile}", if ac { "AC" } else { "Battery" });
            state.power_profile = profile;
            let _ = state.save();
        }
        Err(e) => log::warn!("Profile for the power source not applied: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_status_events_are_not_a_change() {
        let mut last = None;
        assert!(changed(&mut last, true));
        assert!(!changed(&mut last, true));
        assert!(changed(&mut last, false));
        assert!(!changed(&mut last, false));
    }

    #[test]
    fn a_source_without_a_rule_is_left_alone() {
        let state = CurrentSettings {
            profile_on_battery: Some(PowerProfile::Silent),
            ..CurrentSettings::default()
        };
        assert_eq!(wanted(&state, true), None);
        assert_eq!(wanted(&state, false), Some(PowerProfile::Silent));
    }
}
