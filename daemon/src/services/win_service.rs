use file_rotate::compression::Compression;
use file_rotate::suffix::AppendCount;
use file_rotate::{ContentLimit, FileRotate};
use lecoo_types::telemetry::HostInfo;
use log::{LevelFilter, info};
use simplelog::{Config, WriteLogger};
use std::fs::create_dir_all;
use std::path::Path;
use std::sync::{OnceLock, mpsc::Sender};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows_service::service::ServiceType;
use windows_service::{
    define_windows_service,
    service::{
        PowerEventParam, ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
    },
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
};
use winreg::RegKey;
use winreg::enums::*;

use crate::services::{CLEANUP_DONE, InternalEvent, win_standby};

/// Windows itself gives services about 5 s on shutdown
const CLEANUP_LIMIT: Duration = Duration::from_millis(4500);
const SERVICE_NAME: &str = "LecooControlDaemon";
static EVENT_SENDER: OnceLock<Sender<InternalEvent>> = OnceLock::new();

define_windows_service!(ffi_service_main, my_service_main);

pub fn run_as_service(tx: Sender<InternalEvent>) -> Result<(), windows_service::Error> {
    let _ = EVENT_SENDER.set(tx);
    service_dispatcher::start(SERVICE_NAME, ffi_service_main)
}

/// The SMBIOS mirror the firmware publishes at boot. Same source the DMI files
/// expose on Linux, so both platforms report comparable strings.
const BIOS_KEY: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";

/// Empty values are treated as absent, same as on Linux.
fn bios_value(name: &str) -> Option<String> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(BIOS_KEY)
        .and_then(|key| key.get_value::<String, _>(name))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn get_board_name() -> String {
    bios_value("BaseBoardProduct").unwrap_or_else(|| "Unknown Motherboard".to_string())
}

pub fn get_host_info() -> HostInfo {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    let cpu = hklm
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0")
        .and_then(|key| key.get_value::<String, _>("ProcessorNameString"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "Unknown CPU".to_string());

    let (mut os_name, os_build) = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .map(|key| {
            let name = key.get_value::<String, _>("ProductName").unwrap_or_else(|_| "Windows".to_string());
            let build = key.get_value::<String, _>("CurrentBuild").unwrap_or_else(|_| "0".to_string());
            (name, build)
        })
        .unwrap_or_else(|_| ("Windows".to_string(), "0".to_string()));

    // ProductName was frozen at "Windows 10" for 11 as well; the build tells the truth.
    if os_name.contains("Windows 10") && os_build.parse::<u32>().unwrap_or(0) >= 22000 {
        os_name = os_name.replace("Windows 10", "Windows 11");
    }

    let bios = match (bios_value("BIOSVersion"), bios_value("BIOSReleaseDate")) {
        (Some(version), Some(date)) => Some(format!("{version} ({date})")),
        (version, _) => version,
    };

    HostInfo {
        vendor: bios_value("SystemManufacturer").unwrap_or_default(),
        product: bios_value("SystemProductName").unwrap_or_default(),
        motherboard: get_board_name(),
        bios,
        cpu,
        os: format!("{os_name} (Build {os_build})"),
        arch: std::env::consts::ARCH.to_string(),
    }
}

fn my_service_main(_arguments: Vec<std::ffi::OsString>) {
    info!("Starting {}...", SERVICE_NAME);
    let tx = EVENT_SENDER.get().expect("TX not initialized");
    let tx_init = tx.clone();
    let (tx_to_stop, rx_to_stop) = std::sync::mpsc::channel();

    let status_handle = service_control_handler::register(
        SERVICE_NAME,
        move |control_event| -> ServiceControlHandlerResult {
            match control_event {
                ServiceControl::Stop | ServiceControl::Shutdown => {
                    // A hibernation before may have left it set
                    CLEANUP_DONE.store(false, Ordering::Release);
                    let _ = tx.send(InternalEvent::SystemShuttingDown);
                    let _ = tx_to_stop.send(());
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,

                ServiceControl::PowerEvent(power_event) => {
                    match power_event {
                        PowerEventParam::PowerStatusChange => {
                            if let Some(ac) = ac_online() {
                                let _ = tx.send(if ac {
                                    InternalEvent::ChargerConnected
                                } else {
                                    InternalEvent::ChargerDisconnected
                                });
                            }
                        }

                        PowerEventParam::Suspend => {
                            // Fast Startup and hibernation, the LED must not stay on through those.
                            // In Modern Standby it's not a power-off yet: win_standby sends
                            // SystemHibernating itself if the laptop dozes off for real
                            if !win_standby::in_standby() {
                                let _ = tx.send(InternalEvent::SystemHibernating);
                            }
                        }

                        PowerEventParam::ResumeAutomatic | PowerEventParam::ResumeSuspend => {
                            win_standby::mark_awake();
                            let _ = tx.send(InternalEvent::SystemWakingUp);
                        }

                        _ => {}
                    }
                    ServiceControlHandlerResult::NoError
                }
                _ => ServiceControlHandlerResult::NotImplemented,
            }
        },
    )
    .expect("Failed to register service control handler");

    // Notify the Service Control Manager that the service is running & ready
    let next_status = ServiceStatus {
        service_type:      ServiceType::OWN_PROCESS,
        current_state:     ServiceState::Running,
        controls_accepted: ServiceControlAccept::STOP
            | ServiceControlAccept::POWER_EVENT
            | ServiceControlAccept::SHUTDOWN,
        exit_code:         ServiceExitCode::Win32(0),
        checkpoint:        0,
        wait_hint:         Duration::default(),
        process_id:        None,
    };
    status_handle.set_service_status(next_status).unwrap();
    win_standby::watch(tx_init.clone());
    tx_init.send(InternalEvent::Inited).unwrap();

    let _ = rx_to_stop.recv();

    // Leaving before the fans are back under the EC's control would leave them
    // forced with nobody around, and a stuck EC transaction can take seconds
    let _ = status_handle.set_service_status(ServiceStatus {
        service_type:      ServiceType::OWN_PROCESS,
        current_state:     ServiceState::StopPending,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code:         ServiceExitCode::Win32(0),
        checkpoint:        1,
        wait_hint:         CLEANUP_LIMIT + Duration::from_secs(1),
        process_id:        None,
    });
    let deadline = Instant::now() + CLEANUP_LIMIT;
    // No EC yet means nothing was set and nobody will answer
    while crate::EC.get().is_some() && !CLEANUP_DONE.load(Ordering::Acquire) {
        if Instant::now() >= deadline {
            log::error!("Cleanup took too long, the fans may still be forced");
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    info!("TIME TO STOP!");
    status_handle
        .set_service_status(ServiceStatus {
            service_type:      ServiceType::OWN_PROCESS,
            current_state:     ServiceState::Stopped,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code:         ServiceExitCode::Win32(0),
            checkpoint:        0,
            wait_hint:         Duration::default(),
            process_id:        None,
        })
        .unwrap();
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
struct SystemPowerStatus {
    ac_line_status:         u8,
    battery_flag:           u8,
    battery_life_percent:   u8,
    system_status_flag:     u8,
    battery_life_time:      u32,
    battery_full_life_time: u32,
}

fn power_status() -> Option<SystemPowerStatus> {
    let mut status = SystemPowerStatus::default();
    (unsafe { GetSystemPowerStatus(&mut status) } != 0).then_some(status)
}

/// Battery level, None if Windows can't tell, which it reports as 255
pub fn battery_percent() -> Option<u8> {
    power_status().map(|s| s.battery_life_percent).filter(|p| *p <= 100)
}

/// None if Windows can't tell, which it reports as 255
pub fn ac_online() -> Option<bool> {
    match power_status()?.ac_line_status {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

unsafe extern "system" {
    fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
}

pub fn init_logger() {
    let log_dir = Path::new("C:\\ProgramData\\LecooControl");
    if !log_dir.exists() {
        let _ = create_dir_all(log_dir);
    }

    let log_file = log_dir.join("daemon.log");

    let writer = FileRotate::new(
        log_file,
        AppendCount::new(3),
        ContentLimit::Bytes(5 * 1024 * 1024),
        Compression::None,
        None,
    );

    // Built rather than installed: telemetry wraps it to forward error records.
    let inner = WriteLogger::new(LevelFilter::Info, Config::default(), writer);

    crate::telemetry::install_logger(inner, LevelFilter::Info);
    crate::telemetry::install_panic_hook();
}
