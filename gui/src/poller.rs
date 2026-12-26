use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use lecoo_types::metrics::Sample;
use tauri::{AppHandle, Emitter, Manager, async_runtime};

use crate::ipc_client::{DiscoveryError, IpcClient};
use crate::state::{AppState, ConnectionStatus};
use crate::tray;

const RECONNECT_DELAY: Duration = Duration::from_secs(2);
/// An unsupported board won't become supported on its own, only a new daemon
/// can change the answer.
const UNSUPPORTED_RETRY: Duration = Duration::from_secs(30);
/// Pace while the window is hidden. It only re-reads the sample the daemon
/// takes once a minute anyway, the EC isn't touched on our behalf.
const PAUSED_CHECK: Duration = Duration::from_secs(30);
/// How long the daemon's metrics thread gets to take a fresh sample after
/// being woken up. It needs a dozen EC reads, a few milliseconds.
const METRICS_WAKE: Duration = Duration::from_millis(250);

pub fn start(app: AppHandle) {
    async_runtime::spawn(async move {
        run(app).await;
    });
}

/// Sleep that a "retry now", an interval change or a window show cuts short.
async fn wait(state: &AppState, how_long: Duration) {
    tokio::select! {
        _ = tokio::time::sleep(how_long) => {}
        _ = state.reconnect_signal.notified() => {}
    }
}

/// The effective interval lives in `AppState` so the user can tune it from
/// Settings — every sample is a series of EC port-I/O round-trips, and on
/// these boards those can fire SMIs.
fn poll_interval(state: &AppState) -> Duration {
    Duration::from_millis(state.poll_interval_ms.load(Ordering::Relaxed).max(500))
}

async fn run(app: AppHandle) {
    let state = app.state::<Arc<AppState>>().inner().clone();

    loop {
        set_status(&app, &state, ConnectionStatus::Connecting);

        let mut client = match IpcClient::connect() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("{e:#}");
                tracing::warn!("daemon connect failed: {msg}");
                *state.last_connection_error.write() = Some(msg.clone());
                set_status(&app, &state, ConnectionStatus::Error { message: msg });
                wait(&state, RECONNECT_DELAY).await;
                continue;
            }
        };

        // Capabilities are static per board, so fetch them once here rather
        // than on every tick.
        let has_gauge = match client.fetch_capabilities() {
            Ok(caps) => {
                tracing::info!(
                    "board {} (daemon {}), {} fan(s), charge presets: {}",
                    caps.board,
                    caps.daemon_version,
                    caps.fans.len(),
                    caps.charge_presets.len()
                );
                let has_gauge = caps.battery_info;
                let daemon_version = caps.daemon_version.clone();
                *state.capabilities.write() = Some(caps.clone());
                let _ = app.emit("capabilities", &caps);
                set_status(&app, &state, ConnectionStatus::Connected { daemon_version });
                has_gauge
            }
            Err(DiscoveryError::Unsupported { board, chip }) => {
                tracing::warn!("board {board} is not supported by the daemon");
                *state.capabilities.write() = None;
                set_status(&app, &state, ConnectionStatus::Unsupported { board, chip });
                wait(&state, UNSUPPORTED_RETRY).await;
                continue;
            }
            // Not fatal: the UI falls back to showing controls ungated
            Err(DiscoveryError::Other(e)) => {
                tracing::warn!("capability discovery failed: {e:#}");
                *state.capabilities.write() = None;
                set_status(&app, &state, ConnectionStatus::Connected { daemon_version: String::new() });
                false
            }
        };

        // True right after connecting or resuming: the daemon's last sample
        // may be a minute old, so nudge it before showing numbers.
        let mut stale = true;
        let mut known_settings = None;

        loop {
            if state.poll_paused.load(Ordering::Relaxed) {
                // Window is hidden, only the tray tooltip is left to feed. A
                // wake signal (resume/show) will pop us out early.
                match client.fetch_background_sample() {
                    Ok(Some(s)) => tray::update_tooltip(&app, &s),
                    Ok(None) => {}
                    Err(e) => {
                        tracing::warn!("background poll failed, will reconnect: {e:#}");
                        *state.capabilities.write() = None;
                        break;
                    }
                }
                wait(&state, PAUSED_CHECK).await;
                stale = true;
                continue;
            }

            let interval = poll_interval(&state);
            if stale {
                if let Err(e) = client.wake_metrics(interval) {
                    tracing::debug!("metrics wake-up failed: {e:#}");
                }
                tokio::time::sleep(METRICS_WAKE).await;
                stale = false;
            }

            match client.fetch_telemetry(interval, has_gauge) {
                Ok(t) => {
                    *state.last_telemetry.write() = Some(t.clone());
                    let _ = app.emit("telemetry", &t);
                    tray::update_tooltip(
                        &app,
                        &Sample {
                            cpu_c: t.cpu_temp_c as u8,
                            sys_c: t.sys_temp_c as u8,
                            cpu_fan_rpm: t.cpu_fan_rpm as u16,
                            gpu_fan_rpm: t.gpu_fan_rpm as u16,
                            uptime_s: 0,
                        },
                    );
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    tracing::warn!("poll failed, will reconnect: {msg}");
                    *state.last_connection_error.write() = Some(msg);
                    // Drop the cached capabilities: the next daemon we reach
                    // may be a different build.
                    *state.capabilities.write() = None;
                    break;
                }
            }

            // Settings also change without us: hotkeys, the CLI, the profile
            // following the charger. Tell the open page when they do.
            match client.fetch_settings() {
                Ok(settings) => {
                    if known_settings.as_ref() != Some(&settings) {
                        known_settings = Some(settings);
                        let _ = app.emit("settings-changed", ());
                    }
                }
                Err(e) => tracing::debug!("settings not read: {e:#}"),
            }

            wait(&state, interval).await;
        }
    }
}

fn set_status(app: &AppHandle, state: &Arc<AppState>, status: ConnectionStatus) {
    *state.connection.write() = status.clone();
    let _ = app.emit("connection-status", &status);
}
