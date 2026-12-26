use std::sync::Arc;

use ipc::{DaemonCommand, ErrorCode, IpcRequest, IpcResponse};
use lecoo_types::ec_types::{
    BreathConfig, ChargeIntent, ChargeRange, FanIndex, FanMode, KeyboardBacklightLevel, PowerLedMode,
    PowerProfile,
};
use serde::Deserialize;
use tauri::State;

use tauri_plugin_autostart::ManagerExt;

use crate::diagnostics;
use crate::ipc_client::{IpcClient, describe_error};
use crate::logging::LogControl;
use crate::prefs::{self, ShellPrefs};
use crate::state::{AppState, CapabilitiesView, ConnectionStatus, SettingsView, Telemetry};
use crate::tray::{self, TrayLabels};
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
// IpcResponse::Success. They are `command(async)`: a plain sync command runs on
// the main thread, and a pipe round-trip there freezes the window whenever the
// daemon is busy with the EC. Errors come back as plain strings (Tauri turns Err into a
// rejected promise on the JS side).

fn ask(req: IpcRequest) -> Result<IpcResponse, String> {
    let mut client = IpcClient::connect().map_err(|e| format!("{e:#}"))?;
    client.request(&req).map_err(|e| format!("{e:#}"))
}

pub fn send_one(req: IpcRequest) -> Result<(), String> {
    match ask(req)? {
        // The daemon confirms a telemetry opt-out with its own variant
        IpcResponse::Success | IpcResponse::TelemetryDisabledInfo => Ok(()),
        IpcResponse::Error(e) => Err(describe_error(&e)),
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

#[tauri::command(async)]
pub fn set_power_profile(profile: PowerProfileArg) -> Result<(), String> {
    send_one(IpcRequest::SetPowerProfile(profile.into()))
}

/// Profiles to switch to when the charger is plugged in or pulled out.
#[tauri::command(async)]
pub fn set_source_profiles(
    ac: Option<PowerProfileArg>,
    battery: Option<PowerProfileArg>,
) -> Result<(), String> {
    send_one(IpcRequest::DaemonCommand(DaemonCommand::SetSourceProfiles {
        ac: ac.map(Into::into),
        battery: battery.map(Into::into),
    }))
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
}

impl From<FanModeArg> for FanMode {
    fn from(m: FanModeArg) -> Self {
        match m {
            FanModeArg::Auto => FanMode::Auto,
            FanModeArg::Full => FanMode::Full,
        }
    }
}

#[tauri::command(async)]
pub fn set_fan_mode(fan: FanArg, mode: FanModeArg) -> Result<(), String> {
    send_one(IpcRequest::SetFanMode {
        fan: fan.into(),
        mode: mode.into(),
    })
}

/// Fans at maximum for a while. The daemon runs the timer and caps it, so the
/// fans come back down even if this app is gone by then. 0 ends it early.
#[tauri::command(async)]
pub fn boost_fans(seconds: u16, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let result = send_one(IpcRequest::BoostFans { seconds });
    poll_now(&state);
    result
}

/// The page confirms these changes from telemetry, don't make it wait for the
/// next regular sample.
fn poll_now(state: &AppState) {
    state.reconnect_signal.notify_one();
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
#[tauri::command(async)]
pub fn set_charge_intent(key: String, state: State<'_, Arc<AppState>>) -> Result<ApplyOutcome, String> {
    let intent = crate::ipc_client::intent_from_key(&key)
        .ok_or_else(|| format!("unknown charge intent key: {key}"))?;

    apply_charge(intent, &state)
}

/// A user-defined range. The daemon checks it against the board's own bounds
/// and rejects it on boards whose thresholds are fixed in firmware.
#[tauri::command(async)]
pub fn set_charge_range(
    min: u8,
    max: u8,
    state: State<'_, Arc<AppState>>,
) -> Result<ApplyOutcome, String> {
    apply_charge(ChargeIntent::Preserve(Some(ChargeRange { min, max })), &state)
}

fn apply_charge(intent: ChargeIntent, state: &AppState) -> Result<ApplyOutcome, String> {
    let response = ask(IpcRequest::SetChargeIntent(intent))?;
    poll_now(state);
    match response {
        IpcResponse::Success => Ok(ApplyOutcome::Applied),
        IpcResponse::Error(e) if e.code == ErrorCode::Precondition => {
            Ok(ApplyOutcome::Pending { reason: describe_error(&e) })
        }
        IpcResponse::Error(e) => Err(describe_error(&e)),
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

#[tauri::command(async)]
pub fn set_keyboard_backlight(level: KeyboardBacklightArg) -> Result<(), String> {
    send_one(IpcRequest::SetKeyboardBacklight(level.into()))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PowerLedModeArg {
    Auto,
    Custom { value: u8 },
    /// `BreathConfig` keeps its snake_case fields, as does presets.ts
    Animation { config: BreathConfig },
}

impl From<PowerLedModeArg> for PowerLedMode {
    fn from(m: PowerLedModeArg) -> Self {
        match m {
            PowerLedModeArg::Auto => PowerLedMode::Auto,
            PowerLedModeArg::Custom { value } => PowerLedMode::Custom(value),
            PowerLedModeArg::Animation { config } => PowerLedMode::Animation(config),
        }
    }
}

#[tauri::command(async)]
pub fn set_led_mode(mode: PowerLedModeArg) -> Result<(), String> {
    send_one(IpcRequest::SetLedMode(mode.into()))
}

/// What the ring shows while the laptop sleeps. Only stored: the daemon
/// applies it on the way into standby.
#[tauri::command(async)]
pub fn set_led_on_sleep(mode: PowerLedModeArg) -> Result<(), String> {
    send_one(IpcRequest::DaemonCommand(DaemonCommand::SetLedOnSleep(mode.into())))
}

/// Plays an effect on the real ring once, the daemon restores the saved mode.
#[tauri::command(async)]
pub fn flash_led(config: BreathConfig, duration_ms: u16) -> Result<(), String> {
    send_one(IpcRequest::FlashLed { effect: config, duration_ms })
}

/// Below this the alarm would be on during ordinary load.
const OVERHEAT_MIN_C: u8 = 60;
/// The N155A sensor tops out at 103 °C, a higher threshold never fires.
const OVERHEAT_MAX_C: u8 = 100;

#[tauri::command(async)]
pub fn set_overheat_alert(threshold: Option<u8>) -> Result<(), String> {
    if let Some(t) = threshold
        && !(OVERHEAT_MIN_C..=OVERHEAT_MAX_C).contains(&t)
    {
        return Err(format!("threshold {t} is outside {OVERHEAT_MIN_C}..={OVERHEAT_MAX_C}"));
    }
    send_one(IpcRequest::DaemonCommand(DaemonCommand::SetOverheatAlert(threshold)))
}

#[tauri::command(async)]
pub fn set_usage_stats(enabled: bool) -> Result<(), String> {
    send_one(IpcRequest::DaemonCommand(DaemonCommand::ActivateTelemetry(enabled)))
}

#[tauri::command(async)]
pub fn restore_defaults() -> Result<(), String> {
    send_one(IpcRequest::DaemonCommand(DaemonCommand::RestoreDefaults))
}

/// The daemon's current settings. Pages read this on mount so a control
/// reflects what the hardware is actually set to, instead of resetting to a
/// hardcoded default every time the user navigates away and back.
#[tauri::command(async)]
pub fn get_settings() -> Result<SettingsView, String> {
    match ask(IpcRequest::DaemonCommand(DaemonCommand::GetSettings))? {
        IpcResponse::Settings(s) => Ok(SettingsView::from(s.as_ref())),
        IpcResponse::Error(e) => Err(describe_error(&e)),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

#[tauri::command]
pub fn reconnect_now(state: State<'_, Arc<AppState>>) {
    state.reconnect_signal.notify_one();
}

/// Mirrors the window and tray toggles into Rust, which needs them before the
/// webview exists (start minimized) and in the window-close handler.
#[tauri::command]
pub fn set_shell_prefs(
    prefs: ShellPrefs,
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    if *state.shell_prefs.read() == prefs {
        return Ok(());
    }
    *state.shell_prefs.write() = prefs;
    tray::set_visible(&app, prefs.show_tray_icon);
    prefs::save(&app, &prefs)
}

/// The tray menu is native, so the frontend hands over the translated strings
/// whenever the language changes.
#[tauri::command]
pub fn set_tray_labels(labels: TrayLabels, app: tauri::AppHandle) -> Result<(), String> {
    tray::set_labels(&app, &labels).map_err(|e| e.to_string())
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

        // A fixed duty can overheat the laptop, the GUI has no business sending one
        assert!(serde_json::from_str::<FanModeArg>(r#"{"kind":"custom","pwm":0}"#).is_err());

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
