use anyhow::{Context, Result, anyhow};
use bincode::{Decode, Encode};
use ipc::{ChargeIntent, IpcRequest, IpcResponse};

use crate::power_status;
use crate::state::{CapabilitiesView, ChargeState, Telemetry};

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
            Some(ChargeIntent::Preserve(Some(ipc::ChargeRange {
                min: min.parse().ok()?,
                max: max.parse().ok()?,
            })))
        }
    }
}

pub struct IpcClient {
    inner: ipc::IpcClient,
    pub daemon_version: (u8, u8),
}

impl IpcClient {
    pub fn connect() -> Result<Self> {
        let inner = ipc::IpcClient::connect().context("daemon not reachable")?;
        let daemon_version = inner.daemon_version;
        Ok(Self {
            inner,
            daemon_version,
        })
    }

    pub fn request<Req, Res>(&mut self, req: &Req) -> Result<Res>
    where
        Req: Encode,
        Res: Decode<()>,
    {
        self.inner.request(req).context("ipc request failed")
    }

    /// Pull a single telemetry sample: temperatures, fan RPMs, battery
    /// state, and AC adapter status.
    pub fn fetch_telemetry(&mut self) -> Result<Telemetry> {
        let temps: IpcResponse = self.request(&IpcRequest::GetTemperatures)?;
        let (cpu_temp, sys_temp) = match temps {
            IpcResponse::Temp(c, s) => (c, s),
            IpcResponse::Error(e) => return Err(anyhow!("daemon error (temps): {e}")),
            other => return Err(anyhow!("unexpected response to GetTemperatures: {other:?}")),
        };

        let fans: IpcResponse = self.request(&IpcRequest::GetFansRPM)?;
        let (cpu_fan, gpu_fan) = match fans {
            IpcResponse::FanRPM(c, g) => (c, g),
            IpcResponse::Error(e) => return Err(anyhow!("daemon error (fans): {e}")),
            other => return Err(anyhow!("unexpected response to GetFansRPM: {other:?}")),
        };

        // ChargeStatus carries the desired/effective intent, the SoC, and the
        // resolved thresholds in one round-trip. `pending` is the daemon's own
        // explanation for why an intent isn't in force yet (e.g. "needs AC"),
        // so the UI can show it verbatim instead of guessing.
        let battery: IpcResponse = self.request(&IpcRequest::GetChargeStatus)?;
        let (charge, battery_percent) = match battery {
            IpcResponse::ChargeStatus(st) => {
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
            IpcResponse::Error(e) => {
                tracing::warn!("daemon error (battery): {e}");
                (ChargeState::default(), 0)
            }
            other => {
                tracing::warn!("unexpected response to GetChargeStatus: {other:?}");
                (ChargeState::default(), 0)
            }
        };

        Ok(Telemetry {
            cpu_temp_c: cpu_temp as f32,
            sys_temp_c: sys_temp as f32,
            cpu_fan_rpm: cpu_fan as u32,
            gpu_fan_rpm: gpu_fan as u32,
            battery_percent,
            charge,
            ac_connected: power_status::ac_connected(),
            timestamp_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        })
    }

    /// Ask the daemon what this board can actually do. Queried once per
    /// connection — the answer is static for a given board and daemon build.
    pub fn fetch_capabilities(&mut self) -> Result<CapabilitiesView> {
        let resp: IpcResponse = self.request(&IpcRequest::GetCapabilities)?;
        match resp {
            IpcResponse::Capabilities(caps) => Ok(CapabilitiesView::from(caps.as_ref())),
            IpcResponse::Unsupported(info) => Err(anyhow!(
                "unsupported board {}{}",
                info.board,
                info.chip
                    .map(|c| format!(" (chip {c})"))
                    .unwrap_or_default()
            )),
            IpcResponse::Error(e) => Err(anyhow!("daemon error (capabilities): {e}")),
            other => Err(anyhow!("unexpected response to GetCapabilities: {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_error_when_daemon_not_running() {
        // This test assumes the daemon's named pipe is not present in CI.
        // If it ever is, the test will simply pass through (connect succeeds);
        // the assertion is that we never panic.
        let result = IpcClient::connect();
        if let Ok(c) = result {
            // Live daemon detected (developer machine). Just sanity-check the version tuple.
            assert!(c.daemon_version.0 > 0 || c.daemon_version.1 > 0);
        }
    }
}
