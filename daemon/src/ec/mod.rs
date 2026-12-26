use anyhow::{Result, bail};
use lecoo_types::caps::SensorRole;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

mod hram;
#[cfg(target_os = "linux")]
mod sys_linux;
#[cfg(target_os = "linux")]
pub use sys_linux::RawPortIo;

#[cfg(target_os = "windows")]
mod sys_windows;
#[cfg(target_os = "windows")]
pub use sys_windows::RawPortIo;

mod hw;
pub use hw::*;
mod profile;
pub use profile::*;

// DEFAULT REGS FOR ITE IT5570/IT8987 CHIPS
pub(crate) const REG_CHIP_ID1: u16 = 0x2000;
pub(crate) const REG_CHIP_ID2: u16 = 0x2001;
pub(crate) const REG_CHIP_VER: u16 = 0x2002;

pub struct EcDevice {
    /// Mutex wraps the low-level I/O backend.
    /// Locking it ensures atomic multi-step Super I/O transactions,
    /// preventing thread race conditions during Index/Data port writes.
    io:          Mutex<RawPortIo>,
    /// Selected profile for runtime
    pub profile: &'static BoardProfile,
    pub rt:      EcRuntime,
    /// Wall-clock time (millis since UNIX epoch) when the I/O lock was last
    /// taken, or 0 when it's free. The watchdog thread reads this to detect
    /// hangs where someone is sitting on the lock for far too long (EC port
    /// transactions usually finish in micros, anything past a second means
    /// either a stuck SMI or a wedged batch).
    lock_held_since_ms: AtomicU64,
}

impl EcDevice {
    /// Detects the board from DMI. Fails on unknown boards; the caller decides
    /// whether to serve Unsupported over IPC.
    pub fn new(insecure_mode: bool) -> Result<Self> {
        let board = crate::services::get_board_name();
        let profile = detect(&board).ok_or_else(|| anyhow::anyhow!("Unsupported motherboard: {board}"))?;
        log::info!("Detected motherboard {}.", profile.id);
        Self::new_with_profile(profile, insecure_mode)
    }

    pub fn new_with_profile(profile: &'static BoardProfile, insecure_mode: bool) -> Result<Self> {
        let io = RawPortIo::new()?;
        let (port, chip) = probe_chip_with_retry(&io, insecure_mode)?;

        let mut device = Self {
            io: Mutex::new(io),
            profile,
            rt: EcRuntime {
                port,
                hram_offset: 0,
                chip_id1: chip.0,
                chip_id2: chip.1,
                chip_ver: chip.2,
            },
            lock_held_since_ms: AtomicU64::new(0),
        };

        device.rt.hram_offset = device.detect_hram()?;
        log::info!(
            "Board {}, chip IT{:02X}{:02X}-{:02X}, HRAM window {:#06X}",
            profile.id,
            chip.0,
            chip.1,
            chip.2,
            device.rt.hram_offset
        );
        Ok(device)
    }

    #[inline]
    pub fn hram_offset(&self) -> u16 {
        self.rt.hram_offset
    }

    /// Retried because another process may be on the same Super I/O port pair for
    /// a moment, an old daemon still shutting down during an update for one
    fn detect_hram(&self) -> Result<u16> {
        const ATTEMPTS: u32 = 10;
        const BACKOFF: std::time::Duration = std::time::Duration::from_secs(1);

        let temp = match self.profile.sensor(SensorRole::Cpu).map(|s| s.addr) {
            Some(Addr::Ram(off)) => off,
            _ => bail!("Profile {} has no RAM-based CPU sensor", self.profile.id),
        };
        let rsoc = self.profile.battery.and_then(|b| match b.rsoc {
            Addr::Ram(off) => Some(off),
            _ => None,
        });

        for attempt in 1..=ATTEMPTS {
            let readings: Vec<hram::Reading> = self
                .profile
                .hram_candidates
                .iter()
                .filter_map(|&base| {
                    Some(hram::Reading {
                        base,
                        cpu_c: self.read_abs(base + temp).ok()?,
                        rsoc: rsoc.and_then(|off| self.read_abs(base + off).ok()),
                    })
                })
                .collect();

            let os_percent = crate::services::battery_percent();
            if let Some(base) = hram::pick(&readings, os_percent) {
                return Ok(base);
            }
            log::warn!(
                "HRAM window not found, attempt {attempt}/{ATTEMPTS}. Battery {os_percent:?}, read {readings:X?}"
            );
            if attempt < ATTEMPTS {
                std::thread::sleep(BACKOFF);
            }
        }
        bail!("Failed to detect HRAM window base address")
    }

    /// Executes a closure safely within a locked Mutex context.
    /// This ensures atomic multi-step Super I/O transactions (like reading MSB and LSB),
    /// preventing thread race conditions and data tearing.
    pub fn with_batch<F, R>(&self, f: F) -> Result<R>
    where
        F: FnOnce(&EcBatch) -> Result<R>,
    {
        // A panic in an earlier batch must not take the EC away for good: every
        // transaction sets up its own index, there is no half-done state to fear
        let guard = self.io.lock().unwrap_or_else(std::sync::PoisonError::into_inner);

        // Mark the lock as held so the watchdog can spot batches that
        // overstay their welcome (e.g. EC stuck in an SMI).
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.lock_held_since_ms.store(now_ms, Ordering::Relaxed);
        let _release_guard = LockTimer {
            held: &self.lock_held_since_ms,
            taken_at: Instant::now(),
        };

        let batch = EcBatch { io: guard, rt: self.rt, profile: self.profile };
        f(&batch)
    }

    /// Returns how long the I/O lock has been held, in milliseconds, or 0 when
    /// it's currently free. Used by the watchdog thread to flag abnormally long
    /// EC transactions while they are still in flight.
    pub fn lock_age_ms(&self) -> u64 {
        let since = self.lock_held_since_ms.load(Ordering::Relaxed);
        if since == 0 {
            return 0;
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(since);
        now_ms.saturating_sub(since)
    }

    // --- High-Level Facades ---
    pub fn read(&self, addr: Addr) -> Result<u8> {
        self.with_batch(|b| b.read(addr))
    }

    pub fn read_u16_le(&self, addr: Addr) -> Result<u16> {
        self.with_batch(|b| b.read_u16_le(addr))
    }

    pub fn read_u16_be(&self, addr: Addr) -> Result<u16> {
        self.with_batch(|b| b.read_u16_be(addr))
    }

    pub fn write(&self, addr: Addr, val: u8) -> Result<()> {
        self.with_batch(|b| b.write(addr, val))
    }

    /// Read-modify-write for bytes shared with firmware. Returns the value read back.
    pub fn update_bits(&self, addr: Addr, mask: u8, val: u8) -> Result<u8> {
        self.with_batch(|b| {
            let cur = b.read(addr)?;
            b.write(addr, (cur & !mask) | (val & mask))?;
            b.read(addr)
        })
    }

    pub(crate) fn read_abs(&self, addr: u16) -> Result<u8> {
        self.with_batch(|b| b.read_abs(addr))
    }
}

fn probe_chip(io: &RawPortIo, insecure_mode: bool) -> Result<(u16, (u8, u8, u8))> {
    let probe_ports = [0x2E, 0x4E, 0x6E];
    let mut last = probe_ports[0];

    for &p in &probe_ports {
        last = p;
        let Ok(id1) = raw_read(io, p, REG_CHIP_ID1) else {
            continue;
        };
        if matches!(id1, 0x55 | 0x81 | 0x85 | 0x89 | 0x90) {
            if id1 != 0x55 {
                log::warn!("Found chip ID {:#X} at port {:#X}", id1, p);
                log::warn!("Note: This chip may not be fully supported");
            }
            let id2 = raw_read(io, p, REG_CHIP_ID2).unwrap_or(0);
            let ver = raw_read(io, p, REG_CHIP_VER).unwrap_or(0);
            return Ok((p, (id1, id2, ver)));
        }
    }

    if insecure_mode {
        log::warn!("ITE chip not detected on any known port.");
        log::warn!(
            "INSECURE MODE: Proceeding blindly. Interacting with unknown hardware may cause system instability or damage!"
        );
        Ok((last, (0, 0, 0)))
    } else {
        bail!("ITE IT5570/IT8987 chip not found on any known port")
    }
}

/// On Windows 11 25H2 the SCM started releasing services slightly before the EC
/// finishes its own power-on init, so the very first probe can fail to find the
/// chip on any port. A short retry loop turns that race into a non-issue without
/// changing the happy-path latency (the first attempt almost always succeeds).
fn probe_chip_with_retry(io: &RawPortIo, insecure_mode: bool) -> Result<(u16, (u8, u8, u8))> {
    const PROBE_ATTEMPTS: usize = 5;
    const PROBE_BACKOFF_MS: u64 = 400;

    for attempt in 0..PROBE_ATTEMPTS {
        match probe_chip(io, insecure_mode) {
            Ok(found) => return Ok(found),
            Err(e) if attempt + 1 == PROBE_ATTEMPTS => return Err(e),
            Err(e) => {
                log::warn!(
                    "EC probe attempt {}/{} failed ({e}); retrying in {} ms",
                    attempt + 1,
                    PROBE_ATTEMPTS,
                    PROBE_BACKOFF_MS
                );
                std::thread::sleep(std::time::Duration::from_millis(PROBE_BACKOFF_MS));
            }
        }
    }

    unreachable!("loop either returns a probe result or the final error")
}

/// Diagnostic probe that never initializes the EC. Used for the Unsupported hint.
pub fn probe_chip_only() -> Option<(u8, u8, u8)> {
    let io = RawPortIo::new().ok()?;
    probe_chip(&io, false).ok().map(|(_, chip)| chip)
}

/// Small helper for this module
fn raw_read(io: &RawPortIo, port: u16, addr: u16) -> Result<u8> {
    io.outb(port, 0x2E)?;
    io.outb(port + 1, 0x11)?;
    io.outb(port, 0x2F)?;
    io.outb(port + 1, (addr >> 8) as u8)?;
    io.outb(port, 0x2E)?;
    io.outb(port + 1, 0x10)?;
    io.outb(port, 0x2F)?;
    io.outb(port + 1, (addr & 0xFF) as u8)?;
    io.outb(port, 0x2E)?;
    io.outb(port + 1, 0x12)?;
    io.outb(port, 0x2F)?;
    io.inb(port + 1)
}

/// A short-lived transaction guard holding the hardware mutex.
/// Contains the actual low-level port read/write implementations.
pub struct EcBatch<'a> {
    io:          std::sync::MutexGuard<'a, RawPortIo>,
    pub rt:      EcRuntime,
    pub profile: &'static BoardProfile,
}

impl<'a> EcBatch<'a> {
    #[inline(always)]
    fn resolve(&self, addr: Addr) -> u16 {
        match addr {
            Addr::Reg(x) => x,
            Addr::Ram(x) => self.rt.hram_offset + x,
            Addr::Banked(x) => x + (self.rt.hram_offset & 0xF000),
        }
    }

    pub fn read(&self, addr: Addr) -> Result<u8> {
        self.read_abs(self.resolve(addr))
    }

    pub fn write(&self, addr: Addr, val: u8) -> Result<()> {
        self.write_abs(self.resolve(addr), val)
    }

    pub fn read_abs(&self, addr: u16) -> Result<u8> {
        raw_read(&self.io, self.rt.port, addr)
    }

    pub fn read_u16_le(&self, addr: Addr) -> Result<u16> {
        let base = self.resolve(addr);
        let b0 = self.read_abs(base)?;
        let b1 = self.read_abs(base + 1)?;
        Ok(u16::from_le_bytes([b0, b1]))
    }

    pub fn read_u16_be(&self, addr: Addr) -> Result<u16> {
        let base = self.resolve(addr);
        let b0 = self.read_abs(base)?;
        let b1 = self.read_abs(base + 1)?;
        Ok(u16::from_be_bytes([b0, b1]))
    }

    /// Writes a single byte to the specified EC absolute register address.
    pub fn write_abs(&self, addr: u16, val: u8) -> Result<()> {
        let p = self.rt.port;
        self.io.outb(p, 0x2E)?;
        self.io.outb(p + 1, 0x11)?;
        self.io.outb(p, 0x2F)?;
        self.io.outb(p + 1, (addr >> 8) as u8)?;
        self.io.outb(p, 0x2E)?;
        self.io.outb(p + 1, 0x10)?;
        self.io.outb(p, 0x2F)?;
        self.io.outb(p + 1, (addr & 0xFF) as u8)?;
        self.io.outb(p, 0x2E)?;
        self.io.outb(p + 1, 0x12)?;
        self.io.outb(p, 0x2F)?;
        self.io.outb(p + 1, val)?;
        Ok(())
    }
}

/// RAII helper: clears the held-since marker and logs slow batches when the
/// `with_batch` closure returns (whether it succeeded or panicked).
struct LockTimer<'a> {
    held: &'a AtomicU64,
    taken_at: Instant,
}

impl Drop for LockTimer<'_> {
    fn drop(&mut self) {
        let elapsed = self.taken_at.elapsed();
        if elapsed.as_millis() > 500 {
            log::warn!(
                "EC batch held the I/O lock for {} ms — slow EC transaction",
                elapsed.as_millis()
            );
        }
        self.held.store(0, Ordering::Relaxed);
    }
}
