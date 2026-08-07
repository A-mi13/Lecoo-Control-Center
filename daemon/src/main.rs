// #![windows_subsystem = "windows"]

use anyhow::{Context, Result};
use ipc::{CurrentSettings, IpcConnection, IpcRequest, IpcServer};
use std::{sync::{Mutex, OnceLock}, thread};

use crate::handlers::DaemonState;

pub mod ec;
mod handlers;
mod services;
mod telemetry;

pub static EC: OnceLock<ec::EcDevice> = OnceLock::new();
pub static STATE: OnceLock<Mutex<CurrentSettings>> = OnceLock::new();
pub static UNSUPPORTED: OnceLock<ipc::UnsupportedInfo> = OnceLock::new();

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn resolve_profile(args: &[String], board: &str) -> Option<&'static ec::BoardProfile> {
    if let Some(i) = args.iter().position(|a| a == "--profile") {
        let id = args.get(i + 1)?;
        return match ec::by_id(id) {
            Some(p) => { log::warn!("Forced board profile: {}", p.id); Some(p) }
            None => {
                log::error!("Unknown profile id: {id}. Known: {}",
                    ec::PROFILES.iter().map(|p| p.id).collect::<Vec<_>>().join(", "));
                None
            }
        };
    }
    ec::detect(board)
}

fn process_ipc_connection(mut conn: IpcConnection) {
    thread::spawn(move || {
        if let Err(e) = conn.accept_handshake() {
            log::error!("Handshake rejected: {}", e);
            return;
        }

        loop {
            match conn.recv::<IpcRequest>() {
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
                        if let Ok(state) = STATE.get().unwrap().try_lock() {
                            let _ = state.save();
                        } else {
                            log::warn!(
                                "Could not acquire lock to save state on connection reset"
                            );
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
    use ipc::{PowerLedMode, BreathConfig};
    let ec = EC.get().unwrap();

    let read_and_save_state = |ec: &ec::EcDevice| {
        if let Ok(mut state) = handlers::get_state() {
            let _ = ec::read_keyboard_backlight(ec).map(|kbd| state.keyboard_backlight = kbd);
            let _ = ec::read_power_profile(ec).map(|profile| state.power_profile = profile);
            // Only adopt the EC's charge state when it agrees with what the
            // user asked for. A desired intent that couldn't be applied yet
            // (daemon replied Precondition and stored it) must survive sleep
            // and shutdown, otherwise saving `effective` here silently
            // discards the request and the post-boot reconcile has nothing
            // left to apply.
            if let Ok((effective, _)) = ec::effective_charge(ec) {
                if ec::charge_availability(ec, &state.charge)
                    .map(|a| matches!(a, ec::Availability::Ready))
                    .unwrap_or(false)
                {
                    state.charge = effective;
                }
            }
            let _ = state.save();
        } else {
            log::error!("Incomplete state save on event");
        }
    };

    loop {
        let Ok(event) = rx_in_core.recv() else { break };

        match event {
            services::InternalEvent::SystemShuttingDown | services::InternalEvent::SystemHibernating => {
                let _ = ec::apply_led_mode(ec, &PowerLedMode::Auto);
                read_and_save_state(ec);
            }

            services::InternalEvent::SystemSleeping => {
                let _ = ec::apply_led_mode(ec, &PowerLedMode::Animation(BreathConfig::sleep()));
                read_and_save_state(ec);
            }

            services::InternalEvent::SystemWakingUp => {
                let _ = handlers::get_state().map(|state| state.restore_state(ec));
            }

            services::InternalEvent::ChargerConnected => {
                if let Ok(state) = handlers::get_state() {
                    let desired = state.charge;
                    drop(state);
                    if let Err(e) = ec::reconcile(ec, &desired) {
                        log::warn!("charge reconcile on AC connect: {e}");
                    }
                }
                if let Ok(current) = ec::read_battery_rsoc(ec) {
                    let stop = ec::charge_stop_level(ec);
                    let _ = ec::apply_battery_leds(ec, current < stop, current >= stop);
                }
            }

            services::InternalEvent::ChargerDisconnected => {
                let _ = ec::apply_battery_leds(ec, false, false);
            }

            #[cfg(windows)]
            services::InternalEvent::Inited => {}
        }
    }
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
        let _ = rx_in_core.recv();
        thread::sleep(std::time::Duration::from_secs(2));
    } else {
        println!("The daemon has been launched in manual mode! Please, run it as a service. Otherwise, it will not work properly.");
        log::warn!("The daemon has been launched in manual mode! Please, run it as a service. Otherwise, it will not work properly.");
    }

    // Linux just start the service
    #[cfg(not(windows))]
    let _service_worker = services::start(tx_to_core);

    let server = IpcServer::bind();

    let insecure_mode = args.iter().any(|arg| arg == "--insecure");
    let board = services::get_board_name();

    let device = match resolve_profile(&args, &board) {
        Some(profile) => {
            log::info!("Detected motherboard {}.", profile.id);
            Some(ec::EcDevice::new_with_profile(profile, insecure_mode)?)
        }
        None => {
            if insecure_mode {
                log::error!("--insecure requires an explicit --profile <id>. Known: {}",
                    ec::PROFILES.iter().map(|p| p.id).collect::<Vec<_>>().join(", "));
            }
            None
        }
    };

    let Some(ec) = device else {
        let chip = ec::probe_chip_only()
            .map(|(id1, id2, ver)| format!("IT{:02X}{:02X}-{:02X}", id1, id2, ver));

        let _ = UNSUPPORTED.set(ipc::UnsupportedInfo {
            board: board.clone(),
            chip,
        });
        log::error!("Unsupported motherboard: {board}. Serving Unsupported over IPC.");
        serve_forever(server.context("Failed to bind IPC server")?);
    };

    if args.iter().any(|a| a == "--dump-profile") {
        println!("{}", ec::dump_profile(&ec)?);
        return Ok(());
    }

    let daemon_state = CurrentSettings::load_or_default();
    if let Err(e) = daemon_state.restore_state(&ec) {
        log::error!("Failed to restore EC state: {}", e);
    }

    telemetry::init(daemon_state.telemetry_enabled, daemon_state.telemetry_client_id);

    if daemon_state.telemetry_enabled {
        // Telemetry is optional, so a failed EC read must not take the daemon
        // down with it. On Linux the /dev/port backend can genuinely fail here,
        // and `?` would have refused to start the service over a stat ping.
        match ec::read_system_info(&ec) {
            Ok((chip_id1, chip_id2, chip_ver)) => {
                let (cpu_name, os_name, motherboard) = services::get_system_info();
                telemetry::send(ipc::TelemetryData::Startup {
                    firmware: format!("IT{:02X}{:02X}-{:02X}", chip_id1, chip_id2, chip_ver),
                    offset: ec.hram_offset(),
                    cpu: cpu_name,
                    os: os_name,
                    motherboard,
                });
            }
            Err(e) => log::warn!("Skipping startup telemetry, EC read failed: {e}"),
        }
    }

    let _ = EC.set(ec);
    let _ = STATE.set(Mutex::new(daemon_state));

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
                let Some(ec) = EC.get() else { continue; };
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

    #[cfg(target_os="linux")]
    println!("Daemon started. For reading logs: \"journalctl -t lecoo-daemon -f\"");

    thread::Builder::new()
        .name("daemon-service-listener".into())
        .spawn(move || {
            process_service(rx_in_core);
        })
        .expect("failed to spawn daemon-service-listener");

    serve_forever(server.context("Failed to bind IPC server")?);
}
