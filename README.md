<div align="center">
<img src="branding/logo-2.png" alt="Lecoo Control Center logo">

<h1>Lecoo Control Center</h1>

<p>
A desktop control center for Lecoo / Emdoor laptops — live telemetry, EC fan modes, power profiles, battery limits, keyboard backlight and rear LED ring control, all driven by a Windows service that talks to the laptop's Embedded Controller.
</p>

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D6.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app/)
[![Language](https://img.shields.io/badge/language-Rust%20%2B%20React-orange.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Status](https://img.shields.io/badge/status-beta-blue.svg)](https://github.com/A-mi13/Lecoo-Control-Center)

</div>

**Languages:** [English](README.md) · [中文](README_CN.md) · [Русский](README_RU.md)

## About this fork

This repository is a fork of [LaVashikk/Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center) — the original project that reverse-engineered the ITE IT5570 / IT8987 Embedded Controllers used in the Lecoo Pro 14 (N155) family of laptops and built a Rust daemon plus a `lecoo-ctrl` CLI on top of them. **All credit for the underlying EC research, the IPC protocol, the daemon, and the CLI belongs to LaVashikk.**

This fork adds and changes the following:

- **Tauri 2 + React desktop GUI** — a full control surface for monitoring and configuration: live temperature/RPM tiles, a uPlot temperature chart with selectable time ranges, EC fan-mode switching (Auto / Full), power-profile and FlexiCharger limits, keyboard backlight with a live key preview, an LED-ring animation builder, Windows-style titlebar with live connection status, system tray with quick profile/fan submenus, autostart, light/dark/auto themes, and English/Russian/Chinese localisation. *(this is the main reason this fork exists.)*
- **MSI installer that registers the daemon as a Windows Service** — one `LecooControlCenter_*.msi` installs the GUI, the daemon, and `inpoutx64.dll`, then registers `LecooControlDaemon` as a LocalSystem auto-start service. After install the GUI opens like any normal program — no UAC prompts, no manual `cargo run --release` from an Administrator shell.
- **In-app diagnostics for bug reports** — Settings → Diagnostics → Copy diagnostics packages the GUI version, OS info, last daemon error, and a tail of the rotating log into a markdown block that can be pasted straight into a GitHub issue. Verbose logging can be toggled from the same screen.
- **Daemon improvements (this fork)** — resume-from-sleep state restore, a Windows 11 25H2 service-start fix (the boot-time race between the daemon service and the `inpoutx64` kernel driver is now ridden out with a retry loop, and the MSI configures the service to auto-restart on failure), and an EC I/O lock-contention guard. Server-side fan curve evaluation is intentionally **not** part of this fork — it belongs in the upstream daemon (see *Known limitations*). All progress is tracked in [CHANGELOG.md](CHANGELOG.md).

Everything else — EC HRAM probing, PWM control, FlexiCharger thresholds, LED ring animations, board profiles and capability discovery, the IPC protocol on the wire — comes straight from upstream. This fork currently tracks upstream **0.6.0**.

### Linux support

The GUI is currently Windows-only: it is built, packaged (MSI) and tested on Windows. The upstream daemon has experimental Linux support (a `/dev/port` EC backend and a `systemd` service), and the GUI's own code is largely platform-agnostic — the IPC layer already abstracts Windows named pipes vs. Unix sockets, and the few Windows-only paths (AC-status, "open log folder") have Unix stubs. A GUI port to Linux is therefore feasible, but it has **not** been built or tested yet (tray, custom titlebar, autostart and packaging still need a real Linux pass). Contributions welcome.

## Status

The GUI is in **beta**. The full feature set (shell, telemetry, dashboard, EC fan modes, power/battery/keyboard, LED ring, settings + tray, diagnostics) is implemented and builds into a working MSI on Windows. The remaining work before a tagged v1.0 release is the daemon-side improvements listed above, a signed release pipeline, and waiting on a proper server-side fan-curve implementation in upstream.

## Screenshots

<table>
  <tr>
    <td align="center"><img src="branding/screenshots/overview.png" alt="Overview dashboard" width="420"><br><sub>Overview · live telemetry</sub></td>
    <td align="center"><img src="branding/screenshots/fans.png" alt="Fans page" width="420"><br><sub>Fans · Auto / Full mode</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/power.png" alt="Power profiles" width="420"><br><sub>Power · profile + diagnostics</sub></td>
    <td align="center"><img src="branding/screenshots/battery.png" alt="Battery limits" width="420"><br><sub>Battery · FlexiCharger</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/keyboard.png" alt="Keyboard backlight" width="420"><br><sub>Keyboard · backlight</sub></td>
    <td align="center"><img src="branding/screenshots/led-ring.png" alt="LED Ring" width="420"><br><sub>LED Ring · animation builder</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="branding/screenshots/settings.png" alt="Settings" width="640"><br><sub>Settings · themes, language, diagnostics</sub></td>
  </tr>
</table>

## Features

- ✨ **Live telemetry** — CPU and system temperatures, CPU and GPU fan RPM, refreshed every 3–10 s (your choice) over the daemon's IPC channel. Bounded history (up to 30 minutes) feeds a temperature chart with 30 s / 60 s / 5 m / 30 m range pills and four stat tiles with inline sparklines.
- 🌡️ **Fan modes** — Auto (the EC's built-in thermal table, respects the active power profile) and Full. **Boost** runs both fans flat out for 1 or 3 minutes and then returns to the selected mode; the timer lives in the daemon, so closing the app can't leave the fans running. Forced fans are handed back to the EC in standby, on shutdown and when the daemon stops. Manual speeds and curves are intentionally not exposed; see *Known limitations* below.
- ⚡ **Power profiles** — one-click Silent / Default / Performance switching from the dashboard, the Power page, and the system tray, plus an optional automatic switch when the charger is plugged in or pulled out.
- 🔋 **Battery limits (FlexiCharger)** — the charge presets the daemon reports for the detected board (on the N155A family: Full / High / Balanced / Maximum Lifespan / Desk Mode), each labelled by its real percentage range and a one-line rationale. Boards with a different charge backend get their own options instead of a hardcoded list.
- 🩺 **Battery condition** — what the battery is doing right now, a charge bar with the limit marked on it, cycles, voltage, power and time left. Health and capacity are shown only where the controller really measures them (an N155A doesn't). A custom charge range sits next to the presets on boards that allow it.
- 🧩 **Capability-aware controls** — the GUI asks the daemon what the board supports (`GetCapabilities`) and hides what it can't drive, so fan, power-profile, keyboard-backlight and LED-ring controls reflect the actual hardware rather than assuming a Lecoo Pro 14.
- ⌨️ **Keyboard backlight** — Off / Low / Medium / High presets and a 0–255 custom slider. A 3-row mini-keyboard preview lights up in real time so you can see the level before committing.
- 💡 **Rear LED ring** — Auto (let the EC drive it), Static (slider 0–255 with a glowing preview ring), or Animation: a full breathing-config builder with eleven named presets. The ring can also show its own effect while the laptop sleeps and flash when the CPU overheats.
- 🎨 **Themes** — light, dark, and auto (follows `prefers-color-scheme`). Theme tokens live in CSS variables so the chart, sparklines, and LED ring all stay theme-consistent.
- 🌍 **Internationalisation** — English, Русский, 中文 out of the box. Language and theme are picked from Settings and persisted.
- 📌 **System tray** — live temperatures in the tooltip, quick Power-profile and Fan submenus, close-to-tray and start-minimized options.
- 🔧 **In-app diagnostics** — log folder shortcut, one-button "Copy diagnostics" bundle, runtime verbose-logging toggle. See *Reporting bugs* below.

For the lower-level CLI (`lecoo-ctrl ...`) commands — temperature reads, manual PWM, telemetry opt-out — see the [upstream README](https://github.com/LaVashikk/Lecoo-Control-Center). The CLI is preserved unchanged in this fork.

## Supported Hardware

This software is primarily developed and tested on the Lecoo Pro 14 (Lecoo N155). Support for different revisions is tracked below:

| Model | Motherboard Revision | EC Chip | Status |
| :--- | :--- | :--- | :--- |
| Lecoo Pro 14 Amd (H255) | N155A | IT5571-07 | Confirmed Working |
| Lecoo Pro 14 Intel (Core Ultra 5) | N155D | IT5570-02 | Working |
| Lecoo Pro 14 Intel (i5-13420H) | N155C | IT5570? | Probably Working |
| Lecoo Air 16 | N161A | IT5570-02 | Partial: Charge Control, Battery Info, Keyboard Backlight |

**Note:** This software might theoretically work on other Emdoor-based laptops utilizing the ITE IT5570 or IT8987 Embedded Controllers, as the daemon includes basic HRAM offset auto-detection.

If you successfully run this on an unlisted hardware revision or a different Emdoor chassis, please open an issue or contact me to update the compatibility list!

## Installation

The recommended way to install is via the MSI:

1. Grab the latest `LecooControlCenter_*.msi` from the [Releases page](https://github.com/A-mi13/Lecoo-Control-Center/releases) once a tagged build is published, **or** build one yourself from source (see below).
2. Run it as Administrator. The installer copies the GUI and daemon into `C:\Program Files\LecooControlCenter\` and registers the daemon as a Windows service called `LecooControlDaemon` (LocalSystem, auto-start).
3. After install, open **Lecoo Control Center** from the Start menu. The GUI launches as a regular user — the service is already running in the background and handling EC access.

To verify the service after install:

```powershell
sc query LecooControlDaemon
# expect: STATE : 4 RUNNING
```

To remove cleanly: uninstall via Windows Settings → Apps. The installer stops and unregisters the service for you.

## Building from source

You will need:

- [rustup](https://rustup.rs/) — it picks up the pinned toolchain from `rust-toolchain.toml` by itself.
- Node.js 24+ and pnpm 10+ for the GUI front-end.
- Tauri 2 prerequisites for your platform — see the [Tauri prerequisites guide](https://v2.tauri.app/start/prerequisites/). On Windows that is the MSVC build tools and WebView2 (already bundled with Windows 11).

Clone the repo and build:

```bash
git clone https://github.com/A-mi13/Lecoo-Control-Center.git
cd Lecoo-Control-Center

# Daemon + CLI (release build)
cargo build --release -p lecoo-ec-daemon
cargo build --release -p lecoo-ctrl

# GUI installer (MSI)
cd gui
pnpm install
pnpm tauri build
```

`pnpm tauri build` produces a single MSI at:

```
target/release/bundle/msi/LecooControlCenter_<version>_x64_en-US.msi
```

That MSI bundles the daemon (it is rebuilt automatically as part of the bundle step), the `inpoutx64.dll` from `libs/`, and the GUI itself, and wires up the Windows service exactly as the published installer does.

For day-to-day GUI development, `pnpm tauri dev` opens the window against `vite` running on `localhost:5173`. The Rust back-end will poll for the daemon and surface "Daemon not reachable" in the connection pill if the service is not running.

## Anonymous statistics

The daemon comes from the original project and sends anonymous statistics to **its author**, not to this fork: board, vendor and product name, BIOS version, CPU, OS, supported features, applied settings, temperatures, fan speeds, battery level and daemon warnings or errors. It is on by default. Turn it off in **Settings → Daemon → Anonymous statistics**; the choice survives updates and a reset to defaults.

## Reporting bugs

If something misbehaves, the easiest way to file a useful issue is from inside the GUI:

1. Open **Settings → Diagnostics → Copy diagnostics**. This puts a markdown block on the clipboard with the GUI version, OS, last daemon error, and the tail of the current log.
2. Paste that into a new issue at <https://github.com/A-mi13/Lecoo-Control-Center/issues>.

If the bug is subtle ("works most of the time"), toggle **Verbose logging** on, reproduce the problem, then Copy diagnostics again — the bundle will include `debug`-level traces. The "Open log folder" button next to it opens `%LOCALAPPDATA%\Lecoo Control Center\logs\`, where daily-rotated log files live.

Bugs that clearly come from the daemon / CLI / EC layer are also welcome upstream at <https://github.com/LaVashikk/Lecoo-Control-Center/issues> — they get more eyes there, and improvements made here are sent back upstream when they apply.

## Known limitations

- **The MSI is not yet code-signed.** Windows SmartScreen will warn about an "unrecognized app" on first run — click *More info → Run anyway*. We'll sign once the GUI hits a tagged release.
- **No custom fan curves in this GUI.** A curve evaluated client-side (as in `0.1.0` / `0.1.1`) means polling and writing the EC several times per second. On these boards EC port-I/O frequently triggers System Management Interrupts, which briefly stall the whole CPU and surface as DPC latency, audio glitches and FPS drops. A correct implementation needs hysteresis, a failsafe path if the daemon crashes mid-curve, and per-board tuning — that's upstream's call to make, and we'll wire the GUI to it once it ships. Meanwhile the EC's built-in thermal table (Auto mode) is the right answer.
- **The in-app updater only points at the release page**, it doesn't download or install the new MSI for you. Tauri's full updater requires a signed build, so it stays unwired until signing happens.
- **Sensor polling is kept light.** One sample every 3 s by default while the window is open, once a minute while it is hidden, none at all in Modern Standby.
- **Sleep LED needs a real sleep.** Windows reports standby, hibernation and Fast Startup to services as the same event; the daemon tells them apart by the Kernel-Power log. The effect applies to Modern Standby only, the ring goes dark on shutdown and hibernation.

## Architecture

This is a Cargo workspace. The relevant members:

```
Lecoo-Control-Center/
├── ipc/        # Named-pipe IPC protocol (length-prefixed JSON frames)
├── types/      # Types shared by the daemon, CLI and GUI
├── daemon/     # Background service: EC driver, IPC server, service lifecycle
├── cli/        # `lecoo-ctrl` command-line client
├── gui/        # Tauri 2 desktop app (Rust back-end + React/TS front-end)
└── libs/       # Vendored native dependencies (inpoutx64.dll)
```

The GUI talks to the daemon over the same named pipe (`lecoo_ctl_daemon`) the CLI uses, so both clients can run side by side without conflict. The Rust side of the GUI owns a poller that emits `telemetry` and `connection-status` events into the webview; user actions (set fan mode, change profile, …) round-trip through Tauri commands back to the same IPC channel.

## License

Released under the [MIT License](LICENSE), matching the upstream project.

## Credits

- **LaVashikk** — original author of [Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center). Reverse-engineered the ITE IT5570 / IT8987 Embedded Controller HRAM layout, designed the IPC protocol, wrote the Rust daemon and the `lecoo-ctrl` CLI. This fork would not exist without that work, and any fix to the EC / daemon / CLI layers here is intended to flow back upstream.
- **[@A-mi13](https://github.com/A-mi13)** — maintainer of this fork; responsible for the Tauri 2 + React GUI, the MSI installer, and the daemon-side improvements listed in *About this fork*.
- The broader Lecoo / Emdoor laptop community that contributed motherboard revisions and EC offset reports to the upstream repository.

## Disclaimer

This software drives the laptop's Embedded Controller directly. Misconfiguration — for example, pinning a fan to 0 % duty cycle under sustained load — can cause overheating and permanent hardware damage. **By using this software you accept that risk.** The maintainer of this fork and the upstream author are not responsible for damage to your device.
