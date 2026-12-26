use std::time::Duration;

use crate::{
    ec::{self, EcDevice},
    telemetry,
};
use anyhow::{Context, Result, anyhow, bail};
use ipc::{DaemonCommand, ErrorCode, IpcError, IpcRequest, IpcResponse, SystemInfo};
use lecoo_types::{caps::ChargeStatus, ec_types::*, metrics::Metrics, settings::CurrentSettings};

#[cfg(windows)]
const STATE_PATH: &str = "C:\\ProgramData\\LecooControl\\daemon_state.bin";
#[cfg(not(windows))]
const STATE_PATH: &str = "/var/lib/lecoo-control/daemon_state.bin";

pub trait DaemonState: Sized {
    fn load() -> Result<Self>;
    fn load_or_default() -> Self;
    fn save(&self) -> Result<()>;
    fn restore_state(&self, ec: &EcDevice) -> Result<()>;
}

impl DaemonState for CurrentSettings {
    fn save(&self) -> Result<()> {
        let dir = std::path::Path::new(STATE_PATH).parent().context("Invalid state path")?;
        std::fs::create_dir_all(dir)?;

        let tmp = format!("{STATE_PATH}.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, STATE_PATH)?;

        Ok(())
    }

    fn load() -> Result<Self> {
        match std::fs::read(STATE_PATH) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(state) => Ok(state),
                // Not JSON: most likely the bincode file of a pre-0.6 daemon
                Err(json_err) => match crate::legacy_state::decode_v2(&bytes) {
                    Some(state) => {
                        // The file itself is left alone until the next regular
                        // save, so rolling back right away still works
                        log::info!("Migrated settings from the pre-0.6 state file");
                        Ok(state)
                    }
                    None => Err(json_err).context("Failed to parse state file"),
                },
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).context("Failed to read state file"),
        }
    }

    fn load_or_default() -> Self {
        Self::load()
            .map_err(|err| log::error!("Load state error: {}", err))
            .unwrap_or_default()
    }

    fn restore_state(&self, ec: &EcDevice) -> Result<()> {
        let mut errors: Vec<String> = Vec::new();
        // The saved fan modes are about to be written, a boost is over
        crate::fan_boost::cancel();

        let step = |name: &str, result: Result<()>, errors: &mut Vec<String>| {
            if let Err(e) = result {
                log::warn!("restore {name}: {e}");
                errors.push(format!("{name}: {e}"));
            }
        };

        if !matches!(ec.profile.kbd, ec::KbdOps::None) {
            step("kbd", ec::apply_keyboard_backlight(ec, &self.keyboard_backlight), &mut errors);
        }
        if !matches!(ec.profile.led, ec::LedOps::None) {
            step("led", ec::apply_led_mode(ec, &self.led_mode), &mut errors);
        }
        if ec.profile.power.is_some() {
            step("power", ec::apply_power_profile(ec, &self.power_profile).map(|_| ()), &mut errors);
        }
        for (index, mode) in [(FanIndex::Cpu, &self.fan_mode_cpu), (FanIndex::Gpu, &self.fan_mode_gpu)] {
            if ec.profile.fan(index).is_some() {
                step("fan", ec::apply_fan_mode(ec, &index, mode), &mut errors);
            }
        }
        if !matches!(ec.profile.charge, ec::ChargeOps::None) {
            match ec::reconcile(ec, &self.charge) {
                Ok(Some(reason)) => log::info!("charge pending: {reason}"),
                Ok(None) => {}
                Err(e) => {
                    log::warn!("restore charge: {e}");
                    errors.push(format!("charge: {e}"));
                }
            }
        }

        if errors.is_empty() { Ok(()) } else { bail!("Partial restore: {}", errors.join("; ")) }
    }
}

/// The change is in force already, so a full disk is no reason to fail it. But it
/// won't survive a reboot then, and that has to be visible somewhere
pub fn persist(state: &CurrentSettings) {
    if let Err(e) = state.save() {
        log::error!("Settings not saved, they will be lost on restart: {e:#}");
    }
}

/// Picks up what was changed past the daemon: the keyboard backlight and power
/// profile hotkeys go straight to the EC.
///
/// The state stays locked over the reads. A setter writes the EC first and the
/// state second, so whatever is read here, the setter gets the last word.
pub fn adopt_hardware_state(ec: &EcDevice) {
    let Ok(mut state) = get_state() else { return };
    let before = (state.keyboard_backlight, state.power_profile);

    if !matches!(ec.profile.kbd, ec::KbdOps::None)
        && let Ok(kbd) = ec::read_keyboard_backlight(ec)
    {
        state.keyboard_backlight = kbd;
    }
    if ec.profile.power.is_some()
        && let Ok(profile) = ec::read_power_profile(ec)
    {
        state.power_profile = profile;
    }

    if before != (state.keyboard_backlight, state.power_profile) {
        persist(&state);
    }
}

const FANS: [FanIndex; 2] = [FanIndex::Cpu, FanIndex::Gpu];

/// Gives forced fans back to the EC's own thermal table, for whenever nobody is
/// left to supervise a fixed duty: standby, power-off, the daemon stopping.
/// The saved mode is not touched, so it comes back with `restore_fans`.
pub fn release_fans(ec: &EcDevice, state: &CurrentSettings) {
    // A boost forces them whatever the saved mode says
    let boosted = crate::fan_boost::cancel();
    for (fan, mode) in FANS.into_iter().zip([state.fan_mode_cpu, state.fan_mode_gpu]) {
        if (boosted || mode != FanMode::Auto)
            && ec.profile.fan(fan).is_some()
            && let Err(e) = ec::apply_fan_mode(ec, &fan, &FanMode::Auto)
        {
            log::warn!("Could not return the {fan:?} fan to the EC: {e}");
        }
    }
}

/// Undoes `release_fans`. Fans on Auto need no write
#[cfg(windows)]
pub fn restore_fans(ec: &EcDevice, state: &CurrentSettings) {
    for (fan, mode) in FANS.into_iter().zip([state.fan_mode_cpu, state.fan_mode_gpu]) {
        if mode != FanMode::Auto
            && ec.profile.fan(fan).is_some()
            && let Err(e) = ec::apply_fan_mode(ec, &fan, &mode)
        {
            log::warn!("Could not restore the {fan:?} fan mode: {e}");
        }
    }
}

pub fn do_work(req: &IpcRequest) -> IpcResponse {
    if let Some(info) = crate::UNSUPPORTED.get() {
        return IpcResponse::Error(IpcError::new(ErrorCode::UnsupportedHardware, "", Some(info.clone())));
    }
    let ec = crate::EC.get().unwrap();

    let result = match req {
        // GETTERS:
        IpcRequest::GetSystemState => get_system_state(ec),
        IpcRequest::GetFansRPM => get_fans_rpm(ec),
        IpcRequest::GetTemperatures => get_temperatures(ec),
        IpcRequest::GetChargeLimit => get_charge_limit(ec),
        IpcRequest::GetPowerProfile => get_power_profile(ec),
        IpcRequest::GetKeyboardBacklight => get_keyboard_backlight(ec),
        IpcRequest::GetChargeStatus => get_charge_status(ec),
        IpcRequest::GetBatteryInfo => get_battery_info(ec),
        // todo: `since` once there is history to page through, for now it's always the latest sample
        IpcRequest::GetMetrics { live, since: _ } => {
            // todo: move to func
            if let Some(ms) = live {
                crate::metrics::watch(std::time::Duration::from_millis(*ms as u64));
            }
            crate::metrics::METRICS
                .lock()
                .map(|m| {
                    let fan_boost_left_s = crate::fan_boost::seconds_left();
                    IpcResponse::Metrics(Metrics { fan_boost_left_s, ..m.clone() })
                })
                .map_err(|_| anyhow!("Metrics lock poisoned"))
        }

        // SETTERS:
        IpcRequest::SetPowerProfile(profile) => set_power_profile(ec, profile),
        IpcRequest::SetFanMode { fan, mode } => set_fan_mode(ec, fan, mode),
        IpcRequest::BoostFans { seconds } => boost_fans(ec, *seconds),
        IpcRequest::SetKeyboardBacklight(level) => set_keyboard_backlight(ec, level),
        IpcRequest::SetLedMode(mode) => set_led_mode(ec, mode),
        IpcRequest::FlashLed { effect, duration_ms } => flash_led(ec, effect, *duration_ms),
        IpcRequest::SetChargeIntent(intent) => set_charge_intent(ec, intent),
        IpcRequest::SetChargeLimit(limit) => set_charge_limit_legacy(ec, limit),

        // Daemon command
        IpcRequest::DaemonCommand(command) => process_daemon_command(ec, command),

        IpcRequest::Unknown => Ok(IpcResponse::Error(IpcError::new(ErrorCode::UnsupportedRequest, "", None))),
    };

    match result {
        Ok(success) => success,
        Err(err) => IpcResponse::Error(IpcError::new(ErrorCode::Internal, err.to_string(), None)),
    }
}

fn process_daemon_command(ec: &EcDevice, command: &DaemonCommand) -> Result<IpcResponse> {
    match command {
        DaemonCommand::RestoreDefaults => {
            let mut state = get_state()?;
            // Hardware defaults only. Resetting the consent flag too would
            // silently opt a user back into telemetry they had turned off.
            *state = CurrentSettings {
                telemetry_enabled: state.telemetry_enabled,
                telemetry_client_id: state.telemetry_client_id,
                ..CurrentSettings::default()
            };
            state.save()?;
            state.restore_state(ec)?;
            Ok(IpcResponse::Success)
        }

        DaemonCommand::ActivateTelemetry(is_enabled) => {
            let mut state = get_state()?;
            state.telemetry_enabled = *is_enabled;
            state.save()?;

            if *is_enabled {
                telemetry::enable();
                Ok(IpcResponse::Success)
            } else {
                telemetry::disable();
                Ok(IpcResponse::TelemetryDisabledInfo)
            }
        }

        DaemonCommand::ApplySettings => {
            let state = get_state()?;
            state.restore_state(ec)?;
            Ok(IpcResponse::Success)
        }

        DaemonCommand::GetSettings => Ok(IpcResponse::Settings(Box::new(get_state()?.clone()))),
        DaemonCommand::GetTelemetryId => Ok(IpcResponse::TelemetryId(get_state()?.telemetry_client_id)),
        DaemonCommand::GetCapabilities => {
            Ok(IpcResponse::Capabilities(Box::new(ec.profile.caps(crate::VERSION))))
        }
        DaemonCommand::SetOverheatAlert(c) => {
            let mut state = get_state()?;
            state.overheat_alert_c = *c;
            persist(&state);
            Ok(IpcResponse::Success)
        }
        DaemonCommand::SetSourceProfiles { ac, battery } => {
            let mut state = get_state()?;
            state.profile_on_ac = *ac;
            state.profile_on_battery = *battery;
            persist(&state);
            drop(state);
            crate::power_source::apply_now(ec);
            Ok(IpcResponse::Success)
        }
        DaemonCommand::SetLedOnSleep(mode) => {
            let mut state = get_state()?;
            state.led_on_sleep = *mode;
            persist(&state);
            Ok(IpcResponse::Success)
        }
        DaemonCommand::Read(addr) => Ok(IpcResponse::Byte(ec.read_abs(*addr)?)),
        #[cfg(feature = "unsafe_write_using_ipc")]
        DaemonCommand::Write(addr, val) => {
            log::warn!("Raw IPC write: {addr:#06X} = {val:#04X}");
            ec.write(ec::Addr::Reg(*addr), *val)?;
            Ok(IpcResponse::Success)
        }
        #[cfg(not(feature = "unsafe_write_using_ipc"))]
        DaemonCommand::Write(..) => Ok(IpcResponse::Error(IpcError::new(
            ErrorCode::UnsupportedRequest,
            "Daemon was built without unsafe_write_using_ipc",
            None,
        ))),

        // Reachable: any pipe client can send these. A `todo!()` here panicked
        // the connection thread and left the caller waiting for a reply that
        // never came.
        DaemonCommand::ActivateProcessSuspend(_)
        | DaemonCommand::RunPrepareShutdown
        | DaemonCommand::RunPrepareSuspend
        | DaemonCommand::RunPrepareResume => Ok(IpcResponse::Error(IpcError::new(
            ErrorCode::UnsupportedRequest,
            format!("Daemon command {command:?} is not implemented"),
            None,
        ))),
        DaemonCommand::Unknown => {
            Ok(IpcResponse::Error(IpcError::new(ErrorCode::UnsupportedRequest, "", None)))
        }
    }
}

// Getters

fn get_charge_status(ec: &EcDevice) -> Result<IpcResponse> {
    let desired = get_state()?.charge;
    let (effective, thresholds) = ec::effective_for(ec, &desired)?;

    let pending = if effective == desired {
        None
    } else {
        match ec::charge_availability(ec, &desired)? {
            ec::Availability::Blocked(reason) => Some(reason),
            _ => None,
        }
    };

    Ok(IpcResponse::ChargeStatus(ChargeStatus {
        desired,
        effective,
        soc: ec::read_battery_rsoc(ec)?,
        pending,
        thresholds,
    }))
}

fn set_charge_intent(ec: &EcDevice, intent: &ChargeIntent) -> Result<IpcResponse> {
    match ec::charge_availability(ec, intent)? {
        ec::Availability::Unsupported(reason) => {
            return Ok(IpcResponse::Error(IpcError::new(ErrorCode::UnsupportedHardware, reason, None)));
        }
        ec::Availability::Blocked(reason) => {
            get_state()?.charge = *intent;
            persist(&*get_state()?);
            return Ok(IpcResponse::Error(IpcError::new(ErrorCode::Precondition, reason, None)));
        }
        ec::Availability::Ready => {}
    }

    ec::apply_charge(ec, intent)?;
    get_state()?.charge = *intent;
    persist(&*get_state()?);
    Ok(IpcResponse::Success)
}

// todo: legacy, remove!
fn set_charge_limit_legacy(ec: &EcDevice, limit: &ChargeLimit) -> Result<IpcResponse> {
    let (min, max) = limit.as_percent();
    let intent = if max >= 100 || (min == 0 && max == 0) {
        ChargeIntent::Full
    } else {
        ChargeIntent::Preserve(Some(ChargeRange { min, max }))
    };
    set_charge_intent(ec, &intent)
}

fn get_charge_limit(ec: &EcDevice) -> Result<IpcResponse> {
    let (min, max) = ec::read_charge_limit(ec)?;
    let current = ec::read_battery_rsoc(ec)?;
    Ok(IpcResponse::ChargeLimit { min, max, current })
}

fn get_battery_info(ec: &EcDevice) -> Result<IpcResponse> {
    if ec.profile.battery_gauge.is_none() {
        return Ok(IpcResponse::Error(IpcError::new(
            ErrorCode::UnsupportedHardware,
            "Battery gauge is not supported on this board",
            None,
        )));
    }
    let info = ec::read_battery_info(ec)?;
    Ok(IpcResponse::BatteryInfo(info))
}

fn get_power_profile(ec: &EcDevice) -> Result<IpcResponse> {
    let profile = ec::read_power_profile(ec)?;
    Ok(IpcResponse::PowerLimit(profile))
}

fn get_keyboard_backlight(ec: &EcDevice) -> Result<IpcResponse> {
    let level = ec::read_keyboard_backlight(ec)?;
    Ok(IpcResponse::KeyboardBacklight(level))
}

fn get_system_state(ec: &EcDevice) -> Result<IpcResponse> {
    let (chip_id1, chip_id2, chip_ver) = ec::read_system_info(ec)?;

    let chip = format!("IT{:02X}{:02X}", chip_id1, chip_id2);
    let revision = format!("{:02X}", chip_ver);

    let info = SystemInfo {
        chip,
        revision,
        hram_offset: ec.hram_offset(),
        daemon_version: crate::VERSION.to_string(),
    };
    Ok(IpcResponse::SystemInfo(info))
}

fn get_fans_rpm(ec: &EcDevice) -> Result<IpcResponse> {
    let (cpu, gpu) = ec::read_fans_rpm(ec)?;
    Ok(IpcResponse::FanRpm { cpu, gpu })
}

fn get_temperatures(ec: &EcDevice) -> Result<IpcResponse> {
    let (cpu_c, sys_c) = ec::read_temperatures(ec)?;
    Ok(IpcResponse::Temps { cpu_c, sys_c })
}

// Setters

#[inline]
pub fn get_state() -> Result<std::sync::MutexGuard<'static, CurrentSettings>> {
    crate::STATE
        .get()
        .ok_or_else(|| anyhow!("State not initialized. How did you get here?"))?
        // Blocking on purpose: with `try_lock` a setter that raced the metrics
        // tick had already written the EC, then failed to record it and
        // reported an error for a change that did happen.
        .lock()
        .map_err(|_| anyhow!("State lock poisoned"))
}

fn set_keyboard_backlight(ec: &EcDevice, level: &KeyboardBacklightLevel) -> Result<IpcResponse> {
    ec::apply_keyboard_backlight(ec, level)?;
    let mut state = get_state()?;
    state.keyboard_backlight = *level;
    persist(&state);
    Ok(IpcResponse::Success)
}

fn set_fan_mode(ec: &EcDevice, fan: &FanIndex, mode: &FanMode) -> Result<IpcResponse> {
    ec::apply_fan_mode(ec, fan, mode)?;
    let mut state = get_state()?;
    match fan {
        FanIndex::Cpu => state.fan_mode_cpu = *mode,
        FanIndex::Gpu => state.fan_mode_gpu = *mode,
    }
    persist(&state);
    drop(state);

    // Picking a mode ends a boost, and the other fan has to come down as well
    if crate::fan_boost::cancel() {
        crate::fan_boost::apply_saved(ec)?;
    }
    Ok(IpcResponse::Success)
}

fn boost_fans(ec: &'static EcDevice, seconds: u16) -> Result<IpcResponse> {
    if ec.profile.fans.is_empty() {
        return Ok(IpcResponse::Error(IpcError::new(
            ErrorCode::UnsupportedHardware,
            format!("Board {} has no fan control", ec.profile.id),
            None,
        )));
    }
    crate::fan_boost::run(ec, seconds)?;
    Ok(IpcResponse::Success)
}

fn set_power_profile(ec: &EcDevice, profile: &PowerProfile) -> Result<IpcResponse> {
    ec::apply_power_profile(ec, profile)?;
    let mut state = get_state()?;
    state.power_profile = *profile;
    persist(&state);
    Ok(IpcResponse::Success)
}

fn set_led_mode(ec: &EcDevice, mode: &PowerLedMode) -> Result<IpcResponse> {
    ec::apply_led_mode(ec, mode)?;
    let mut state = get_state()?;
    state.led_mode = *mode;
    persist(&state);
    Ok(IpcResponse::Success)
}

fn flash_led(ec: &'static EcDevice, effect: &BreathConfig, duration_ms: u16) -> Result<IpcResponse> {
    let restore = get_state()?.led_mode;
    ec::flash_led(ec, *effect, Duration::from_millis(duration_ms as u64), restore)?;
    Ok(IpcResponse::Success)
}
