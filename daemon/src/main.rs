// #![windows_subsystem = "windows"]

use anyhow::{Context, Result};
use ipc::{DaemonWorker, IpcServer};
use lecoo_types::{caps, settings::CurrentSettings, telemetry::TelemetryData};
use std::{
    sync::{Mutex, OnceLock},
    thread,
};

use crate::handlers::DaemonState;

pub mod ec;
mod fan_boost;
mod handlers;
mod legacy_state;
mod metrics;
mod power_source;
mod services;
mod telemetry;

pub static EC: OnceLock<ec::EcDevice> = OnceLock::new();
pub static STATE: OnceLock<Mutex<CurrentSettings>> = OnceLock::new();
pub static UNSUPPORTED: OnceLock<caps::UnsupportedInfo> = OnceLock::new();

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the (profile, forced)
fn resolve_profile(args: &[String], board: &str) -> Option<(&'static ec::BoardProfile, bool)> {
    if let Some(i) = args.iter().position(|a| a == "--profile") {
        let id = args.get(i + 1)?;
        return match ec::by_id(id) {
            Some(p) => {
                log::warn!("Forced board profile: {}", p.id);
                Some((p, true))
            }
            None => {
                log::error!(
                    "Unknown profile id: {id}. Known: {}",
                    ec::PROFILES.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
                );
                None
            }
        };
    }
    ec::detect(board).map(|p| (p, false))
}

fn process_ipc_connection(mut conn: DaemonWorker) {
    thread::spawn(move || {
        if let Err(e) = conn.accept_handshake() {
            log::error!("Handshake rejected: {}", e);
            return;
        }

        loop {
            match conn.recv() {
                Ok(req) => {
                    let res = handlers::do_work(&req);

                    if let Err(e) = conn.send(&res) {
                        log::error!("Error sending response: {}", e);
                        break;
                    }
                }
                Err(err) => {
                    if err.kind() != std::io::ErrorKind::ConnectionReset {
                        log::error!("IPC recv error: {}", err);
                    } else {
                        // Save state on connection reset

                        if let Ok(state) = handlers::get_state() {
                            handlers::persist(&state);
                        } else {
                            log::warn!("Could not acquire lock to save state on connection reset");
                        }
                    }
                    break;
                }
            }
        }
    });
}

/// Process system/service events
fn process_service(rx_in_core: std::sync::mpsc::Receiver<services::InternalEvent>) {
    let ec = EC.get().expect("impossible crash");
    // Without one every standby would log a failure that isn't
    #[cfg(windows)]
    let has_led = !matches!(ec.profile.led, ec::LedOps::None);

    let read_and_save_state = |ec: &ec::EcDevice| {
        handlers::adopt_hardware_state(ec);
        if let Ok(state) = handlers::get_state() {
            handlers::persist(&state);
        } else {
            log::error!("Incomplete state save on event");
        }
    };

    loop {
        let Ok(event) = rx_in_core.recv() else { break };

        match event {
            services::InternalEvent::SystemShuttingDown | services::InternalEvent::SystemHibernating => {
                // Fans first: on a stop this is the part that has to get through
                if let Ok(_state) = handlers::get_state() {
                    handlers::release_fans(ec);
                }
                let _ = ec::apply_led_mode(ec, &lecoo_types::ec_types::PowerLedMode::Auto);
                read_and_save_state(ec);
                handlers::suspending();
                services::cleanup_done();
            }

            services::InternalEvent::SystemSleeping => {
                if let Ok(state) = handlers::get_state() {
                    let _ = ec::apply_led_mode(ec, &state.led_on_sleep);
                    handlers::release_fans(ec);
                }
                read_and_save_state(ec);
                handlers::suspending();
            }

            services::InternalEvent::SystemWakingUp => {
                let _ = handlers::get_state().map(|state| state.restore_state(ec));
                handlers::resumed();
                power_source::sync(ec);
            }

            services::InternalEvent::ChargerConnected => {
                power_source::on_event(ec, true);
                if let Ok(state) = handlers::get_state() {
                    let desired = state.charge;
                    drop(state);
                    if let Err(e) = ec::reconcile(ec, &desired) {
                        log::warn!("charge reconcile on AC connect: {e}");
                    }
                }
                if let Ok(current) = ec::read_battery_rsoc(ec) {
                    let stop = ec::charge_stop_level(ec);
                    // todo: prob move to 'metrics' for better updates
                    let _ = ec::apply_battery_leds(ec, current < stop, current >= stop);
                }
            }

            services::InternalEvent::ChargerDisconnected => {
                power_source::on_event(ec, false);
                let _ = ec::apply_battery_leds(ec, false, false);
            }

            #[cfg(windows)]
            services::InternalEvent::StandbyEntered => {
                log::info!("Entering Modern Standby");
                if let Ok(state) = handlers::get_state() {
                    if has_led && let Err(e) = ec::apply_led_mode(ec, &state.led_on_sleep) {
                        log::warn!("Sleep LED not applied: {e}");
                    }
                    handlers::release_fans(ec);
                }
            }

            #[cfg(windows)]
            services::InternalEvent::StandbyLeft => {
                log::info!("Leaving Modern Standby");
                if let Ok(state) = handlers::get_state() {
                    if has_led && let Err(e) = ec::apply_led_mode(ec, &state.led_mode) {
                        log::warn!("LED not restored after standby: {e}");
                    }
                    if let Err(e) = fan_boost::apply_saved(ec, &state) {
                        log::warn!("Fan mode not restored after standby: {e}");
                    }
                }
            }

            #[cfg(windows)]
            services::InternalEvent::Inited => {}
        }
    }
}

/// Daemons up to 0.6.0 stay alive for up to half a minute after their service has
/// stopped, socket included. Failing right away meant a restart loop on every update
fn bind_server() -> Result<IpcServer> {
    const ATTEMPTS: u32 = 60;

    for attempt in 1..=ATTEMPTS {
        match IpcServer::bind() {
            Ok(server) => {
                if attempt > 1 {
                    log::info!("IPC socket is free, going on");
                }
                return Ok(server);
            }
            Err(e) if attempt == ATTEMPTS => {
                log::error!("Another daemon still holds the IPC socket: {e}");
                return Err(e).context("Failed to bind IPC server");
            }
            Err(e) => {
                if attempt == 1 {
                    log::warn!("IPC socket is taken, waiting for the previous daemon to exit: {e}");
                }
                thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
    unreachable!("the last attempt returns")
}

fn serve_forever(mut server: IpcServer) -> ! {
    loop {
        match server.accept() {
            Ok(conn) => process_ipc_connection(conn),
            Err(e) => log::error!("Accept error: {}", e),
        }
    }
}

fn main() -> Result<()> {
    services::init_logger();
    let (tx_to_core, rx_in_core) = std::sync::mpsc::channel();
    let args: Vec<String> = std::env::args().collect();

    // Let's give this MicroSLOP piece of the ~~shit~~ OS time to initialize the service
    // todo: a bit outdated and doesn't help
    #[cfg(windows)]
    if args.iter().any(|arg| arg == "--service") {
        let _service_worker = services::start(tx_to_core);
        // Not just the first event: a standby or power one can get in ahead
        while !matches!(rx_in_core.recv(), Ok(services::InternalEvent::Inited) | Err(_)) {}
        thread::sleep(std::time::Duration::from_secs(2));
    } else {
        const MSG: &str = "The daemon has been launched in manual mode! Please, run it as a service. Otherwise, it will not work properly";
        eprintln!("{}", MSG);
        log::warn!("{}", MSG);
    }

    // Linux just start the service
    #[cfg(not(windows))]
    let _service_worker = services::start(tx_to_core);

    // Read-only and gone in a moment, so it may run next to the real daemon
    let dump_profile = args.iter().any(|a| a == "--dump-profile");
    // Before anything touches the EC: owning the socket is what keeps two daemons
    // from driving the same Super I/O ports at once
    let server = if dump_profile { None } else { Some(bind_server()?) };

    // After the wait above, a daemon on its way out may still be saving
    let daemon_state = CurrentSettings::load_or_default();
    telemetry::init(daemon_state.telemetry_enabled, daemon_state.telemetry_client_id);

    let insecure_mode = args.iter().any(|arg| arg == "--insecure");
    let board = services::get_board_name();

    let device = match resolve_profile(&args, &board) {
        Some((profile, forced)) => {
            log::info!("Detected motherboard {}.", profile.id);
            match ec::EcDevice::new_with_profile(profile, insecure_mode) {
                Ok(ec) => Some((ec, forced)),
                Err(e) => {
                    log::error!("Failed to initialize EC device: {e:#}");
                    return Err(e);
                }
            }
        }
        None => {
            if insecure_mode {
                log::error!(
                    "--insecure requires an explicit --profile <id>. Known: {}",
                    ec::PROFILES.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
                );
            }
            None
        }
    };

    let Some((ec, forced_profile)) = device else {
        let chip =
            ec::probe_chip_only().map(|(id1, id2, ver)| format!("IT{:02X}{:02X}-{:02X}", id1, id2, ver));

        let _ = UNSUPPORTED.set(caps::UnsupportedInfo { board: board.clone(), chip: chip.clone() });

        telemetry::send(TelemetryData::Unsupported { host: services::get_host_info(), chip });

        log::error!("Unsupported motherboard: {board}. Serving Unsupported over IPC.");
        serve_forever(server.context("Nothing to dump for an unsupported board")?);
    };

    if dump_profile {
        println!("{}", ec::dump_profile(&ec)?);
        return Ok(());
    }

    let restore_error = daemon_state.restore_state(&ec).err().map(|e| {
        log::error!("Failed to restore EC state: {}", e);
        e.to_string()
    });

    if daemon_state.telemetry_enabled {
        // Telemetry is optional, so a failed EC read must not take the daemon
        // down with it. On Linux the /dev/port backend can genuinely fail here,
        // and `?` would have refused to start the service over a stat ping.
        match ec::read_system_info(&ec) {
            Ok((chip_id1, chip_id2, chip_ver)) => telemetry::send(TelemetryData::Startup {
                host: services::get_host_info(),
                profile: ec.profile.id.to_string(),
                forced_profile,
                firmware: format!("IT{:02X}{:02X}-{:02X}", chip_id1, chip_id2, chip_ver),
                hram_offset: ec.hram_offset(),
                caps: Box::new(ec.profile.caps(VERSION)),
                restore_error,
            }),
            Err(e) => log::warn!("Skipping startup telemetry, EC read failed: {e}"),
        }
    }

    let _ = EC.set(ec);
    let _ = STATE.set(Mutex::new(daemon_state));
    if let Some(ec) = EC.get() {
        power_source::sync(ec);
    }

    // EC lock watchdog. On these boards a stuck port-I/O can sit on the
    // mutex for seconds; once we notice that, log loudly so users can
    // attach the line to their issue reports. Best-effort, no recovery
    // here yet — the lock will release on its own when the SMI finishes
    // or the daemon is restarted.
    thread::Builder::new()
        .name("ec-lock-watchdog".into())
        .spawn(|| {
            let mut last_warned_ms = 0u64;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let Some(ec) = EC.get() else { continue };
                let age = ec.lock_age_ms();
                if age > 2000 && age != last_warned_ms {
                    log::warn!(
                        "EC I/O lock held for {} ms — possible SMI stall or wedged batch",
                        age
                    );
                    last_warned_ms = age;
                }
                if age == 0 {
                    last_warned_ms = 0;
                }
            }
        })
        .expect("failed to spawn ec-lock-watchdog");

    #[cfg(target_os = "linux")]
    println!("Daemon started. For reading logs: \"journalctl -t lecoo-daemon -f\"");

    thread::Builder::new()
        .name("daemon-service-listener".into())
        .spawn(move || {
            process_service(rx_in_core);
        })
        .expect("failed to spawn daemon-service-listener");

    metrics::start();

    serve_forever(server.context("IPC server is not bound")?);
}
