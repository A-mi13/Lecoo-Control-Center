use std::sync::Arc;

use ipc::{
    BreathBrightness, BreathConfig, BreathDelay, BreathStep, DaemonCommand, FanIndex,
    FanMode, IpcRequest, IpcResponse, KeyboardBacklightLevel, PowerLedMode, PowerProfile,
};
use serde::Deserialize;
use tauri::State;

use tauri_plugin_autostart::ManagerExt;

use crate::diagnostics;
use crate::ipc_client::IpcClient;
use crate::logging::LogControl;
use crate::state::{AppState, CapabilitiesView, ConnectionStatus, SettingsView, Telemetry};
use crate::updates::{self, UpdateCheck};

#[tauri::command]
pub fn get_telemetry(state: State<'_, Arc<AppState>>) -> Option<Telemetry> {
    state.last_telemetry.read().clone()
}

#[tauri::command]
pub fn get_connection_status(state: State<'_, Arc<AppState>>) -> ConnectionStatus {
    state.connection.read().clone()
}

// ---------- Setters ----------
//
// Each setter opens a fresh IpcClient connection, sends one request, and expects
// IpcResponse::Success. Errors come back as plain strings (Tauri turns Err into a
// rejected promise on the JS side).

pub fn apply_power_profile(profile: PowerProfile) -> Result<(), String> {
    send_one(IpcRequest::SetPowerProfile(profile))
}

pub fn apply_fan_mode(fan: FanIndex, mode: FanMode) -> Result<(), String> {
    send_one(IpcRequest::SetFanMode { fan, mode })
}

fn send_one(req: IpcRequest) -> Result<(), String> {
    let mut client = IpcClient::connect().map_err(|e| e.to_string())?;
    let resp: IpcResponse = client.request(&req).map_err(|e| e.to_string())?;
    match resp {
        IpcResponse::Success => Ok(()),
        IpcResponse::Error(msg) => Err(msg),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum PowerProfileArg {
    Silent,
    Default,
    Performance,
}

impl From<PowerProfileArg> for PowerProfile {
    fn from(p: PowerProfileArg) -> Self {
        match p {
            PowerProfileArg::Silent => PowerProfile::Silent,
            PowerProfileArg::Default => PowerProfile::Default,
            PowerProfileArg::Performance => PowerProfile::Performance,
        }
    }
}

#[tauri::command]
pub fn set_power_profile(profile: PowerProfileArg) -> Result<(), String> {
    send_one(IpcRequest::SetPowerProfile(profile.into()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum FanArg {
    Cpu,
    Gpu,
}

impl From<FanArg> for FanIndex {
    fn from(f: FanArg) -> Self {
        match f {
            FanArg::Cpu => FanIndex::Cpu,
            FanArg::Gpu => FanIndex::Gpu,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FanModeArg {
    Auto,
    Full,
    Custom { pwm: u8 },
}

impl From<FanModeArg> for FanMode {
    fn from(m: FanModeArg) -> Self {
        match m {
            FanModeArg::Auto => FanMode::Auto,
            FanModeArg::Full => FanMode::Full,
            FanModeArg::Custom { pwm } => FanMode::Custom(pwm),
        }
    }
}

#[tauri::command]
pub fn set_fan_mode(fan: FanArg, mode: FanModeArg) -> Result<(), String> {
    send_one(IpcRequest::SetFanMode {
        fan: fan.into(),
        mode: mode.into(),
    })
}

/// Outcome of a charge-intent apply. `Precondition` is not an error: the daemon
/// stored the intent and will apply it once the condition is met (e.g. AC
/// plugged in), so the UI shows the reason rather than a failure.
#[derive(Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ApplyOutcome {
    Applied,
    Pending { reason: String },
}

/// Sets the charge intent by the opaque key the daemon advertised in
/// `Capabilities.chargePresets[].key`. The GUI never invents an intent — an
/// unknown key is rejected instead of being mapped to a default.
#[tauri::command]
pub fn set_charge_intent(key: String) -> Result<ApplyOutcome, String> {
    let intent = crate::ipc_client::intent_from_key(&key)
        .ok_or_else(|| format!("unknown charge intent key: {key}"))?;

    let mut client = IpcClient::connect().map_err(|e| e.to_string())?;
    let resp: IpcResponse = client
        .request(&IpcRequest::SetChargeIntent(intent))
        .map_err(|e| e.to_string())?;

    match resp {
        IpcResponse::Success => Ok(ApplyOutcome::Applied),
        IpcResponse::Precondition(reason) => Ok(ApplyOutcome::Pending { reason }),
        IpcResponse::Error(msg) => Err(msg),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

#[tauri::command]
pub fn get_capabilities(state: State<'_, Arc<AppState>>) -> Option<CapabilitiesView> {
    state.capabilities.read().clone()
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum KeyboardBacklightArg {
    Off,
    Low,
    Medium,
    High,
    Custom { value: u8 },
}

impl From<KeyboardBacklightArg> for KeyboardBacklightLevel {
    fn from(k: KeyboardBacklightArg) -> Self {
        match k {
            KeyboardBacklightArg::Off => KeyboardBacklightLevel::Off,
            KeyboardBacklightArg::Low => KeyboardBacklightLevel::Low,
            KeyboardBacklightArg::Medium => KeyboardBacklightLevel::Medium,
            KeyboardBacklightArg::High => KeyboardBacklightLevel::High,
            KeyboardBacklightArg::Custom { value } => KeyboardBacklightLevel::Custom(value),
        }
    }
}

#[tauri::command]
pub fn set_keyboard_backlight(level: KeyboardBacklightArg) -> Result<(), String> {
    send_one(IpcRequest::SetKeyboardBacklight(level.into()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum BreathBrightnessArg {
    Max25Percent,
    Max50Percent,
    Max75Percent,
    Max100Percent,
}

impl From<BreathBrightnessArg> for BreathBrightness {
    fn from(b: BreathBrightnessArg) -> Self {
        match b {
            BreathBrightnessArg::Max25Percent => BreathBrightness::Max25Percent,
            BreathBrightnessArg::Max50Percent => BreathBrightness::Max50Percent,
            BreathBrightnessArg::Max75Percent => BreathBrightness::Max75Percent,
            BreathBrightnessArg::Max100Percent => BreathBrightness::Max100Percent,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum BreathStepArg {
    Slow,
    Medium,
    Fast,
    Instant,
}

impl From<BreathStepArg> for BreathStep {
    fn from(s: BreathStepArg) -> Self {
        match s {
            BreathStepArg::Slow => BreathStep::Slow,
            BreathStepArg::Medium => BreathStep::Medium,
            BreathStepArg::Fast => BreathStep::Fast,
            BreathStepArg::Instant => BreathStep::Instant,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum BreathDelayArg {
    Ms15,
    Ms125,
    Ms250,
    Sec0_5,
    Sec1,
    Sec2,
    Sec4,
}

impl From<BreathDelayArg> for BreathDelay {
    fn from(d: BreathDelayArg) -> Self {
        match d {
            BreathDelayArg::Ms15 => BreathDelay::Ms15,
            BreathDelayArg::Ms125 => BreathDelay::Ms125,
            BreathDelayArg::Ms250 => BreathDelay::Ms250,
            BreathDelayArg::Sec0_5 => BreathDelay::Sec0_5,
            BreathDelayArg::Sec1 => BreathDelay::Sec1,
            BreathDelayArg::Sec2 => BreathDelay::Sec2,
            BreathDelayArg::Sec4 => BreathDelay::Sec4,
        }
    }
}

// No `rename_all`: the frontend's BreathConfig (src-ui/pages/led/presets.ts)
// mirrors the Rust field names in snake_case, and the preset table is written
// that way too. Renaming to camelCase here made every animation apply fail with
// "missing field `maxBrightness`".
#[derive(Debug, Deserialize)]
pub struct BreathConfigArg {
    pub max_brightness: BreathBrightnessArg,
    pub step_up: BreathStepArg,
    pub step_down: BreathStepArg,
    pub delay_at_max: BreathDelayArg,
    pub delay_at_min: BreathDelayArg,
}

impl From<BreathConfigArg> for BreathConfig {
    fn from(b: BreathConfigArg) -> Self {
        BreathConfig {
            max_brightness: b.max_brightness.into(),
            step_up: b.step_up.into(),
            step_down: b.step_down.into(),
            delay_at_max: b.delay_at_max.into(),
            delay_at_min: b.delay_at_min.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PowerLedModeArg {
    Auto,
    Custom { value: u8 },
    Animation { config: BreathConfigArg },
}

impl From<PowerLedModeArg> for PowerLedMode {
    fn from(m: PowerLedModeArg) -> Self {
        match m {
            PowerLedModeArg::Auto => PowerLedMode::Auto,
            PowerLedModeArg::Custom { value } => PowerLedMode::Custom(value),
            PowerLedModeArg::Animation { config } => PowerLedMode::Animation(config.into()),
        }
    }
}

#[tauri::command]
pub fn set_led_mode(mode: PowerLedModeArg) -> Result<(), String> {
    send_one(IpcRequest::SetLedMode(mode.into()))
}

#[tauri::command]
pub fn restore_defaults() -> Result<(), String> {
    send_one(IpcRequest::DaemonCommand(DaemonCommand::RestoreDefaults))
}

/// The daemon's current settings. Pages read this on mount so a control
/// reflects what the hardware is actually set to, instead of resetting to a
/// hardcoded default every time the user navigates away and back.
#[tauri::command]
pub fn get_settings() -> Result<SettingsView, String> {
    let mut client = IpcClient::connect().map_err(|e| e.to_string())?;
    let resp: IpcResponse = client
        .request(&IpcRequest::DaemonCommand(DaemonCommand::GetSettings))
        .map_err(|e| e.to_string())?;

    match resp {
        IpcResponse::DaemonResponse(ipc::DaemonResponse::Settings(s)) => {
            Ok(SettingsView::from(&s))
        }
        IpcResponse::Error(msg) => Err(msg),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

#[tauri::command]
pub fn reconnect_now(state: State<'_, Arc<AppState>>) {
    state.reconnect_signal.notify_one();
}

/// Mirrors the Settings "close to tray" toggle into Rust, where the
/// window-close handler lives.
#[tauri::command]
pub fn set_close_to_tray(enabled: bool, state: State<'_, Arc<AppState>>) {
    state
        .close_to_tray
        .store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// Tell the Rust poller whether the main window is visible. Hidden →
/// `paused = true` and the poller stops issuing IPC requests until the
/// window is shown again. Cuts background EC traffic to zero while the
/// app sits in the tray.
#[tauri::command]
pub fn set_poll_paused(paused: bool, state: State<'_, Arc<AppState>>) {
    state
        .poll_paused
        .store(paused, std::sync::atomic::Ordering::Relaxed);
    if !paused {
        // Resume: wake the poller out of its parked sleep so the user sees
        // a fresh sample immediately instead of waiting up to PAUSED_CHECK_MS.
        state.reconnect_signal.notify_one();
    }
}

/// Change how often the poller pulls a telemetry sample. Clamped to a
/// sane range (>=500 ms, <=60 s) inside Rust so a malformed value from
/// the webview can't accidentally turn the EC into a stress test.
#[tauri::command]
pub fn set_poll_interval(seconds: u32, state: State<'_, Arc<AppState>>) {
    let ms = (seconds as u64 * 1000).clamp(500, 60_000);
    state
        .poll_interval_ms
        .store(ms, std::sync::atomic::Ordering::Relaxed);
    // Apply immediately by waking the current sleep.
    state.reconnect_signal.notify_one();
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheck, String> {
    tokio::task::spawn_blocking(updates::check_for_update)
        .await
        .map_err(|e| e.to_string())?
}

// ---------- Autostart ----------

#[tauri::command]
pub async fn set_autostart(app: tauri::AppHandle, enable: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enable {
        manager.enable().map_err(|e| e.to_string())
    } else {
        manager.disable().map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn get_autostart(app: tauri::AppHandle) -> Result<bool, String> {
    let manager = app.autolaunch();
    manager.is_enabled().map_err(|e| e.to_string())
}

// ---------- Diagnostics ----------

#[tauri::command]
pub fn open_logs_dir(log_ctl: State<'_, Arc<LogControl>>) -> Result<(), String> {
    let path = log_ctl.log_dir().to_path_buf();
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    open_in_explorer(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_diagnostics_bundle(
    state: State<'_, Arc<AppState>>,
    log_ctl: State<'_, Arc<LogControl>>,
) -> String {
    diagnostics::collect(state.inner(), log_ctl.inner())
}

#[tauri::command]
pub fn set_log_level(level: String, log_ctl: State<'_, Arc<LogControl>>) -> Result<(), String> {
    log_ctl.set_level(&level)
}

#[cfg(target_os = "windows")]
fn open_in_explorer(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_in_explorer(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_in_explorer(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The frontend sends these exact payloads (see src-ui/pages/led/presets.ts
    /// and the `kind` tags in the pages). Deserializing them here catches
    /// field/variant naming drift between the two sides, which otherwise only
    /// shows up as a runtime "invalid args" error in the app.
    #[test]
    fn led_animation_payload_from_frontend_deserializes() {
        let json = r#"{
            "kind": "animation",
            "config": {
                "max_brightness": "Max75Percent",
                "step_up": "Medium",
                "step_down": "Medium",
                "delay_at_max": "Ms250",
                "delay_at_min": "Ms250"
            }
        }"#;
        let arg: PowerLedModeArg = serde_json::from_str(json).expect("animation payload");
        assert!(matches!(arg, PowerLedModeArg::Animation { .. }));
    }

    /// `Sec0_5` is the one variant whose name a rename_all rule would mangle.
    #[test]
    fn led_half_second_delay_variant_deserializes() {
        let json = r#"{
            "kind": "animation",
            "config": {
                "max_brightness": "Max25Percent",
                "step_up": "Slow",
                "step_down": "Slow",
                "delay_at_max": "Sec0_5",
                "delay_at_min": "Sec0_5"
            }
        }"#;
        let arg: PowerLedModeArg = serde_json::from_str(json).expect("Sec0_5 payload");
        assert!(matches!(arg, PowerLedModeArg::Animation { .. }));
    }

    #[test]
    fn led_auto_and_static_payloads_deserialize() {
        let auto: PowerLedModeArg =
            serde_json::from_str(r#"{"kind":"auto"}"#).expect("auto payload");
        assert!(matches!(auto, PowerLedModeArg::Auto));

        let stat: PowerLedModeArg =
            serde_json::from_str(r#"{"kind":"custom","value":128}"#).expect("custom payload");
        assert!(matches!(stat, PowerLedModeArg::Custom { value: 128 }));
    }

    #[test]
    fn fan_and_keyboard_payloads_from_frontend_deserialize() {
        let full: FanModeArg = serde_json::from_str(r#"{"kind":"full"}"#).expect("fan full");
        assert!(matches!(full, FanModeArg::Full));

        let auto: FanModeArg = serde_json::from_str(r#"{"kind":"auto"}"#).expect("fan auto");
        assert!(matches!(auto, FanModeArg::Auto));

        let kbd: KeyboardBacklightArg =
            serde_json::from_str(r#"{"kind":"medium"}"#).expect("kbd preset");
        assert!(matches!(kbd, KeyboardBacklightArg::Medium));

        let kbd_custom: KeyboardBacklightArg =
            serde_json::from_str(r#"{"kind":"custom","value":200}"#).expect("kbd custom");
        assert!(matches!(kbd_custom, KeyboardBacklightArg::Custom { value: 200 }));
    }

    /// Power profile is passed as a bare string, not a tagged object.
    #[test]
    fn power_profile_payload_deserializes() {
        let p: PowerProfileArg =
            serde_json::from_str(r#""Performance""#).expect("profile payload");
        assert!(matches!(p, PowerProfileArg::Performance));
    }
}
