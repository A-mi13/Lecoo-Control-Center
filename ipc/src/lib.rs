use interprocess::local_socket::{GenericNamespaced, Stream, ToNsName};
use lecoo_types::{caps::*, ec_types::*, metrics::Metrics, settings::CurrentSettings};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{self, Read, Write},
    marker::PhantomData,
};

mod client;
mod frame;
mod server;
pub use client::IpcClient;
pub use server::IpcServer;

pub const IPC_PROTOCOL_MAJOR: u8 = 1;
pub const HANDSHAKE_LEN: usize = 5;
pub const MAGIC_REQ: &[u8; 3] = b"LCC";
// pub const MAGIC_OK: &[u8; 3] = b"OKK";  // todo: unused
// pub const MAGIC_ERR: &[u8; 3] = b"ERR"; // todo: unused

// TODO: TOO BIG FILE! Maybe refactor it

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DaemonCommand {
    GetCapabilities,
    RestoreDefaults,
    GetSettings,
    ApplySettings,
    GetTelemetryId,
    ActivateTelemetry(bool),
    /// What the LED Ring shows while the system sleeps. Only stored, the sleep handler applies it
    SetLedOnSleep(PowerLedMode),
    /// CPU °C that turns on the LED alarm, None turns the feature off
    SetOverheatAlert(Option<u8>),
    /// Profiles to switch to with the power source, None leaves the current one
    SetSourceProfiles {
        ac:      Option<PowerProfile>,
        battery: Option<PowerProfile>,
    },

    /// Raw byte at an absolute EC address
    Read(u16),
    /// Raw write to an absolute EC address.
    /// Only daemons built with `unsafe_write_using_ipc` actually execute it
    Write(u16, u8),

    ActivateProcessSuspend(bool),

    RunPrepareShutdown, // todo: is this actually used?
    RunPrepareSuspend,
    RunPrepareResume,

    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", content = "c")]
pub enum IpcRequest {
    /// Request the current telemetry and configuration state
    GetSystemState,
    GetFansRPM,
    GetTemperatures,
    GetChargeStatus,
    GetBatteryInfo,
    /// Latest snapshot from the daemon's metrics tick
    GetMetrics {
        /// Sample interval in ms the client wants while it's watching
        live:  Option<u16>,
        /// todo: cursor for history, ignored until history exists
        since: Option<u64>,
    },
    /// TODO: LEGACY api for reading charge limit
    GetChargeLimit,
    GetPowerProfile,
    GetKeyboardBacklight,

    /// Apply a new power profile (Silent/Default/Performance)
    SetPowerProfile(PowerProfile),

    /// Set a specific fan's mode (Auto/Full/Custom)
    SetFanMode {
        fan:  FanIndex,
        mode: FanMode,
    },

    /// All fans at maximum duty for a while, then back to the saved mode.
    /// The daemon caps the duration, 0 ends a running boost early
    BoostFans {
        seconds: u16,
    },

    /// Set keyboard backlight brightness
    SetKeyboardBacklight(KeyboardBacklightLevel),

    /// Set battery charge threshold
    SetChargeIntent(ChargeIntent),
    /// TODO: LEGACY api for changing charge
    SetChargeLimit(ChargeLimit),

    /// Control the LED Ring
    SetLedMode(PowerLedMode),
    /// Plays a LED effect once, the daemon restores the saved mode by itself
    FlashLed {
        effect:      BreathConfig,
        duration_ms: u16,
    },
    /// Send a command to the daemon
    DaemonCommand(DaemonCommand),

    #[serde(other)]
    Unknown,
}

/// Responses sent FROM the Daemon TO the Client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", content = "c")]
pub enum IpcResponse {
    Success,
    Error(IpcError),

    /// Information about the embedded controller
    SystemInfo(SystemInfo),

    /// RPM readings for both fans
    FanRpm {
        cpu: u16,
        gpu: u16,
    },

    /// Temperature readings for CPU and System
    Temps {
        cpu_c: u8,
        sys_c: u8,
    },

    /// Current battery charge limit (TODO: LEGACY)
    ChargeLimit {
        min:     u8,
        max:     u8,
        current: u8,
    },

    BatteryInfo(BatteryInfo),
    Metrics(Metrics),

    /// Current battery charge status
    ChargeStatus(ChargeStatus),

    /// Current keyboard backlight brightness
    KeyboardBacklight(KeyboardBacklightLevel),

    /// Current power profile
    PowerLimit(PowerProfile),

    Settings(Box<CurrentSettings>),
    TelemetryId(u64),
    Capabilities(Box<Capabilities>),
    Byte(u8),

    /// Information about telemetry being disabled
    TelemetryDisabledInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    Internal,
    /// Daemon does not support this request or the client is too new.
    UnsupportedRequest,
    /// Daemon does not support the hardware the client is using.
    UnsupportedHardware,
    /// Feature exists but preconditions are unmet. Text goes into a GUI tooltip.
    Precondition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfo {
    pub chip:           String,
    pub revision:       String,
    pub hram_offset:    u16,
    pub daemon_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcError {
    pub code:        ErrorCode,
    pub message:     String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsupported: Option<UnsupportedInfo>,
}

impl IpcError {
    pub fn new(code: ErrorCode, message: impl Into<String>, unsupported: Option<UnsupportedInfo>) -> Self {
        Self { code, message: message.into(), unsupported }
    }
}

// ---------

pub struct IpcConnection<Tx, Rx> {
    stream:  Stream,
    _marker: PhantomData<(Tx, Rx)>,
}

pub type DaemonClient = IpcConnection<IpcRequest, IpcResponse>;
pub type DaemonWorker = IpcConnection<IpcResponse, IpcRequest>;

impl<Tx, Rx> IpcConnection<Tx, Rx>
where
    Tx: Serialize,
    Rx: DeserializeOwned,
{
    pub fn new(stream: Stream) -> Self {
        Self { stream, _marker: PhantomData }
    }

    pub fn send(&mut self, msg: &Tx) -> io::Result<()> {
        frame::write_frame(&mut self.stream, msg)
    }

    pub fn recv(&mut self) -> io::Result<Rx> {
        frame::read_frame(&mut self.stream)
    }

    pub fn connect_client_handshake(stream: Stream) -> io::Result<Self> {
        let mut conn = Self::new(stream);

        // Handshake
        let handshake = [b'L', b'C', b'C', crate::IPC_PROTOCOL_MAJOR, 0];
        conn.stream.write_all(&handshake)?;

        // The status is read on its own: daemons up to 0.6.0 hang up right after
        // a bare "ERR", so waiting for all 5 bytes turned a protocol mismatch
        // into "failed to fill whole buffer"
        let mut status = [0u8; 3];
        conn.stream.read_exact(&mut status)?;

        if &status == b"ERR" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionRefused,
                "Daemon rejected connection: IPC Protocol mismatch! Please update",
            ));
        } else if &status != b"OKK" {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid IPC handshake"));
        }

        let mut rest = [0u8; HANDSHAKE_LEN - 3];
        conn.stream.read_exact(&mut rest)?;

        Ok(conn)
    }

    pub fn accept_handshake(&mut self) -> io::Result<()> {
        let mut req = [0u8; HANDSHAKE_LEN];
        self.stream.read_exact(&mut req)?;

        if &req[0..3] != MAGIC_REQ {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid magic bytes"));
        }

        if req[3] != IPC_PROTOCOL_MAJOR {
            // Full length, pre-0.6 clients read all 5 bytes before looking at them
            let _ = self.stream.write_all(&[b'E', b'R', b'R', IPC_PROTOCOL_MAJOR, 0]);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("IPC protocol v{} != v{}", req[3], IPC_PROTOCOL_MAJOR),
            ));
        }

        let resp = [b'O', b'K', b'K', 67, 69];
        self.stream.write_all(&resp)?;

        Ok(())
    }
}

fn get_socket_name() -> io::Result<interprocess::local_socket::Name<'static>> {
    "lecoo_ctl_daemon".to_ns_name::<GenericNamespaced>().map(|n| n.into_owned())
}

#[cfg(test)]
mod handshake_tests {
    use super::*;
    use interprocess::local_socket::{ConnectOptions, ListenerOptions, prelude::*};

    /// Runs `serve` against one incoming connection and returns what the client made of it
    fn client_against(name: &str, serve: impl FnOnce(Stream) + Send + 'static) -> io::Result<DaemonClient> {
        let unique = format!("lecoo_test_{name}_{}", std::process::id());
        let name = unique.to_ns_name::<GenericNamespaced>().unwrap();
        let listener = ListenerOptions::new().name(name.borrow()).create_sync().unwrap();
        let server = std::thread::spawn(move || serve(listener.accept().unwrap()));

        let stream = ConnectOptions::new().name(name.borrow()).connect_sync().unwrap();
        let result = DaemonClient::connect_client_handshake(stream);
        server.join().unwrap();
        result
    }

    fn reply_with(bytes: &'static [u8]) -> impl FnOnce(Stream) {
        move |mut stream| {
            stream.read_exact(&mut [0u8; HANDSHAKE_LEN]).unwrap();
            stream.write_all(bytes).unwrap();
            stream.flush().unwrap();
        }
    }

    #[test]
    fn matching_protocol_connects() {
        client_against("ok", |stream| {
            DaemonWorker::new(stream).accept_handshake().unwrap();
        })
        .map(|_| ())
        .unwrap();
    }

    #[test]
    fn short_and_full_rejections_both_read_as_a_mismatch() {
        for (name, reply) in [("short", &b"ERR"[..]), ("full", &b"ERR\x00\x05"[..])] {
            let err = client_against(name, reply_with(reply)).map(|_| ()).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::ConnectionRefused, "{name}: {err}");
            assert!(err.to_string().contains("mismatch"), "{name}: {err}");
        }
    }

    #[test]
    fn worker_rejects_another_major_with_a_full_length_reply() {
        let unique = format!("lecoo_test_reject_{}", std::process::id());
        let name = unique.to_ns_name::<GenericNamespaced>().unwrap();
        let listener = ListenerOptions::new().name(name.borrow()).create_sync().unwrap();
        let server = std::thread::spawn(move || {
            DaemonWorker::new(listener.accept().unwrap()).accept_handshake().unwrap_err()
        });

        let mut stream = ConnectOptions::new().name(name.borrow()).connect_sync().unwrap();
        stream.write_all(&[b'L', b'C', b'C', IPC_PROTOCOL_MAJOR + 1, 0]).unwrap();
        let mut reply = [0u8; HANDSHAKE_LEN];
        stream.read_exact(&mut reply).unwrap();
        assert_eq!(&reply[..3], b"ERR");
        server.join().unwrap();
    }
}
