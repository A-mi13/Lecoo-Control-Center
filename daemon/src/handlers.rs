use anyhow::{Context, Result, anyhow, bail};
use ipc::{
    ChargeIntent, ChargeLimit, ChargeRange, CurrentSettings, DaemonCommand, DaemonResponse,
    FanIndex, FanMode, IpcRequest, IpcResponse, KeyboardBacklightLevel, PowerLedMode, PowerProfile,
};
use crate::{ec::{self, EcDevice}, telemetry};

#[cfg(windows)]
const STATE_PATH: &str = "C:\\ProgramData\\LecooControl\\daemon_state.bin";
#[cfg(not(windows))]
const STATE_PATH: &str = "/var/lib/lecoo-control/daemon_state.bin";

/// Decodes a persisted state blob, falling back to defaults for anything this
/// build can't use.
///
/// The schema version is read on its own first. Decoding the whole struct up
/// front cannot work across a layout change — it fails on some later field and
/// never reaches a `state.version` check — which is why upgrading from 0.4.x
/// logged "Failed decode state file!" rather than resetting cleanly. A version
/// mismatch (or a blob that decodes to the current version but is truncated or
/// otherwise malformed) is a reset, not an error: settings are re-derivable and
/// refusing to start over a stale file would be worse.
fn decode_state(bytes: &[u8]) -> CurrentSettings {
    let cfg = bincode::config::standard();

    let version: u16 = match bincode::decode_from_slice(bytes, cfg) {
        Ok((v, _)) => v,
        Err(e) => {
            log::warn!("Cannot read state schema version ({e}); resetting to defaults");
            return CurrentSettings::default();
        }
    };

    if version != ipc::SETINGS_SCHEMA_VER {
        log::warn!(
            "State schema {} != {}, resetting to defaults",
            version,
            ipc::SETINGS_SCHEMA_VER
        );
        return CurrentSettings::default();
    }

    // The version matching doesn't prove the rest is ours: an older file's
    // first field can coincidentally encode to the same number.
    match bincode::decode_from_slice::<CurrentSettings, _>(bytes, cfg) {
        Ok((state, consumed)) if consumed == bytes.len() => state,
        Ok((_, consumed)) => {
            log::warn!(
                "State file has {} trailing byte(s) — not written by this schema; \
                 resetting to defaults",
                bytes.len() - consumed
            );
            CurrentSettings::default()
        }
        Err(e) => {
            log::warn!("Failed to decode state file ({e}); resetting to defaults");
            CurrentSettings::default()
        }
    }
}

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

        let file = std::fs::File::create(STATE_PATH)?;
        let mut writer = std::io::BufWriter::new(file);

        bincode::encode_into_std_write(self, &mut writer, bincode::config::standard())?;
        Ok(())
    }

    fn load() -> Result<Self> {
        if !std::fs::exists(STATE_PATH).context("Cannot get access to state file")? {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(STATE_PATH).context("Failed to open state file")?;
        Ok(decode_state(&bytes))
    }

    fn load_or_default() -> Self {
        Self::load().map_err(|err| log::error!("Load state error: {}", err)).unwrap_or_default()
    }

    fn restore_state(&self, ec: &EcDevice) -> Result<()> {
        let mut errors: Vec<String> = Vec::new();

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
        for (index, mode) in [
            (FanIndex::Cpu, &self.fan_mode_cpu),
            (FanIndex::Gpu, &self.fan_mode_gpu),
        ] {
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

pub fn do_work(req: &IpcRequest) -> IpcResponse {
    if let Some(info) = crate::UNSUPPORTED.get() {
        return IpcResponse::Unsupported(info.clone());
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
        IpcRequest::GetCapabilities => get_capabilities(ec),
        IpcRequest::GetChargeStatus => get_charge_status(ec),

        // SETTERS:
        IpcRequest::SetPowerProfile(profile) => set_power_profile(ec, profile),
        IpcRequest::SetFanMode { fan, mode } => set_fan_mode(ec, fan, mode),
        IpcRequest::SetKeyboardBacklight(level) => set_keyboard_backlight(ec, level),
        IpcRequest::SetLedMode(mode) => set_led_mode(ec, mode),
        IpcRequest::SetChargeIntent(intent) => set_charge_intent(ec, intent),
        IpcRequest::SetChargeLimit(limit) => set_charge_limit_legacy(ec, limit),

        // Daemon command
        IpcRequest::DaemonCommand(command) => process_daemon_command(ec, command),
    };

    match result {
        Ok(success) => success,
        Err(err) => IpcResponse::Error(format!("Processing request failed: {}", err)),
    }
}

fn process_daemon_command(ec: &EcDevice, command: &DaemonCommand) -> Result<IpcResponse> {
    match command {
        DaemonCommand::RestoreDefaults => {
            let mut state = get_state()?;
            *state = CurrentSettings::default();
            state.save()?;
            state.restore_state(ec)?;
            Ok(IpcResponse::Success)
        },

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
        },

        DaemonCommand::ApplySettings => {
            let state = get_state()?;
            state.restore_state(ec)?;
            Ok(IpcResponse::Success)
        }
        DaemonCommand::GetSettings => Ok(IpcResponse::DaemonResponse(DaemonResponse::Settings(get_state()?.clone()))),
        DaemonCommand::GetTelemetryId => Ok(IpcResponse::DaemonResponse(DaemonResponse::TelemetryId(get_state()?.telemetry_client_id))),

        // Reachable: any pipe client can send these. A `todo!()` here panicked
        // the connection thread and left the caller waiting for a reply that
        // never came.
        other => Ok(IpcResponse::Error(format!(
            "Daemon command {other:?} is not implemented"
        ))),
    }
}

// Getters

fn get_capabilities(ec: &EcDevice) -> Result<IpcResponse> {
    Ok(IpcResponse::Capabilities(Box::new(ec.profile.caps(crate::VERSION))))
}

fn get_charge_status(ec: &EcDevice) -> Result<IpcResponse> {
    let desired = get_state()?.charge;
    let (effective, thresholds) = ec::effective_charge(ec)?;

    let pending = if effective == desired {
        None
    } else {
        match ec::charge_availability(ec, &desired)? {
            ec::Availability::Blocked(reason) => Some(reason),
            _ => None,
        }
    };

    Ok(IpcResponse::ChargeStatus(ipc::ChargeStatus {
        desired,
        effective,
        soc: ec::read_battery_rsoc(ec)?,
        pending,
        thresholds,
    }))
}

fn set_charge_intent(ec: &EcDevice, intent: &ChargeIntent) -> Result<IpcResponse> {
    match ec::charge_availability(ec, intent)? {
        ec::Availability::Unsupported(reason) => return Ok(IpcResponse::Error(reason)),
        ec::Availability::Blocked(reason) => {
            get_state()?.charge = *intent;
            let _ = get_state()?.save();
            return Ok(IpcResponse::Precondition(reason));
        }
        ec::Availability::Ready => {}
    }

    ec::apply_charge(ec, intent)?;
    get_state()?.charge = *intent;
    let _ = get_state()?.save();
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
    Ok(IpcResponse::ChargeLimit(min, max, current))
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

    let chip_name = format!("IT{:02X}{:02X}", chip_id1, chip_id2);
    let revision = format!("{:02X}", chip_ver);

    Ok(IpcResponse::SystemInfo(chip_name, revision, ec.hram_offset(), crate::VERSION.to_string()))
}

fn get_fans_rpm(ec: &EcDevice) -> Result<IpcResponse> {
    let (cpu_rpm, gpu_rpm) = ec::read_fans_rpm(ec)?;
    Ok(IpcResponse::FanRPM(cpu_rpm, gpu_rpm))
}

fn get_temperatures(ec: &EcDevice) -> Result<IpcResponse> {
    let (cpu_temp, sys_temp) = ec::read_temperatures(ec)?;
    Ok(IpcResponse::Temp(cpu_temp, sys_temp))
}

// Setters

#[inline]
pub fn get_state() -> Result<std::sync::MutexGuard<'static, CurrentSettings>> {
    crate::STATE
        .get()
        .ok_or_else(|| anyhow!("State not initialized. How did you get here?"))?
        .try_lock()
        .map_err(|_| anyhow!("State locked, cannot acquire lock"))
}

fn set_keyboard_backlight(ec: &EcDevice, level: &KeyboardBacklightLevel) -> Result<IpcResponse> {
    ec::apply_keyboard_backlight(ec, level)?;
    let mut state = get_state()?;
    state.keyboard_backlight = *level;
    let _ = state.save();
    Ok(IpcResponse::Success)
}

fn set_fan_mode(ec: &EcDevice, fan: &FanIndex, mode: &FanMode) -> Result<IpcResponse> {
    ec::apply_fan_mode(ec, fan, mode)?;
    let mut state = get_state()?;
    match fan {
        FanIndex::Cpu => state.fan_mode_cpu = *mode,
        FanIndex::Gpu => state.fan_mode_gpu = *mode,
    }
    let _ = state.save();
    Ok(IpcResponse::Success)
}

fn set_power_profile(ec: &EcDevice, profile: &PowerProfile) -> Result<IpcResponse> {
    ec::apply_power_profile(ec, profile)?;
    let mut state = get_state()?;
    state.power_profile = *profile;
    let _ = state.save();
    Ok(IpcResponse::Success)
}

fn set_led_mode(ec: &EcDevice, mode: &PowerLedMode) -> Result<IpcResponse> {
    ec::apply_led_mode(ec, mode)?;
    let mut state = get_state()?;
    state.led_mode = *mode;
    let _ = state.save();
    Ok(IpcResponse::Success)
}

#[cfg(test)]
mod state_schema_tests {
    use super::*;
    use bincode::Encode;
    use ipc::{ChargeLimit, KeyboardBacklightLevel, PowerLedMode};

    /// Byte-exact mirror of the pre-v2 `CurrentSettings`: no `version` field,
    /// old field order, `ChargeLimit` instead of `ChargeIntent`.
    #[derive(Encode)]
    struct CurrentSettingsV1 {
        power_profile: PowerProfile,
        keyboard_backlight: KeyboardBacklightLevel,
        fan_mode_cpu: FanMode,
        fan_mode_gpu: FanMode,
        charge_limit: ChargeLimit,
        led_mode: PowerLedMode,
        telemetry_enabled: bool,
        telemetry_client_id: u64,
    }

    fn encode<T: Encode>(v: &T) -> Vec<u8> {
        bincode::encode_to_vec(v, bincode::config::standard()).unwrap()
    }

    /// A 0.4.x state file must reset to defaults, not surface a decode error.
    #[test]
    fn v1_state_file_resets_to_defaults() {
        let bytes = encode(&CurrentSettingsV1 {
            power_profile: PowerProfile::Default,
            keyboard_backlight: KeyboardBacklightLevel::Medium,
            fan_mode_cpu: FanMode::Auto,
            fan_mode_gpu: FanMode::Auto,
            charge_limit: ChargeLimit::Balanced,
            led_mode: PowerLedMode::Auto,
            telemetry_enabled: true,
            telemetry_client_id: 12725305564705168898,
        });

        let state = decode_state(&bytes);
        assert_eq!(state.version, ipc::SETINGS_SCHEMA_VER);
        assert_eq!(state.power_profile, CurrentSettings::default().power_profile);
    }

    /// Nastier variant: `PowerProfile::Performance` encodes to 2, which equals
    /// SETINGS_SCHEMA_VER, so the version gate alone would wave this through.
    /// It must still be rejected rather than pushed to the EC as if it were ours.
    #[test]
    fn v1_file_whose_first_byte_matches_schema_version_is_rejected() {
        let bytes = encode(&CurrentSettingsV1 {
            power_profile: PowerProfile::Performance,
            keyboard_backlight: KeyboardBacklightLevel::Low,
            fan_mode_cpu: FanMode::Auto,
            fan_mode_gpu: FanMode::Auto,
            charge_limit: ChargeLimit::FullCapacity,
            led_mode: PowerLedMode::Auto,
            telemetry_enabled: true,
            telemetry_client_id: 7,
        });
        assert_eq!(bytes[0] as u16, ipc::SETINGS_SCHEMA_VER, "precondition");

        let state = decode_state(&bytes);
        let default = CurrentSettings::default();
        assert_eq!(state.version, default.version);
        assert_eq!(state.keyboard_backlight, default.keyboard_backlight);
        assert_eq!(state.fan_mode_cpu, default.fan_mode_cpu);
    }

    /// A round trip of the current schema must survive untouched.
    #[test]
    fn current_schema_round_trips() {
        let mut original = CurrentSettings::default();
        original.power_profile = PowerProfile::Performance;
        original.fan_mode_cpu = FanMode::Full;
        original.telemetry_client_id = 424242;

        let state = decode_state(&encode(&original));
        assert_eq!(state.power_profile, PowerProfile::Performance);
        assert_eq!(state.fan_mode_cpu, FanMode::Full);
        assert_eq!(state.telemetry_client_id, 424242);
    }

    #[test]
    fn empty_or_truncated_file_resets_to_defaults() {
        assert_eq!(decode_state(&[]).version, ipc::SETINGS_SCHEMA_VER);
        assert_eq!(decode_state(&[2]).version, ipc::SETINGS_SCHEMA_VER);
    }
}
