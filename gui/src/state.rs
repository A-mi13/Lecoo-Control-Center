use lecoo_types::{caps::*, ec_types::*, settings::CurrentSettings};
use parking_lot::RwLock;
use std::sync::atomic::AtomicBool;
use tokio::sync::Notify;

use crate::prefs::ShellPrefs;

#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Telemetry {
    pub cpu_temp_c: f32,
    pub sys_temp_c: f32,
    pub cpu_fan_rpm: u32,
    pub gpu_fan_rpm: u32,
    /// Battery state-of-charge in percent (0..=100).
    pub battery_percent: u8,
    /// Gauge readings. None on boards without one, or if the read failed.
    pub battery: Option<BatteryView>,
    /// Charge intent as reported by the daemon, plus the thresholds actually
    /// in force. Replaces the old raw (min, max) pair.
    pub charge: ChargeState,
    /// AC adapter plugged in, as reported by Windows' GetSystemPowerStatus.
    /// None means the GUI couldn't query the OS this tick.
    pub ac_connected: Option<bool>,
    /// Seconds until the daemon ends a running fan boost.
    pub fan_boost_left_s: Option<u16>,
    pub timestamp_ms: u64,
}

/// Battery gauge readings with the derived values already worked out, so the
/// frontend doesn't repeat the maths in `lecoo_types::BatteryInfo`.
#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatteryView {
    /// Full capacity against the design one. The latter is a firmware constant
    /// on N155A rather than the real pack's, so this can come out above 100.
    pub health_pct: Option<f32>,
    pub cycles: u16,
    pub design_mah: u16,
    pub full_mah: u16,
    pub remaining_mah: u16,
    pub full_wh: f32,
    pub remaining_wh: f32,
    pub voltage_mv: u16,
    pub cell_mv: Option<u16>,
    /// Negative while discharging, 0 when idle.
    pub current_ma: i32,
    pub power_w: f32,
    /// Minutes until empty, or until the charge limit while charging.
    pub eta_min: Option<u32>,
}

impl BatteryView {
    pub fn new(b: &BatteryInfo, limit_max: u8) -> Self {
        // (0, 0) is how "no limit" is reported
        let stop_pct = if limit_max == 0 { 100 } else { limit_max };
        Self {
            health_pct: b.health_pct(),
            cycles: b.cycles,
            design_mah: b.design_mah,
            full_mah: b.full_mah,
            remaining_mah: b.remaining_mah,
            full_wh: b.full_wh(),
            remaining_wh: b.remaining_wh(),
            voltage_mv: b.voltage_mv,
            cell_mv: b.cell_mv(),
            current_ma: b.current_ma,
            power_w: b.power_w(),
            eta_min: b.eta_min(stop_pct),
        }
    }
}

/// Charge state for the UI. `desired` is what the user asked for, `effective`
/// is what the EC is currently honouring — they differ while a precondition is
/// unmet, in which case `pending` holds the daemon's reason verbatim.
#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChargeState {
    /// Intent key matching one of `CapabilitiesView::charge_presets[].key`.
    pub desired: String,
    pub effective: String,
    /// Thresholds in force: charging starts at <= min and stops at >= max.
    /// (0, 0) means no limit is applied.
    pub limit_min: u8,
    pub limit_max: u8,
    /// Why `desired` isn't in force yet, straight from the daemon. Meant to be
    /// shown as-is (tooltip / inline note), never parsed.
    pub pending: Option<String>,
}

/// The daemon's persisted settings, flattened for the frontend. Labels match
/// the string unions the pages already use, so a page can seed its controls
/// from the real hardware state instead of a hardcoded default.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// "Silent" | "Default" | "Performance".
    pub power_profile: String,
    /// Profiles to switch to with the power source, None leaves the current one.
    pub profile_on_ac: Option<String>,
    pub profile_on_battery: Option<String>,
    /// "Auto" | "Full" | "Turbo" | "Custom".
    pub fan_mode_cpu: String,
    pub fan_mode_gpu: String,
    /// Duty cycle for Custom fan modes; None for the preset modes.
    pub fan_duty_cpu: Option<u8>,
    pub fan_duty_gpu: Option<u8>,
    /// "Off" | "Low" | "Medium" | "High" | "Custom".
    pub keyboard_backlight: String,
    /// Raw level when keyboard_backlight is "Custom".
    pub keyboard_custom: Option<u8>,
    /// "Auto" | "Static" | "Animation" — named to match the LED page's modes.
    pub led_mode: String,
    /// Brightness when led_mode is "Static".
    pub led_static: Option<u8>,
    /// Config when led_mode is "Animation".
    pub led_config: Option<BreathConfig>,
    /// Same three fields for what the ring shows while the laptop sleeps.
    pub led_sleep_mode: String,
    pub led_sleep_static: Option<u8>,
    pub led_sleep_config: Option<BreathConfig>,
    /// CPU °C that turns on the LED alarm. None means it's off.
    pub overheat_alert_c: Option<u8>,
    /// The daemon's anonymous usage statistics, not the sensor readings.
    pub telemetry_enabled: bool,
    /// Charge intent key, matching `CapabilitiesView::charge_presets[].key`.
    pub charge: String,
}

impl From<&CurrentSettings> for SettingsView {
    fn from(s: &CurrentSettings) -> Self {
        fn fan(mode: &FanMode) -> (String, Option<u8>) {
            match mode {
                FanMode::Auto => ("Auto".into(), None),
                FanMode::Full => ("Full".into(), None),
                FanMode::Turbo => ("Turbo".into(), None),
                FanMode::Custom(d) => ("Custom".into(), Some(*d)),
            }
        }

        let (fan_mode_cpu, fan_duty_cpu) = fan(&s.fan_mode_cpu);
        let (fan_mode_gpu, fan_duty_gpu) = fan(&s.fan_mode_gpu);

        let (keyboard_backlight, keyboard_custom) = match s.keyboard_backlight {
            KeyboardBacklightLevel::Off => ("Off".to_string(), None),
            KeyboardBacklightLevel::Low => ("Low".to_string(), None),
            KeyboardBacklightLevel::Medium => ("Medium".to_string(), None),
            KeyboardBacklightLevel::High => ("High".to_string(), None),
            KeyboardBacklightLevel::Custom(v) => ("Custom".to_string(), Some(v)),
        };

        fn led(mode: &PowerLedMode) -> (String, Option<u8>, Option<BreathConfig>) {
            match mode {
                PowerLedMode::Auto => ("Auto".into(), None, None),
                PowerLedMode::Custom(v) => ("Static".into(), Some(*v), None),
                PowerLedMode::Animation(c) => ("Animation".into(), None, Some(*c)),
            }
        }

        let (led_mode, led_static, led_config) = led(&s.led_mode);
        let (led_sleep_mode, led_sleep_static, led_sleep_config) = led(&s.led_on_sleep);

        Self {
            power_profile: s.power_profile.to_string(),
            profile_on_ac: s.profile_on_ac.map(|p| p.to_string()),
            profile_on_battery: s.profile_on_battery.map(|p| p.to_string()),
            fan_mode_cpu,
            fan_mode_gpu,
            fan_duty_cpu,
            fan_duty_gpu,
            keyboard_backlight,
            keyboard_custom,
            led_mode,
            led_static,
            led_config,
            led_sleep_mode,
            led_sleep_static,
            led_sleep_config,
            overheat_alert_c: s.overheat_alert_c,
            telemetry_enabled: s.telemetry_enabled,
            charge: crate::ipc_client::intent_key(&s.charge),
        }
    }
}

/// What the connected board actually supports, flattened for the frontend so
/// the UI can gate controls instead of assuming our own hardware.
#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesView {
    pub board: String,
    pub daemon_version: String,
    /// One entry per fan the board exposes, in daemon order.
    pub fans: Vec<FanCapView>,
    /// Sensor roles present, lowercased ("cpu", "sys").
    pub sensors: Vec<String>,
    /// Power profiles this board accepts ("Silent"/"Default"/"Performance").
    pub power_profiles: Vec<String>,
    pub kbd_on_off: bool,
    pub kbd_levels: bool,
    pub kbd_custom: bool,
    pub led_on_off: bool,
    pub led_brightness: bool,
    pub led_animation: bool,
    pub battery_leds: bool,
    /// The board has a battery gauge, so `Telemetry::battery` will be filled.
    pub battery_info: bool,
    pub charge_supported: bool,
    /// Bounds for a user-defined range, when the board allows one at all.
    pub charge_custom_range: Option<(u8, u8)>,
    /// Charge presets already resolved by the daemon for this board. The GUI
    /// renders exactly these — it never maps a name to an intent itself.
    pub charge_presets: Vec<ChargePresetView>,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FanCapView {
    /// "cpu" or "gpu", matching FanIndex.
    pub index: String,
    pub duty_max: u8,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChargePresetView {
    /// Daemon-supplied preset name, used as the i18n lookup key.
    pub name: String,
    /// Opaque intent key to hand back to `set_charge_intent`.
    pub key: String,
    /// Threshold range for Preserve intents with an explicit range, so the UI
    /// can label the button without decoding the key.
    pub range: Option<(u8, u8)>,
}

impl From<&Capabilities> for CapabilitiesView {
    fn from(c: &Capabilities) -> Self {
        Self {
            board: c.board.clone(),
            daemon_version: c.daemon_version.clone(),
            fans: c
                .fans
                .iter()
                .map(|f| FanCapView {
                    index: match f.index {
                        FanIndex::Cpu => "cpu".into(),
                        FanIndex::Gpu => "gpu".into(),
                    },
                    duty_max: f.duty_max,
                })
                .collect(),
            sensors: c
                .sensors
                .iter()
                .map(|s| match s {
                    SensorRole::Cpu => "cpu".to_string(),
                    SensorRole::Sys => "sys".to_string(),
                })
                .collect(),
            power_profiles: c.power_profiles.iter().map(|p| p.to_string()).collect(),
            kbd_on_off: c.kbd.on_off,
            kbd_levels: c.kbd.levels,
            kbd_custom: c.kbd.custom,
            led_on_off: c.led.on_off,
            led_brightness: c.led.brightness,
            led_animation: c.led.animation,
            battery_leds: c.battery_leds,
            battery_info: c.battery_info,
            charge_supported: c.charge.supported,
            charge_custom_range: c.charge.custom_range,
            charge_presets: c
                .charge
                .presets
                .iter()
                .map(|(name, intent)| ChargePresetView {
                    name: name.clone(),
                    key: crate::ipc_client::intent_key(intent),
                    range: match intent {
                        ChargeIntent::Preserve(Some(r)) => Some((r.min, r.max)),
                        _ => None,
                    },
                })
                .collect(),
        }
    }
}

// `rename_all` renames the variants; fields inside a struct variant need
// `rename_all_fields`, otherwise `daemon_version` reaches the frontend in
// snake_case while Titlebar/Settings/DaemonOverlay all read `daemonVersion`.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    /// Empty version: connected, but capability discovery failed.
    Connected { daemon_version: String },
    /// The daemon runs, but refuses to touch this board's EC.
    Unsupported { board: String, chip: Option<String> },
    Error { message: String },
}

pub struct AppState {
    pub last_telemetry: RwLock<Option<Telemetry>>,
    pub connection: RwLock<ConnectionStatus>,
    pub last_connection_error: RwLock<Option<String>>,
    /// Board capabilities, fetched once per connection. None until the first
    /// successful handshake, and cleared when the daemon goes away so a
    /// different board can't inherit the previous one's capabilities.
    pub capabilities: RwLock<Option<CapabilitiesView>>,
    /// Notify the poller to skip its reconnect delay (user clicked "Retry
    /// now") or to wake up immediately after a paused interval.
    pub reconnect_signal: Notify,
    /// When true, the poller stops issuing IPC requests. Set by the GUI when
    /// the main window is hidden (close-to-tray) so we stop bothering the EC
    /// for a UI nobody is looking at — each EC read is a slow port-I/O call
    /// that can trigger an SMI.
    pub poll_paused: AtomicBool,
    /// Window and tray behaviour, loaded from disk before the window shows.
    pub shell_prefs: RwLock<ShellPrefs>,
    /// How often the poller pulls a telemetry sample, in milliseconds.
    /// Settable from the UI; the poller reads it after every tick so a
    /// change takes effect within the previous interval.
    pub poll_interval_ms: std::sync::atomic::AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            last_telemetry: RwLock::new(None),
            connection: RwLock::new(ConnectionStatus::Disconnected),
            last_connection_error: RwLock::new(None),
            capabilities: RwLock::new(None),
            reconnect_signal: Notify::new(),
            poll_paused: AtomicBool::new(false),
            shell_prefs: RwLock::new(ShellPrefs::default()),
            poll_interval_ms: std::sync::atomic::AtomicU64::new(3000),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Titlebar.tsx, Settings.tsx and DaemonOverlay.tsx all type the connected
    /// status as `{ kind: 'connected'; daemonVersion: [number, number] }`.
    /// `#[serde(rename_all = "camelCase")]` on an enum renames the *variants*,
    /// not the fields inside struct variants — that needs `rename_all_fields`.
    #[test]
    fn connection_status_field_matches_frontend_contract() {
        let s = ConnectionStatus::Connected {
            daemon_version: "0.6.0".into(),
        };
        let json = serde_json::to_value(&s).expect("serialize");
        assert!(
            json.get("daemonVersion").is_some(),
            "frontend reads status.daemonVersion, but Rust serialized: {json}"
        );
    }

    /// The LED page feeds `ledConfig` straight back into `set_led_mode`, so it
    /// has to keep the snake_case field names of the config itself.
    #[test]
    fn led_config_round_trips_through_the_settings_view() {
        let view = SettingsView::from(&CurrentSettings {
            led_mode: PowerLedMode::Animation(BreathConfig::PING),
            led_on_sleep: PowerLedMode::Custom(40),
            ..CurrentSettings::default()
        });
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["ledMode"], "Animation");
        assert_eq!(json["ledConfig"]["max_brightness"], "Max100Percent");
        assert_eq!(json["ledSleepMode"], "Static");
        assert_eq!(json["ledSleepStatic"], 40);
        let back: BreathConfig = serde_json::from_value(json["ledConfig"].clone()).unwrap();
        assert_eq!(back, BreathConfig::PING);
    }

    #[test]
    fn battery_eta_targets_the_charge_limit() {
        let info = BatteryInfo {
            design_mah: 5200,
            design_mv: 15400,
            full_mah: 5000,
            remaining_mah: 3000,
            voltage_mv: 16000,
            cycles: 12,
            current_ma: 1000,
            cells: 4,
        };
        // to 80% = 1000 mAh at 1 A, to 100% = 2000 mAh
        assert_eq!(BatteryView::new(&info, 80).eta_min, Some(60));
        assert_eq!(BatteryView::new(&info, 0).eta_min, Some(120));
        assert_eq!(BatteryView::new(&info, 80).cell_mv, Some(4000));
    }

    /// FanCapView is serialized with rename_all = "camelCase" like every other
    /// view type, so the field crosses the boundary as `dutyMax`.
    /// stores/capabilities.ts must declare it that way (it used to say
    /// `duty_max`, which silently read as undefined).
    #[test]
    fn fan_cap_field_matches_frontend_contract() {
        let f = FanCapView {
            index: "cpu".into(),
            duty_max: 220,
        };
        let json = serde_json::to_value(&f).expect("serialize");
        assert!(
            json.get("dutyMax").is_some(),
            "frontend reads fans[].dutyMax, but Rust serialized: {json}"
        );
    }
}
