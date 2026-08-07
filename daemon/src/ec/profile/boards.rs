use super::*;
use ipc::{ChargeIntent, ChargeRange, FanIndex, PowerProfile, SensorRole};

const PROFILE_MAP: &[(u8, PowerProfile)] = &[
    (1, PowerProfile::Silent),
    (2, PowerProfile::Default),
    (3, PowerProfile::Performance),
];

const N155A_FANS: &[FanSpec] = &[
    FanSpec {
        index: FanIndex::Cpu,
        rpm_msb: Addr::Ram(0x76),
        rpm_lsb: Addr::Ram(0x77),
        // Literal HRAM offset, NOT `FanIndex::Cpu as u16`: the enum used to
        // carry the address as its discriminant (Cpu = 0x4B), but the
        // discriminants were dropped upstream, so casting now yields 0.
        duty: Addr::Ram(0x4B),
        policy: Addr::Ram(0x4F),
        policy_auto: 0x00,
        policy_manual: 0x40,
        duty_full: 165,
        duty_max: 220,
    },
    FanSpec {
        index: FanIndex::Gpu,
        rpm_msb: Addr::Ram(0x79),
        rpm_lsb: Addr::Ram(0x7A),
        // Was `FanIndex::Gpu as u16` (formerly 0x4D). See the CPU fan above.
        duty: Addr::Ram(0x4D),
        policy: Addr::Ram(0x4E),
        policy_auto: 0x00,
        policy_manual: 0x40,
        duty_full: 165,
        duty_max: 220,
    },
];

const N155A_SENSORS: &[SensorSpec] = &[
    SensorSpec { role: SensorRole::Cpu, addr: Addr::Ram(0x70) },
    SensorSpec { role: SensorRole::Sys, addr: Addr::Ram(0x62) },
];

const N155A_PWM: PwmSpec = PwmSpec {
    bypass:     Addr::Ram(0x55),
    mux:        Addr::Reg(0x1610),
    prescaler:  Addr::Reg(0x1800),
    cycle:      Addr::Reg(0x1801),
    duty:       Addr::Reg(0x1802),
    clock_ctrl: Addr::Reg(0x1823),
};

const N155A_PRESETS: &[PresetSpec] = &[
    PresetSpec { name: "full",     intent: ChargeIntent::Full },
    PresetSpec { name: "desk",     intent: ChargeIntent::Preserve(Some(ChargeRange { min: 40, max: 50 })) },
    PresetSpec { name: "lifespan", intent: ChargeIntent::Preserve(Some(ChargeRange { min: 55, max: 60 })) },
    PresetSpec { name: "balanced", intent: ChargeIntent::Preserve(Some(ChargeRange { min: 70, max: 80 })) },
    PresetSpec { name: "high",     intent: ChargeIntent::Preserve(Some(ChargeRange { min: 90, max: 95 })) },
];

/// No custom range on this board, so "lifespan" maps directly to the firmware
/// policy instead of being silently downgraded from a range at call time.
const N161A_PRESETS: &[PresetSpec] = &[
    PresetSpec { name: "full",     intent: ChargeIntent::Full },
    PresetSpec { name: "lifespan", intent: ChargeIntent::Preserve(None) },
    PresetSpec { name: "hold",     intent: ChargeIntent::Freeze },
];

pub const N155A: BoardProfile = BoardProfile {
    id: "N155A",
    dmi: &["N155A"],
    hram_candidates: &[0xC400, 0xC000, 0x0400, 0x0000, 0xE000],

    fans: N155A_FANS,
    sensors: N155A_SENSORS,
    power: Some(PowerSpec { reg: Addr::Ram(0xB1), map: PROFILE_MAP }),
    battery: Some(BatterySpec {
        rsoc: Addr::Ram(0x93),
        charge_current: None,
    }),

    kbd: KbdOps::Levels {
        reg:            Addr::Banked(0x0F05),
        custom_val:     Addr::Reg(0x1806),
        bypass_timeout: Addr::Ram(0xA6),
        mux:            Addr::Reg(0x1614),
    },
    led: LedOps::PwmBreath {
        pwm: N155A_PWM,
        breath_en:    Addr::Reg(0x1850),
        breath_step:  Addr::Reg(0x1851),
        breath_delay: Addr::Reg(0x1852),
    },
    battery_leds: Some(BatteryLedsSpec {
        port: Addr::Reg(0x1601),
        orange_mask: 0x02,
        white_mask: 0x04,
        active_low: true,
    }),
    charge: ChargeOps::FlexiCharger {
        min: Addr::Ram(0xBC),
        max: Addr::Ram(0xBB),
        bounds: (20, 100),
        full_max: 0,
        freeze_verified: false,
    },
    charge_presets: N155A_PRESETS,
};

pub const N155C: BoardProfile = BoardProfile { id: "N155C", dmi: &["N155C"], ..N155A };

pub const N155D: BoardProfile = BoardProfile {
    id: "N155D",
    dmi: &["N155D"],
    // TODO(verify): 0x4F is also fan.Cpu.policy on this board, so LED bypass and
    // fan control write the same byte. Old candidates were 0x50 / 0x51 / 0x54.
    // Listed in KNOWN_CONFLICTS until confirmed on hardware.
    led: LedOps::PwmBreath {
        pwm: PwmSpec { bypass: Addr::Ram(0x4F), ..N155A_PWM },
        breath_en:    Addr::Reg(0x1850),
        breath_step:  Addr::Reg(0x1851),
        breath_delay: Addr::Reg(0x1852),
    },
    ..N155A
};

pub const N161A: BoardProfile = BoardProfile {
    id: "N161A",
    dmi: &["N161A"],
    kbd: KbdOps::PwmDuty { reg: Addr::Banked(0x1803) },
    charge: ChargeOps::PolicyByte {
        reg: Addr::Reg(0x0414),
        fw_thresholds: (61, 76),
        arm_below: 60,
        freeze_soc: (62, 84),
    },
    charge_presets: N161A_PRESETS,
    ..N155A
};

pub static PROFILES: &[&BoardProfile] = &[&N155A, &N155C, &N155D, &N161A];

pub fn detect(board_name: &str) -> Option<&'static BoardProfile> {
    PROFILES.iter().copied().find(|p| p.dmi.iter().any(|pat| board_name.contains(pat)))
}

pub fn by_id(id: &str) -> Option<&'static BoardProfile> {
    PROFILES.iter().copied().find(|p| p.id.eq_ignore_ascii_case(id))
}
