use parking_lot::RwLock;
use std::sync::atomic::AtomicBool;
use tokio::sync::Notify;

#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Telemetry {
    pub cpu_temp_c: f32,
    pub sys_temp_c: f32,
    pub cpu_fan_rpm: u32,
    pub gpu_fan_rpm: u32,
    /// Battery state-of-charge in percent (0..=100).
    pub battery_percent: u8,
    /// Charge intent as reported by the daemon, plus the thresholds actually
    /// in force. Replaces the old raw (min, max) pair.
    pub charge: ChargeState,
    /// AC adapter plugged in, as reported by Windows' GetSystemPowerStatus.
    /// None means the GUI couldn't query the OS this tick.
    pub ac_connected: Option<bool>,
    pub timestamp_ms: u64,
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
#[derive(Clone, Debug, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// "Silent" | "Default" | "Performance".
    pub power_profile: String,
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
    /// Charge intent key, matching `CapabilitiesView::charge_presets[].key`.
    pub charge: String,
}

impl From<&ipc::CurrentSettings> for SettingsView {
    fn from(s: &ipc::CurrentSettings) -> Self {
        fn fan(mode: &ipc::FanMode) -> (String, Option<u8>) {
            match mode {
                ipc::FanMode::Auto => ("Auto".into(), None),
                ipc::FanMode::Full => ("Full".into(), None),
                ipc::FanMode::Turbo => ("Turbo".into(), None),
                ipc::FanMode::Custom(d) => ("Custom".into(), Some(*d)),
            }
        }

        let (fan_mode_cpu, fan_duty_cpu) = fan(&s.fan_mode_cpu);
        let (fan_mode_gpu, fan_duty_gpu) = fan(&s.fan_mode_gpu);

        let (keyboard_backlight, keyboard_custom) = match s.keyboard_backlight {
            ipc::KeyboardBacklightLevel::Off => ("Off".to_string(), None),
            ipc::KeyboardBacklightLevel::Low => ("Low".to_string(), None),
            ipc::KeyboardBacklightLevel::Medium => ("Medium".to_string(), None),
            ipc::KeyboardBacklightLevel::High => ("High".to_string(), None),
            ipc::KeyboardBacklightLevel::Custom(v) => ("Custom".to_string(), Some(v)),
        };

        let (led_mode, led_static) = match s.led_mode {
            ipc::PowerLedMode::Auto => ("Auto".to_string(), None),
            ipc::PowerLedMode::Custom(v) => ("Static".to_string(), Some(v)),
            ipc::PowerLedMode::Animation(_) => ("Animation".to_string(), None),
        };

        Self {
            power_profile: s.power_profile.to_string(),
            fan_mode_cpu,
            fan_mode_gpu,
            fan_duty_cpu,
            fan_duty_gpu,
            keyboard_backlight,
            keyboard_custom,
            led_mode,
            led_static,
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
    /// "cpu" or "gpu", matching ipc::FanIndex.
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

impl From<&ipc::Capabilities> for CapabilitiesView {
    fn from(c: &ipc::Capabilities) -> Self {
        Self {
            board: c.board.clone(),
            daemon_version: c.daemon_version.clone(),
            fans: c
                .fans
                .iter()
                .map(|f| FanCapView {
                    index: match f.index {
                        ipc::FanIndex::Cpu => "cpu".into(),
                        ipc::FanIndex::Gpu => "gpu".into(),
                    },
                    duty_max: f.duty_max,
                })
                .collect(),
            sensors: c
                .sensors
                .iter()
                .map(|s| match s {
                    ipc::SensorRole::Cpu => "cpu".to_string(),
                    ipc::SensorRole::Sys => "sys".to_string(),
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
                        ipc::ChargeIntent::Preserve(Some(r)) => Some((r.min, r.max)),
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
    Connected { daemon_version: (u8, u8) },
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
    /// Whether closing the window hides it to the tray instead of quitting.
    /// Mirrors the Settings toggle, which the frontend pushes on startup and on
    /// change — the window-close handler lives in Rust and can't read the
    /// zustand store itself.
    pub close_to_tray: AtomicBool,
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
            close_to_tray: AtomicBool::new(true),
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
            daemon_version: (0, 5),
        };
        let json = serde_json::to_value(&s).expect("serialize");
        assert!(
            json.get("daemonVersion").is_some(),
            "frontend reads status.daemonVersion, but Rust serialized: {json}"
        );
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
