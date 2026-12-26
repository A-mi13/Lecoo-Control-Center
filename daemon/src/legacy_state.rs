//! Reads the bincode state file written by 0.5.x daemons (schema version 2).
//!
//! 0.6 switched the file to JSON. Without this an upgrade falls back to the
//! defaults, which drops the user's charge limit and, worse, turns telemetry
//! back on for somebody who had opted out.
//!
//! The format is frozen, so it is decoded by hand instead of keeping bincode
//! and a mirror of every old type around: each enum is a one-byte variant
//! index, and only the client id is wider than a byte.

use lecoo_types::{ec_types::*, settings::CurrentSettings};

const SCHEMA_V2: u8 = 2;

struct Cursor<'a>(&'a [u8]);

impl Cursor<'_> {
    fn u8(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// bincode varint: values up to 250 inline, else a width marker and LE bytes
    fn varint(&mut self) -> Option<u64> {
        let width = match self.u8()? {
            v @ 0..=250 => return Some(v as u64),
            251 => 2,
            252 => 4,
            253 => 8,
            _ => return None,
        };
        let mut value = 0;
        for i in 0..width {
            value |= (self.u8()? as u64) << (8 * i);
        }
        Some(value)
    }

    fn pick<T: Copy>(&mut self, variants: &[T]) -> Option<T> {
        variants.get(self.u8()? as usize).copied()
    }

    fn fan_mode(&mut self) -> Option<FanMode> {
        Some(match self.u8()? {
            0 => FanMode::Auto,
            1 => FanMode::Full,
            2 => FanMode::Turbo,
            3 => FanMode::Custom(self.u8()?),
            _ => return None,
        })
    }

    fn keyboard(&mut self) -> Option<KeyboardBacklightLevel> {
        Some(match self.u8()? {
            0 => KeyboardBacklightLevel::Off,
            1 => KeyboardBacklightLevel::Low,
            2 => KeyboardBacklightLevel::Medium,
            3 => KeyboardBacklightLevel::High,
            4 => KeyboardBacklightLevel::Custom(self.u8()?),
            _ => return None,
        })
    }

    fn breath(&mut self) -> Option<BreathConfig> {
        use {BreathBrightness as B, BreathDelay as D, BreathStep as S};
        const STEPS: &[S] = &[S::Slow, S::Medium, S::Fast, S::Instant];
        const DELAYS: &[D] = &[D::Ms15, D::Ms125, D::Ms250, D::Sec0_5, D::Sec1, D::Sec2, D::Sec4];

        Some(BreathConfig {
            max_brightness: self.pick(&[
                B::Max25Percent,
                B::Max50Percent,
                B::Max75Percent,
                B::Max100Percent,
            ])?,
            step_up:        self.pick(STEPS)?,
            step_down:      self.pick(STEPS)?,
            delay_at_max:   self.pick(DELAYS)?,
            delay_at_min:   self.pick(DELAYS)?,
        })
    }

    fn led(&mut self) -> Option<PowerLedMode> {
        Some(match self.u8()? {
            0 => PowerLedMode::Auto,
            1 => PowerLedMode::Custom(self.u8()?),
            2 => PowerLedMode::Animation(self.breath()?),
            _ => return None,
        })
    }

    fn charge(&mut self) -> Option<ChargeIntent> {
        Some(match self.u8()? {
            0 => ChargeIntent::Full,
            1 if self.bool()? => {
                ChargeIntent::Preserve(Some(ChargeRange { min: self.u8()?, max: self.u8()? }))
            }
            1 => ChargeIntent::Preserve(None),
            2 => ChargeIntent::Freeze,
            _ => return None,
        })
    }
}

/// None for anything that is not exactly a v2 file. The whole input has to be
/// consumed: a 0.4.x file has no version field, and its first byte can happen
/// to be 2, so the version alone proves nothing.
pub fn decode_v2(bytes: &[u8]) -> Option<CurrentSettings> {
    let mut c = Cursor(bytes);
    if c.u8()? != SCHEMA_V2 {
        return None;
    }

    let state = CurrentSettings {
        telemetry_enabled: c.bool()?,
        telemetry_client_id: c.varint()?,
        keyboard_backlight: c.keyboard()?,
        led_mode: c.led()?,
        power_profile: c.pick(&[PowerProfile::Silent, PowerProfile::Default, PowerProfile::Performance])?,
        charge: c.charge()?,
        fan_mode_cpu: c.fan_mode()?,
        fan_mode_gpu: c.fan_mode()?,
        ..CurrentSettings::default()
    };

    c.0.is_empty().then_some(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Laid out like a file taken from a real N155A running 0.5.0-beta (client id replaced)
    const REAL_FILE: &[u8] = &[
        0x02, 0x01, 0xFD, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x01, 0x01, 0x15, 0x01, 0x01, 0x01,
        0x46, 0x50, 0x00, 0x00,
    ];

    #[test]
    fn migrates_a_real_v2_file() {
        let s = decode_v2(REAL_FILE).expect("valid v2 file");
        assert!(s.telemetry_enabled);
        assert_eq!(s.telemetry_client_id, 0x1122334455667788);
        assert_eq!(s.keyboard_backlight, KeyboardBacklightLevel::Low);
        assert_eq!(s.led_mode, PowerLedMode::Custom(0x15));
        assert_eq!(s.power_profile, PowerProfile::Default);
        assert_eq!(s.charge, ChargeIntent::Preserve(Some(ChargeRange { min: 70, max: 80 })));
        assert_eq!(s.fan_mode_cpu, FanMode::Auto);
        assert_eq!(s.fan_mode_gpu, FanMode::Auto);
        // did not exist in v2, so they take the new defaults
        assert_eq!(s.overheat_alert_c, None);
    }

    #[test]
    fn keeps_a_telemetry_opt_out() {
        let mut bytes = REAL_FILE.to_vec();
        bytes[1] = 0;
        assert!(!decode_v2(&bytes).unwrap().telemetry_enabled);
    }

    #[test]
    fn migrates_variants_that_carry_data() {
        // kbd Custom(200), led PING, Performance, Freeze, fan Custom(120) / Turbo, id 7
        let bytes = [2, 1, 7, 4, 200, 2, 3, 3, 0, 0, 3, 2, 2, 3, 120, 2];
        let s = decode_v2(&bytes).expect("valid v2 file");
        assert_eq!(s.telemetry_client_id, 7);
        assert_eq!(s.keyboard_backlight, KeyboardBacklightLevel::Custom(200));
        assert_eq!(s.led_mode, PowerLedMode::Animation(BreathConfig::PING));
        assert_eq!(s.power_profile, PowerProfile::Performance);
        assert_eq!(s.charge, ChargeIntent::Freeze);
        assert_eq!(s.fan_mode_cpu, FanMode::Custom(120));
        assert_eq!(s.fan_mode_gpu, FanMode::Turbo);
    }

    /// 0.4.x: profile, kbd, fans, limit, led, telemetry, id. Performance encodes to 2,
    /// the same byte as the schema version.
    #[test]
    fn rejects_a_v1_file_that_starts_with_the_v2_version() {
        let bytes = [2, 1, 0, 0, 0, 0, 1, 0xFD, 1, 2, 3, 4, 5, 6, 7, 8];
        assert!(decode_v2(&bytes).is_none());
    }

    #[test]
    fn rejects_truncated_empty_and_padded_input() {
        for n in 0..REAL_FILE.len() {
            assert!(decode_v2(&REAL_FILE[..n]).is_none(), "accepted {n} bytes");
        }
        let mut padded = REAL_FILE.to_vec();
        padded.push(0);
        assert!(decode_v2(&padded).is_none());
    }
}
