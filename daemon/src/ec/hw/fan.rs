use super::EcDevice;
use anyhow::{Result, bail};
use lecoo_types::ec_types::{FanIndex, FanMode};

/// What the EC itself runs an idle N155A at in Auto, about 2400 rpm. A fixed duty
/// ignores the temperature, so anything below that, a stopped fan included, only
/// makes sense for overheating the laptop
pub const MIN_CUSTOM_DUTY: u8 = 56;

pub fn apply_fan_mode(ec: &EcDevice, fan: &FanIndex, mode: &FanMode) -> Result<()> {
    let Some(spec) = ec.profile.fan(*fan) else {
        bail!("Board {} has no {:?} fan", ec.profile.id, fan);
    };

    let (policy, duty) = match mode {
        FanMode::Auto => (spec.policy_auto, 0),
        FanMode::Full => (spec.policy_manual, spec.duty_full),
        FanMode::Turbo => (spec.policy_manual, spec.duty_max),
        FanMode::Custom(d) => {
            if *d > spec.duty_max {
                bail!("Requested fan duty cycle ({}) exceeds safe limit ({}).", d, spec.duty_max);
            }
            if *d < MIN_CUSTOM_DUTY {
                bail!("Requested fan duty cycle ({d}) is below the safe minimum ({MIN_CUSTOM_DUTY}).");
            }
            (spec.policy_manual, *d)
        }
    };

    ec.with_batch(|b| {
        b.write(spec.policy, policy)?;
        b.write(spec.duty, duty)
    })
}
