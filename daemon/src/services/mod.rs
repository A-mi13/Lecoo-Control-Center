#![allow(dead_code)]
use std::{sync::mpsc::Sender, thread::JoinHandle};

#[cfg(target_os = "linux")]
pub mod systemd_service;
#[cfg(target_os = "windows")]
pub mod win_service;
#[cfg(target_os = "windows")]
mod win_standby;

#[cfg(target_os = "linux")]
pub use systemd_service::{get_board_name, get_host_info, init_logger};
#[cfg(target_os = "windows")]
pub use win_service::{ac_online, get_board_name, get_host_info, init_logger};

/// Unknown on Linux until logind reports a change
#[cfg(not(windows))]
pub fn ac_online() -> Option<bool> {
    None
}

/// The laptop is in Modern Standby right now. Always false on Linux
pub fn in_standby() -> bool {
    #[cfg(windows)]
    return win_standby::in_standby();
    #[cfg(not(windows))]
    false
}

#[derive(Debug, Clone, Copy)]
pub enum InternalEvent {
    SystemShuttingDown,
    SystemSleeping,
    SystemHibernating,
    SystemWakingUp,
    ChargerConnected,
    ChargerDisconnected,
    /// Modern Standby. Separate from sleeping and waking up: the EC keeps its
    /// settings through it, only the LED ring and forced fans have to change
    #[cfg(windows)]
    StandbyEntered,
    #[cfg(windows)]
    StandbyLeft,
    #[cfg(windows)]
    Inited,
}

pub fn start(tx: Sender<InternalEvent>) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("service-listener".into())
        .spawn(move || {
            #[cfg(target_os = "linux")]
            if let Err(e) = systemd_service::run_as_service(tx) {
                log::error!("logind listener failed: {e}");
            }
            #[cfg(windows)]
            if let Err(e) = win_service::run_as_service(tx) {
                log::error!("Windows service listener failed: {e}");
            }
        })
        .expect("failed to spawn service-listener")
}
