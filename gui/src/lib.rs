pub mod diagnostics;
pub mod ipc_client;
pub mod logging;
pub mod poller;
pub mod power_status;
pub mod prefs;
pub mod state;
pub mod tauri_cmds;
pub mod tray;
pub mod updates;

use tauri::Manager;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::prefs::StartMode;

pub fn run() {
    let _log_ctl = logging::init(false);

    let app_state = Arc::new(state::AppState::new());

    tauri::Builder::default()
        // Must come first. With the window hidden in the tray, launching the
        // app again used to start a second copy with its own poller.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::bring_window_to_front(app);
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(app_state.clone())
        .manage(_log_ctl.clone())
        .invoke_handler(tauri::generate_handler![
            tauri_cmds::get_telemetry,
            tauri_cmds::get_connection_status,
            tauri_cmds::set_power_profile,
            tauri_cmds::set_source_profiles,
            tauri_cmds::set_fan_mode,
            tauri_cmds::boost_fans,
            tauri_cmds::set_charge_intent,
            tauri_cmds::set_charge_range,
            tauri_cmds::get_capabilities,
            tauri_cmds::get_settings,
            tauri_cmds::set_keyboard_backlight,
            tauri_cmds::set_led_mode,
            tauri_cmds::set_led_on_sleep,
            tauri_cmds::flash_led,
            tauri_cmds::set_overheat_alert,
            tauri_cmds::set_usage_stats,
            tauri_cmds::restore_defaults,
            tauri_cmds::open_logs_dir,
            tauri_cmds::get_diagnostics_bundle,
            tauri_cmds::set_log_level,
            tauri_cmds::set_autostart,
            tauri_cmds::get_autostart,
            tauri_cmds::reconnect_now,
            tauri_cmds::set_poll_paused,
            tauri_cmds::set_shell_prefs,
            tauri_cmds::set_tray_labels,
            tauri_cmds::set_poll_interval,
            tauri_cmds::check_for_updates,
        ])
        .setup(move |app| {
            let prefs = prefs::load(app.handle());
            *app_state.shell_prefs.write() = prefs;

            // The poller reads the pause flag, so settle it before it starts.
            let start_mode = prefs.start_mode();
            if start_mode != StartMode::Normal {
                app_state.poll_paused.store(true, Ordering::Relaxed);
            }
            poller::start(app.handle().clone());

            let has_tray = match tray::install(app.handle()) {
                Ok(()) => {
                    tray::set_visible(app.handle(), prefs.show_tray_icon);
                    true
                }
                Err(e) => {
                    tracing::warn!("tray install failed: {e}");
                    false
                }
            };

            if let Some(window) = app.get_webview_window("main") {
                // The window is created hidden (tauri.conf.json), otherwise it
                // would flash on screen before being minimized.
                match start_mode {
                    StartMode::Tray if has_tray => {}
                    StartMode::Taskbar => {
                        // Polling starts with the first look at the window
                        let _ = window.minimize();
                        let _ = window.show();
                    }
                    _ => {
                        let _ = window.show();
                        app_state.poll_paused.store(false, Ordering::Relaxed);
                    }
                }

                let w = window.clone();
                let st = app_state.clone();
                window.on_window_event(move |event| {
                    // Minimizing has no event of its own, it comes as one of these.
                    // The webview doesn't notice it either and would go on polling.
                    if let tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_) = event {
                        let unseen = w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(true);
                        if st.poll_paused.swap(unseen, Ordering::Relaxed) && !unseen {
                            st.reconnect_signal.notify_one();
                        }
                    }
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if !has_tray || !st.shell_prefs.read().close_hides() {
                            return;
                        }
                        let _ = w.hide();
                        api.prevent_close();
                        // Window is gone — stop pestering the EC until the
                        // user brings it back via the tray icon.
                        st.poll_paused.store(true, Ordering::Relaxed);
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
