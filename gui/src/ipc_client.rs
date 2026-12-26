use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use ipc::{ErrorCode, IpcError, IpcRequest, IpcResponse};
use lecoo_types::ec_types::{BatteryInfo, ChargeIntent, ChargeRange};
use lecoo_types::metrics::Sample;

use crate::power_status;
use crate::state::{BatteryView, CapabilitiesView, ChargeState, SettingsView, Telemetry};

/// The gauge moves slowly and costs 15 EC reads, more than the rest of a tick
/// put together, so it is only sampled now and then.
const BATTERY_REFRESH: Duration = Duration::from_secs(30);

/// Stable string key for an intent, used to match the daemon's reported state
/// against the preset list it advertised. Ranges are encoded so two different
/// Preserve ranges never collide.
pub fn intent_key(intent: &ChargeIntent) -> String {
    match intent {
        ChargeIntent::Full => "full".into(),
        ChargeIntent::Freeze => "freeze".into(),
        ChargeIntent::Preserve(None) => "preserve".into(),
        ChargeIntent::Preserve(Some(r)) => format!("preserve:{}-{}", r.min, r.max),
    }
}

/// Inverse of [`intent_key`]. Returns None for keys this build doesn't know,
/// so an unexpected string is rejected rather than silently mapped to Full.
pub fn intent_from_key(key: &str) -> Option<ChargeIntent> {
    match key {
        "full" => Some(ChargeIntent::Full),
        "freeze" => Some(ChargeIntent::Freeze),
        "preserve" => Some(ChargeIntent::Preserve(None)),
        other => {
            let range = other.strip_prefix("preserve:")?;
            let (min, max) = range.split_once('-')?;
            Some(ChargeIntent::Preserve(Some(ChargeRange {
                min: min.parse().ok()?,
                max: max.parse().ok()?,
            })))
        }
    }
}

/// The daemon leaves `message` empty for the codes that explain themselves.
pub fn describe_error(e: &IpcError) -> String {
    if !e.message.is_empty() {
        return e.message.clone();
    }
    match e.code {
        ErrorCode::UnsupportedHardware => match &e.unsupported {
            Some(info) => match &info.chip {
                Some(chip) => format!("unsupported board {} (chip {chip})", info.board),
                None => format!("unsupported board {}", info.board),
            },
            None => "not supported on this board".into(),
        },
        ErrorCode::UnsupportedRequest => {
            "the daemon does not know this request, update it to match the GUI".into()
        }
        ErrorCode::Precondition => "a precondition is not met".into(),
        ErrorCode::Internal => "internal daemon error".into(),
    }
}

/// Why capability discovery failed. An unsupported board is a final answer,
/// not a connection problem, so the poller must not treat it like one.
pub enum DiscoveryError {
    Unsupported { board: String, chip: Option<String> },
    Other(anyhow::Error),
}

pub struct IpcClient {
    inner: ipc::IpcClient,
    battery: Option<(Instant, BatteryInfo)>,
}

impl IpcClient {
    pub fn connect() -> Result<Self> {
        // `{:#}` at the call sites keeps the cause: the overlay looks for
        // "mismatch" in it to tell an outdated daemon from a stopped one.
        let inner = ipc::IpcClient::connect().context("daemon not reachable")?;
        Ok(Self { inner, battery: None })
    }

    pub fn request(&mut self, req: &IpcRequest) -> Result<IpcResponse> {
        self.inner.request(req).context("ipc request failed")
    }

    /// Like [`Self::request`], but an error reply becomes an `Err`.
    fn query(&mut self, req: &IpcRequest) -> Result<IpcResponse> {
        match self.request(req)? {
            IpcResponse::Error(e) => Err(anyhow!("{}", describe_error(&e))),
            other => Ok(other),
        }
    }

    /// Tells the daemon somebody is watching, which wakes its metrics thread.
    /// It only samples once a minute otherwise, so without this the first
    /// numbers on screen could be that old.
    pub fn wake_metrics(&mut self, interval: Duration) -> Result<()> {
        self.query(&metrics_request(interval)).map(|_| ())
    }

    /// Pull a single telemetry sample. `interval` is how often the caller
    /// polls: the daemon matches its own sampling pace to it.
    pub fn fetch_telemetry(&mut self, interval: Duration, has_gauge: bool) -> Result<Telemetry> {
        let (sample, fan_boost_left_s) = match self.query(&metrics_request(interval))? {
            IpcResponse::Metrics(m) => (m.last, m.fan_boost_left_s),
            other => return Err(anyhow!("unexpected response to GetMetrics: {other:?}")),
        };
        let (cpu_temp, sys_temp, cpu_fan, gpu_fan) = match sample {
            Some(s) => (s.cpu_c, s.sys_c, s.cpu_fan_rpm, s.gpu_fan_rpm),
            // The daemon has just started and hasn't ticked yet
            None => self.read_sensors()?,
        };

        // `pending` is the daemon's own explanation for why an intent isn't in
        // force yet (e.g. "needs AC"), so the UI can show it verbatim.
        let (charge, battery_percent) = match self.query(&IpcRequest::GetChargeStatus) {
            Ok(IpcResponse::ChargeStatus(st)) => {
                let (min, max) = st.thresholds.unwrap_or((0, 0));
                (
                    ChargeState {
                        desired: intent_key(&st.desired),
                        effective: intent_key(&st.effective),
                        limit_min: min,
                        limit_max: max,
                        pending: st.pending,
                    },
                    st.soc,
                )
            }
            Ok(other) => return Err(anyhow!("unexpected response to GetChargeStatus: {other:?}")),
            Err(e) => {
                tracing::warn!("charge status unavailable: {e:#}");
                (ChargeState::default(), 0)
            }
        };

        let battery = if has_gauge { self.battery_info() } else { None };

        Ok(Telemetry {
            cpu_temp_c: cpu_temp as f32,
            sys_temp_c: sys_temp as f32,
            cpu_fan_rpm: cpu_fan as u32,
            gpu_fan_rpm: gpu_fan as u32,
            battery_percent,
            battery: battery.map(|b| BatteryView::new(&b, charge.limit_max)),
            charge,
            ac_connected: power_status::ac_connected(),
            fan_boost_left_s,
            timestamp_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        })
    }

    /// The daemon's own background sample, at most a minute old. Asks for no
    /// particular pace, so it costs the EC nothing.
    pub fn fetch_background_sample(&mut self) -> Result<Option<Sample>> {
        match self.query(&IpcRequest::GetMetrics { live: None, since: None })? {
            IpcResponse::Metrics(m) => Ok(m.last),
            other => Err(anyhow!("unexpected response to GetMetrics: {other:?}")),
        }
    }

    /// What the daemon has stored. Answered from its memory, the EC isn't involved.
    pub fn fetch_settings(&mut self) -> Result<SettingsView> {
        match self.query(&IpcRequest::DaemonCommand(ipc::DaemonCommand::GetSettings))? {
            IpcResponse::Settings(s) => Ok(SettingsView::from(s.as_ref())),
            other => Err(anyhow!("unexpected response to GetSettings: {other:?}")),
        }
    }

    fn read_sensors(&mut self) -> Result<(u8, u8, u16, u16)> {
        let (cpu_c, sys_c) = match self.query(&IpcRequest::GetTemperatures)? {
            IpcResponse::Temps { cpu_c, sys_c } => (cpu_c, sys_c),
            other => return Err(anyhow!("unexpected response to GetTemperatures: {other:?}")),
        };
        match self.query(&IpcRequest::GetFansRPM)? {
            IpcResponse::FanRpm { cpu, gpu } => Ok((cpu_c, sys_c, cpu, gpu)),
            other => Err(anyhow!("unexpected response to GetFansRPM: {other:?}")),
        }
    }

    /// Never fails the whole tick: the gauge is a nice-to-have next to the
    /// temperatures.
    fn battery_info(&mut self) -> Option<BatteryInfo> {
        if let Some((at, info)) = &self.battery
            && at.elapsed() < BATTERY_REFRESH
        {
            return Some(*info);
        }
        match self.query(&IpcRequest::GetBatteryInfo) {
            Ok(IpcResponse::BatteryInfo(info)) => {
                self.battery = Some((Instant::now(), info));
                Some(info)
            }
            Ok(other) => {
                tracing::warn!("unexpected response to GetBatteryInfo: {other:?}");
                None
            }
            Err(e) => {
                tracing::warn!("battery info unavailable: {e:#}");
                None
            }
        }
    }

    /// Ask the daemon what this board can actually do. Queried once per
    /// connection — the answer is static for a given board and daemon build.
    pub fn fetch_capabilities(&mut self) -> Result<CapabilitiesView, DiscoveryError> {
        let req = IpcRequest::DaemonCommand(ipc::DaemonCommand::GetCapabilities);
        match self.request(&req).map_err(DiscoveryError::Other)? {
            IpcResponse::Capabilities(caps) => Ok(CapabilitiesView::from(caps.as_ref())),
            IpcResponse::Error(IpcError { unsupported: Some(info), .. }) => {
                Err(DiscoveryError::Unsupported { board: info.board, chip: info.chip })
            }
            IpcResponse::Error(e) => Err(DiscoveryError::Other(anyhow!("{}", describe_error(&e)))),
            other => Err(DiscoveryError::Other(anyhow!(
                "unexpected response to GetCapabilities: {other:?}"
            ))),
        }
    }
}

fn metrics_request(interval: Duration) -> IpcRequest {
    IpcRequest::GetMetrics {
        live: Some(interval.as_millis().min(u16::MAX as u128) as u16),
        since: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lecoo_types::caps::UnsupportedInfo;

    #[test]
    fn intent_keys_round_trip() {
        for intent in [
            ChargeIntent::Full,
            ChargeIntent::Freeze,
            ChargeIntent::Preserve(None),
            ChargeIntent::Preserve(Some(ChargeRange { min: 40, max: 85 })),
        ] {
            assert_eq!(intent_from_key(&intent_key(&intent)), Some(intent));
        }
        assert_eq!(intent_from_key("preserve:40"), None);
        assert_eq!(intent_from_key("whatever"), None);
    }

    /// `do_work` answers every request on an unknown board with an empty
    /// message, which would otherwise reach the user as a blank error line.
    #[test]
    fn errors_without_a_message_still_say_something() {
        let unsupported = IpcError::new(
            ErrorCode::UnsupportedHardware,
            "",
            Some(UnsupportedInfo { board: "X1".into(), chip: Some("IT5571-07".into()) }),
        );
        assert_eq!(describe_error(&unsupported), "unsupported board X1 (chip IT5571-07)");

        for code in [ErrorCode::Internal, ErrorCode::UnsupportedRequest, ErrorCode::Precondition] {
            assert!(!describe_error(&IpcError::new(code, "", None)).is_empty());
        }
        assert_eq!(describe_error(&IpcError::new(ErrorCode::Internal, "boom", None)), "boom");
    }

    #[test]
    fn metrics_interval_saturates_instead_of_wrapping() {
        let IpcRequest::GetMetrics { live, .. } = metrics_request(Duration::from_secs(600)) else {
            unreachable!()
        };
        assert_eq!(live, Some(u16::MAX));
    }
}
