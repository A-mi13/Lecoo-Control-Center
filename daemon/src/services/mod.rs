#![allow(dead_code)]
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread::JoinHandle,
};

#[cfg(target_os = "linux")]
pub mod systemd_service;
#[cfg(target_os = "windows")]
pub mod win_service;
#[cfg(target_os = "windows")]
mod win_standby;

#[cfg(target_os = "linux")]
pub use systemd_service::{get_board_name, get_host_info, init_logger};
#[cfg(target_os = "windows")]
pub use win_service::{ac_online, battery_percent, get_board_name, get_host_info, init_logger};

/// Battery level as the kernel reports it
#[cfg(target_os = "linux")]
pub fn battery_percent() -> Option<u8> {
    ["BAT0", "BAT1"]
        .iter()
        .find_map(|bat| std::fs::read_to_string(format!("/sys/class/power_supply/{bat}/capacity")).ok())
        .and_then(|s| s.trim().parse().ok())
        .filter(|p| *p <= 100)
}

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

static CLEANUP_DONE: AtomicBool = AtomicBool::new(false);

/// The core has handled `SystemShuttingDown`, the process may go
pub fn cleanup_done() {
    CLEANUP_DONE.store(true, Ordering::Release);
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
            match win_service::run_as_service(tx) {
                // Stopped. The main thread is parked in accept() and would keep the
                // process alive, serving clients and poking the EC next to the
                // daemon that replaces this one during an update
                Ok(()) => std::process::exit(0),
                Err(e) => log::error!("Windows service listener failed: {e}"),
            }
        })
        .expect("failed to spawn service-listener")
}
