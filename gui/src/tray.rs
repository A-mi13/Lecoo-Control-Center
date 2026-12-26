use ipc::IpcRequest;
use lecoo_types::ec_types::{FanIndex, FanMode, PowerProfile};
use serde::Deserialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::state::{AppState, Telemetry};
use crate::tauri_cmds;

pub const TRAY_ID: &str = "main-tray";

/// Menu strings. English until the webview has loaded and sent its own.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayLabels {
    pub open: String,
    pub quit: String,
    pub profile: String,
    pub silent: String,
    pub default: String,
    pub performance: String,
    pub fans: String,
    pub fan_auto: String,
    pub fan_full: String,
}

impl Default for TrayLabels {
    fn default() -> Self {
        Self {
            open: "Open window".into(),
            quit: "Quit".into(),
            profile: "Power profile".into(),
            silent: "Silent".into(),
            default: "Default".into(),
            performance: "Performance".into(),
            fans: "Fans".into(),
            fan_auto: "Auto".into(),
            fan_full: "Full".into(),
        }
    }
}

fn build_menu(app: &AppHandle, l: &TrayLabels) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);

    let profile_menu = Submenu::with_items(
        app,
        &l.profile,
        true,
        &[
            &item("profile_silent", &l.silent)?,
            &item("profile_default", &l.default)?,
            &item("profile_perf", &l.performance)?,
        ],
    )?;
    let fan_menu = Submenu::with_items(
        app,
        &l.fans,
        true,
        &[&item("fan_auto", &l.fan_auto)?, &item("fan_full", &l.fan_full)?],
    )?;

    Menu::with_items(
        app,
        &[
            &item("show", &l.open)?,
            &PredefinedMenuItem::separator(app)?,
            &profile_menu,
            &fan_menu,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", &l.quit)?,
        ],
    )
}

pub fn set_labels(app: &AppHandle, labels: &TrayLabels) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_menu(Some(build_menu(app, labels)?))?;
    }
    Ok(())
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID)
        && let Err(e) = tray.set_visible(visible)
    {
        tracing::warn!("tray visibility change failed: {e}");
    }
}

/// Menu handlers run on the UI thread, so the pipe round-trips don't.
fn apply_in_background(app: &AppHandle, what: &'static str, reqs: Vec<IpcRequest>) {
    let app = app.clone();
    std::thread::spawn(move || {
        for req in reqs {
            if let Err(e) = tauri_cmds::send_one(req) {
                tracing::warn!("tray: {what} failed: {e}");
            }
        }
        // An open page would otherwise keep showing the old selection
        let _ = tauri::Emitter::emit(&app, "settings-changed", ());
    });
}

fn set_profile(app: &AppHandle, profile: PowerProfile) {
    apply_in_background(app, "power profile", vec![IpcRequest::SetPowerProfile(profile)]);
}

/// Every fan the board has. Both when capabilities aren't known yet.
fn set_fans(app: &AppHandle, mode: FanMode) {
    let has = |index: &str| {
        app.state::<std::sync::Arc<AppState>>()
            .capabilities
            .read()
            .as_ref()
            .is_none_or(|c| c.fans.iter().any(|f| f.index == index))
    };
    let reqs = [("cpu", FanIndex::Cpu), ("gpu", FanIndex::Gpu)]
        .into_iter()
        .filter(|(name, _)| has(name))
        .map(|(_, fan)| IpcRequest::SetFanMode { fan, mode })
        .collect();
    apply_in_background(app, "fan mode", reqs);
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app, &TrayLabels::default())?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::Anyhow(anyhow::anyhow!("no default window icon")))?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("Lecoo Control Center")
        .menu(&menu)
        // Left click opens the window, the menu belongs to the right button
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => bring_window_to_front(app),
            "quit" => app.exit(0),
            "profile_silent" => set_profile(app, PowerProfile::Silent),
            "profile_default" => set_profile(app, PowerProfile::Default),
            "profile_perf" => set_profile(app, PowerProfile::Performance),
            "fan_auto" => set_fans(app, FanMode::Auto),
            "fan_full" => set_fans(app, FanMode::Full),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                bring_window_to_front(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn bring_window_to_front(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    // Resume telemetry polling now that someone is looking at the UI.
    if let Some(state) = app.try_state::<std::sync::Arc<crate::state::AppState>>() {
        state
            .poll_paused
            .store(false, std::sync::atomic::Ordering::Relaxed);
        state.reconnect_signal.notify_one();
    }
}

/// Update the tray icon's tooltip to reflect the latest telemetry sample.
/// Called from the poller on each successful read.
pub fn update_tooltip(app: &AppHandle, telem: &Telemetry) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let tip = format!(
            "Lecoo Control Center\nCPU {}°C · CPU fan {} rpm\nSys {}°C · GPU fan {} rpm",
            telem.cpu_temp_c.round() as i32,
            telem.cpu_fan_rpm,
            telem.sys_temp_c.round() as i32,
            telem.gpu_fan_rpm,
        );
        let _ = tray.set_tooltip(Some(tip));
    }
}
