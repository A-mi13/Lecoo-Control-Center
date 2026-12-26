//! Switches the power profile when the charger is plugged in or pulled out.
//!
//! Acts on the change only. Windows repeats its power status event for every
//! battery percent, and reacting to each of those would keep overriding a
//! profile the user picked by hand.

use std::sync::{Mutex, PoisonError};

use lecoo_types::{ec_types::PowerProfile, settings::CurrentSettings};

use crate::ec::{self, EcDevice};
use crate::handlers;

static LAST_AC: Mutex<Option<bool>> = Mutex::new(None);

fn wanted(state: &CurrentSettings, ac: bool) -> Option<PowerProfile> {
    if ac { state.profile_on_ac } else { state.profile_on_battery }
}

/// Call with every power event
pub fn on_event(ec: &EcDevice, ac: bool) {
    let mut last = LAST_AC.lock().unwrap_or_else(PoisonError::into_inner);
    // Only remembered once it worked, so the next event retries a failed switch
    if *last != Some(ac) && apply(ec, ac) {
        *last = Some(ac);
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
    *LAST_AC.lock().unwrap_or_else(PoisonError::into_inner) = None;
    sync(ec);
}

/// False if the profile could not be written. Always written, without comparing
/// to the saved one first: a hotkey may have changed the EC behind our back.
fn apply(ec: &EcDevice, ac: bool) -> bool {
    if ec.profile.power.is_none() {
        return true;
    }
    let Ok(mut state) = handlers::get_state() else {
        return false;
    };
    let Some(profile) = wanted(&state, ac) else {
        return true;
    };

    if let Err(e) = ec::apply_power_profile(ec, &profile) {
        log::warn!("Profile for the power source not applied: {e}");
        return false;
    }
    log::info!("{} power, profile {profile}", if ac { "AC" } else { "Battery" });
    if state.power_profile != profile {
        state.power_profile = profile;
        handlers::persist(&state);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
