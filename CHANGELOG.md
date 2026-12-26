# Changelog

All notable changes to this fork will be documented here.
This project follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- If the LED ring can't be switched for standby or back, the daemon log says so.
  Until now such a failure left no trace.

## [0.5.0] - 2026-12-26

Synced with upstream `0.6.0`. Also the first release to carry everything listed
under `0.3.0-beta`: that tag was pushed, but its build failed and no installer
was ever published.

> **Upgrading:** run the MSI, it replaces the app and the service together. The
> IPC protocol changed, so an old daemon and a new GUI (or the other way round)
> won't talk to each other. Your settings carry over, including the charge limit.

### Redesigned
- **A new look, built for people rather than developers.** Plain wording instead
  of "daemon" and "IPC", normal sentences instead of tiny capitals, a type size
  that can be read, and colours that keep their contrast in both themes.
- **Overview** fits on one screen: temperature or fan speed on one labelled
  chart, and the battery with its limit.
- **Battery**: presets in one row, a custom range set right on the battery bar or
  typed in as numbers. Nothing is applied before you press Apply.
- **Power**: three large profile cards.
- **Keyboard**: a drawing of the actual keyboard that lights up with the slider.
- **LED ring**: a preview on the laptop's power button, the running effect is
  marked, everything is translated.
- **Fans**: a countdown ring for the boost.
- Works with the keyboard alone, with screen readers and in Windows contrast
  themes. The focus used to be invisible in the dark theme.

### Added
- **Battery condition**: what the battery is doing right now in plain words, a
  charge bar with the limit marked on it, cycles, voltage and power. Health and
  capacity appear only where the controller measures them: an N155A repeats the
  factory figure, so there they are left out.
- **Custom charge range** next to the presets, on boards that accept one.
- **Fan boost** for 1 or 3 minutes. Both fans go to their maximum and return to
  the selected mode on their own. The timer runs in the daemon and is capped
  there, so closing the app can't leave the fans at full speed.
- **Profile by power source**: optionally switch the power profile when the
  charger is plugged in or pulled out.
- **LED ring while asleep.** Windows reports standby, hibernation and Fast
  Startup to a service as the same event, so upstream treats every one of them
  as a shutdown. The daemon now tells them apart by the Kernel-Power log.
  Confirmed on an N155A.
- **Overheat alarm**: the ring flashes above a CPU temperature you choose.
- Minimum and maximum temperatures since the app was started.
- A switch for the daemon's anonymous statistics, with a description of what is
  sent. They go to the original project's author and are on by default.
- A clear message on boards the daemon doesn't support, instead of an endless
  reconnect.
- The tray menu follows the app's language and applies to both fans. Its tooltip
  stays current while the window is hidden, without extra reads from the EC.

### Changed
- **The app follows the hardware live.** Changes made past it (backlight and
  profile hotkeys, the CLI, the automatic profile) show up on the open page and
  are saved, so they survive a reboot too.
- Forced fans are handed back to the EC in standby, on shutdown and when the
  daemon stops. The selected mode returns on wake-up.
- The EC is not sampled in Modern Standby. The charge limit is re-checked once a
  minute; upstream does it on every sample, which is every few seconds while the
  window is open.
- A minimized window no longer polls the sensors, and the LED preview, which kept
  a fifth of a CPU core busy, now plays for a few seconds at a fraction of that.
- The "History window" setting is gone, the chart always covers 30 minutes.
- Launching the app a second time brings up the running window instead of
  starting another copy.
- All Rust crates and npm packages updated: React 19, Vite 8, Tailwind 4,
  TypeScript 7 and others. This closes 61 npm advisories (5 critical, nearly all
  in build tools) and every known vulnerability among the Rust crates, `rustls`
  and `serde_json` included.

### Fixed
- **The daemon could not start on a hot laptop.** It finds the EC's memory window
  by looking for a believable CPU temperature and only believed values below
  80 °C. The window is now confirmed by the battery level as well, which also
  makes picking a wrong one much less likely.
- **The old daemon kept running for up to half a minute after its service was
  stopped**, next to the new one during an update. It now exits at once, and a
  new daemon waits for the previous one before it touches the EC.
- A fixed fan speed below what the EC uses at idle, zero included, is refused,
  and one saved by an older version turns into Auto. With any fixed speed the EC
  takes over again once the CPU reaches 95 °C.
- The Tab key applied whatever a slider showed when the focus passed over it.
- **Settings that did nothing.** "Start minimized", "Show tray icon",
  "Temperature unit" and "Auto-check updates" were stored and never used.
- Fan modes set outside the app (Turbo, a fixed speed) were shown as "Full".
- **The temperature chart was drawn in black.** A canvas can't resolve CSS
  variables. Time labels now follow the language too.
- **A running LED animation reopened as "Smooth"** and was replaced by it on the
  first edit.
- Fans, Keyboard and LED pages briefly jumped back to the old value after a
  change.
- The window no longer freezes while the daemon is busy with the EC.
- An update no longer resets the daemon's settings. Without the migration added
  here, moving to upstream's new file format would drop the charge limit and turn
  anonymous statistics back on for anyone who had opted out. "Restore defaults"
  leaves that choice alone as well.
- A protocol mismatch is reported as one instead of "failed to fill whole
  buffer".
- A change could be reported as failed after it had already reached the hardware,
  if it coincided with a background sample.
- CI and releases build again: the tests need Node 22 or newer, the workflows
  were still on Node 20.

### Notes
- Manual fan speeds and a permanent Turbo mode exist in upstream's CLI but are
  left out of the GUI: a fixed low speed can overheat the laptop under load, and
  Turbo wears the fans out when left on.

## [0.3.0-beta] - 2026-08-07

_Tagged, but never published: the release build failed. Shipped with 0.5.0._

A bug-hunt release. Two review passes over the GUI, the daemon and the IPC
layer turned up a batch of real defects — several of them silent, where the app
reported success and the hardware disagreed.

### Fixed
- **Power profile snapped back to the previous value after every click.** The
  settings-sync effect listed `busy` in its dependencies, so when `busy` flipped
  back to false after a successful apply it re-ran against the *stale*
  `settings` snapshot taken at mount and overwrote the new selection. The
  hardware had switched; only the UI lied. Now a snapshot is adopted once, and
  the page re-reads the daemon after applying.
- **Picking an LED preset from Auto or Static mode did nothing to the ring.**
  `applyPreset` routed through `commitConfig`, which bails out while the mode is
  not yet `Animation` — and the following `setMode` only touched local state, so
  no IPC call was ever made. The UI showed a running animation that wasn't.
- **Battery LEDs indicated "fully charged" at any charge level.** With charging
  unrestricted, a FlexiCharger board stores max = 0, so `charge_stop_level`
  returned 0 and `soc >= stop` was always true. It now reads 0 as 100.
- **A charge limit awaiting its precondition was silently discarded on sleep or
  shutdown.** The state-save path overwrote the user's desired intent with
  whatever the EC currently had, so a limit the daemon had accepted but not yet
  applied (it replies `Precondition` and stores it) vanished, leaving the
  post-boot reconcile with nothing to do. The desired intent is now preserved
  unless the EC agrees with it.
- **Power profile, fan mode, keyboard backlight and LED mode were never written
  to disk.** Only the charge setter called `save()`; the rest relied on an
  incidental save in the connection-reset path, which is skipped whenever its
  `try_lock` fails. Every setter now persists.
- **Upgrading from 0.4.x logged `Failed decode state file!`.** The schema check
  was unreachable: bincode decoded the whole struct before anything could read
  `state.version`. The version is now read on its own first, so a mismatch is a
  clean reset. A stale file whose first byte happens to equal the current schema
  version is rejected too, rather than being pushed to the EC as if it were ours.
- **Persisted preferences didn't apply until the Settings page was opened.** The
  poll interval, history window and log level were pushed from inside that page,
  so a saved 10 s interval reverted to the 3 s default on every launch. They're
  now applied app-wide at startup.
- **"Close to tray" had no effect** — the window was always hidden regardless.
  The toggle is now honoured.
- **Two unimplemented IPC daemon commands panicked the connection thread**
  (`todo!()`), leaving the caller waiting for a reply that never came. They
  return an error now.
- **Daemon startup could fail over optional telemetry**: a `?` on an EC read
  used only for the telemetry ping aborted `main`. Unreachable on Windows,
  possible on Linux via `/dev/port`. Now logged and skipped.
- **The daemon version in Settings always read "—."** `ConnectionStatus`
  serialized `daemon_version`, but `rename_all` renames enum *variants*, not
  fields inside struct variants — that needs `rename_all_fields`.
- **The battery page's selection bounced back for a few seconds after applying**
  a preset, because telemetry lags by up to one poll interval. The applied
  preset now stays selected until telemetry confirms it.
- `stores/capabilities.ts` declared `duty_max` where Rust sends `dutyMax`.
  Latent — nothing reads it yet — but it would have read `undefined`.

### Changed
- "Start minimized" and "Show tray icon" are stored but not wired to anything,
  so they're now shown disabled and labelled as not implemented instead of
  looking functional.

### Notes
- Added the first JS test setup (vitest + jsdom + Testing Library) along with a
  regression test for the power-profile revert, plus Rust tests covering the
  state-schema upgrade path and the Rust↔TS serde contracts. Each new test was
  confirmed to fail against the unfixed code.
- Known, not fixed: on N155D the LED bypass and the CPU fan policy share EC byte
  `0x4F` (already tracked in `KNOWN_CONFLICTS` upstream), so those two controls
  can disturb each other on that board. Needs hardware to verify.

## [0.2.3-beta] - 2026-08-07

Two fixes on top of `0.2.2-beta`, one of them a regression it introduced.

### Fixed
- **LED ring animations failed with `missing field maxBrightness`.**
  `BreathConfigArg` carried `#[serde(rename_all = "camelCase")]`, so it expected
  `maxBrightness` while the frontend's `BreathConfig` (and the whole preset
  table in `src-ui/pages/led/presets.ts`) uses snake_case. Any attempt to apply
  an animation was rejected before reaching the daemon.

  This mismatch predates `0.2.2-beta` — it was present as far back as
  `0.1.6-beta` — but it only surfaced now, because restoring `Animation` mode
  from the daemon's settings applies the configuration on page load rather than
  waiting for a click.

  Added deserialization tests covering the exact payloads the frontend sends
  for LED (auto / static / animation, including the `Sec0_5` delay variant),
  fan modes, keyboard levels and power profiles, so naming drift between the
  two sides fails in CI instead of at runtime.

- **Controls could stay permanently disabled (regression in `0.2.2-beta`).**
  Gating a control on "the daemon's state isn't known yet" meant that if the
  first `get_settings` call lost the race with the daemon becoming reachable,
  nothing retried it and the control stayed dead — most visibly the power
  profile switcher on the Overview page.

  Controls are now only disabled while an apply is genuinely in flight; an
  unknown state shows as "no option highlighted" instead of a dead control.
  `useDaemonSettings` also retries the initial read (up to 5 times, 1 s apart)
  rather than relying solely on a reconnect event.

## [0.2.2-beta] - 2026-08-07

Every control now shows what the hardware is actually set to.

### Fixed
- **Controls reset to a hardcoded default when navigating between tabs.** Apply
  Performance on the Power page, switch tabs and come back, and it read
  "Default" again — the profile was applied and the daemon had it stored, only
  the UI was lying. Same for fan modes, keyboard backlight and the LED ring.

  Each page kept its selection in local React state seeded with a literal
  (`'Default'`, `'Auto'`, `'Medium'`) and never asked the daemon what was in
  force. Navigating away unmounts the page, so that state was discarded and
  re-seeded from the literal on return.

  Pages now read the daemon's persisted settings on mount via a new
  `get_settings` command (backed by the existing `DaemonCommand::GetSettings`),
  and re-read after a reconnect, since the daemon may have restarted or
  restored state on resume. Until the first read completes no option is shown
  as active, rather than falsely highlighting a default.

- **A rejected change left the UI showing a mode that was never applied.** Fan,
  keyboard and LED handlers updated local state before the IPC call and didn't
  roll back on failure. They now revert to the previous value and re-read the
  authoritative state.

- **The Overview page's profile switcher had both bugs** and additionally only
  logged failures to the console. It now seeds from the daemon and offers only
  the profiles the board accepts.

### Notes
- Fan modes the page doesn't offer (`Turbo`, `Custom`) are folded onto `Full`
  in the display rather than shown as `Auto` — the fans are overridden either
  way, and claiming `Auto` would be wrong.
- The LED breath configuration isn't round-tripped over IPC, so for
  `Animation` mode the mode itself is restored while the builder keeps its
  local configuration.

## [0.2.1-beta] - 2026-08-07

Hotfix on top of `0.2.0-beta`, released the same day: fan mode control was
silently broken in that build. **If you installed `0.2.0-beta`, upgrade.**

### Fixed
- **Fan mode had no effect on the actual fans.** Switching to Full (or Custom)
  reported success, and the daemon persisted the new mode, but the fans kept
  running at their Auto speed.

  The EC duty address for each fan used to be carried as the `FanIndex` enum
  discriminant (`Cpu = 0x4B`, `Gpu = 0x4D`). Upstream `0.5.0-beta` dropped
  those discriminants while the board profile still derived the address with
  `Addr::Ram(FanIndex::Cpu as u16)` — which then evaluates to `0` and `1`. So
  the daemon wrote the duty cycle into HRAM `0x00`/`0x01` instead of
  `0x4B`/`0x4D`. The thermal-policy write (`0x4F`/`0x4E`) still landed
  correctly, which is why the call succeeded and no error ever surfaced: the
  fans were switched to manual control and then handed a duty value that went
  nowhere.

  Fixed by pinning the literal HRAM offsets in the N155A profile. Added a
  regression test (`fan_duty_addresses_are_real_hram_offsets`) that rejects a
  duty address low enough to be an enum cast rather than a real offset;
  verified it fails against the old code and passes against the fix.

  This is an upstream defect, not a fork-only one — it affects any client of
  the upstream `0.5.0-beta` daemon on a board with fan control.

## [0.2.0-beta] - 2026-08-07

Synced with upstream `0.5.0-beta`, which replaced the single-board hardcoded
EC layout with declarative board profiles and added capability discovery. The
GUI now asks the daemon what the hardware can do instead of assuming our own
machine.

> **Upgrade note — install the GUI and the daemon together.** The IPC protocol
> version moved to `0.5.x`, and the handshake rejects a client whose major or
> minor version doesn't match the daemon's. A `0.1.x` GUI will refuse to
> connect to this daemon and vice versa, so run the new MSI (it installs both)
> rather than updating only one side.

### Added
- **Capability-driven UI.** The GUI fetches `GetCapabilities` once per daemon
  connection and gates controls on the result: fan columns follow the fans the
  board actually reports, power profiles are filtered to the ones it accepts,
  and the keyboard-backlight and LED-ring sections hide what the board can't
  drive. When capabilities are unavailable (no daemon yet) everything stays
  visible, so a transient disconnect doesn't blank the UI.
- **Charge presets come from the daemon.** The Battery page renders exactly
  the presets the daemon resolved for the detected board rather than a
  hardcoded list of five, so a board with a different charge backend (e.g.
  firmware-owned thresholds, or hold-charge) gets the right options.

### Changed
- Charge control moved from the legacy `SetChargeLimit` to `SetChargeIntent`
  and `GetChargeStatus`. An intent the daemon can't apply *yet* is reported as
  pending with the daemon's own reason shown verbatim, instead of surfacing as
  a generic error.
- The Power page no longer shows a hardcoded `0x01`/`0x02`/`0x03` "EC value":
  that mapping now lives in per-board profiles inside the daemon, so the GUI
  can't state it without guessing. It reports the detected board instead.

### Notes
- `FanMode::Turbo`, new upstream, is intentionally **not** exposed in the GUI:
  it runs without thermal safety and has not been validated on this hardware.
- Both fork-specific daemon patches survive the merge — the boot-time EC probe
  retry (now wrapping upstream's `probe_chip`) and the EC I/O lock watchdog.
  Our hardcoded HRAM base scan was dropped in favour of upstream's
  `detect_hram()`, which takes candidates from the board profile.

## [0.1.6-beta] - 2026-06-12

A boot-reliability release. On a cold boot the daemon could lose a race
against its own kernel driver and end up dead, leaving the GUI showing
"daemon not reachable" until someone started the service by hand. That's
fixed on two fronts.

### Fixed
- **Daemon survives the boot-time race with the `inpoutx64` kernel
  driver.** Both `LecooControlDaemon` and the `inpoutx64` driver are
  auto-start; on a cold boot the service could come up while the driver
  was still initialising, so `IsInpOutDriverOpen()` returned 0 on the
  first try and `RawPortIo::new()` hit a hard `bail!` with no retry — the
  process exited (1067) and the service was left STOPPED until a manual
  `sc start`. `RawPortIo::new()` now retries the open up to 10 times with
  a 1 s back-off. Crucially, `inpoutx64.dll` opens the driver from its
  `DllMain` (on load), *not* on every `IsInpOutDriverOpen()` call, so a
  second `is_open()` on the same loaded library would keep returning 0;
  each retry therefore drops the `Library` (libloading's `Drop` calls
  `FreeLibrary`, unloading the DLL) and reloads it, forcing a fresh
  `DllMain` → driver open against the (by then running) driver. The first
  attempt still fires immediately, so a healthy boot is not slowed down.
  Each failed attempt and the final give-up are logged. This is the same
  class of boot-time race already worked around for EC port probing in
  `0.1.2-beta`.

### Changed
- **Installer: the daemon service now auto-restarts on failure.** The MSI
  adds a `util:ServiceConfig` (WixUtilExtension) to the `ServiceInstall`,
  so the SCM restarts `LecooControlDaemon` on a crash with a 5 s delay and
  resets the failure counter after a day of being healthy. WiX 3's
  `util:ServiceConfig` takes a single restart delay (not the per-action
  5 s / 10 s / 30 s ladder you'd get from `sc failure`), so all three
  failure actions share the 5 s delay. This is belt-and-suspenders for
  older installs and any future crash, complementing the in-daemon retry
  above. No `tauri.conf.json` change was needed: tauri-bundler discovers
  the `util` namespace from the `.wxs` and always links
  `WixUtilExtension.dll` into `light`.

### Docs
- **Added a "Linux support" section** to `README.md`, `README_RU.md` and
  `README_CN.md`. The GUI is Windows-only today (built, packaged and
  tested on Windows); the upstream daemon has experimental Linux support
  and the GUI code is largely platform-agnostic (the IPC layer already
  abstracts named pipes vs. Unix sockets, and Windows-only paths have Unix
  stubs), so a port is feasible but is not built or tested yet. The
  "Daemon improvements" bullet was also updated from *planned* to reflect
  that the Windows 11 25H2 service-start fix has now landed.

## [0.1.5-beta] - 2026-05-28

### Fixed
- **"Open release page" button in Settings now actually opens GitHub.**
  The 0.1.4-beta attempt at fixing this added a `shell:allow-open`
  capability with a custom `{ "url": "https://github.com/**" }`
  allow-list, but `tauri-plugin-shell` does not read scope from the
  capability allow-list — it reads a single regex from
  `tauri.conf.json > plugins.shell.open` instead, so our allow-list
  was silently ignored and the click failed ACL validation. Dropping
  the custom allow-list and letting the plugin's default regex
  (`http(s)`/`mailto`/`tel`) gate the URL is enough for our two
  call sites (`releaseUrl` and `REPO_URL`), and matches the way the
  shell plugin actually wants to be configured.

### Changed
- **Installer**: Windows install directory unified to
  `C:\Program Files\LecooControlCenter\` (no spaces) across both the
  MSI installer and `scripts/windows/install.bat`. Previously the MSI
  installed under `Lecoo Control Center` (with spaces) while the .bat
  installer used `LecooControlCenter` (no spaces) — this is now
  consistent. Upgrade from earlier MSI versions is handled
  automatically via `MajorUpgrade` (the explicit `upgradeCode` is
  now pinned in `tauri.conf.json` so renaming the product no longer
  shifts it); the old empty `Lecoo Control Center` folder may be
  deleted manually after the upgrade.

## [0.1.4-beta] - 2026-05-23

Two small fixes from user feedback right after `0.1.3-beta`.

### Fixed
- **"Open release page" in Settings now actually opens GitHub.**
  `@tauri-apps/plugin-shell::open` was failing silently because the
  webview capability list didn't include `shell:allow-open`. Added it
  with a scope restricted to `github.com` and `*.github.com` so the
  permission can't be misused. Same fix unblocks the "View on GitHub"
  link in the About card.

### Changed
- **Fans page shows both fans side by side.** The CPU/GPU segment up
  top was hiding half the data — temp + rpm + mode for CPU and GPU
  now live in their own columns, and each fan has its own `Auto / Full`
  segment. Mode-per-fan was already supported on the daemon side; the
  UI just didn't surface it.

## [0.1.3-beta] - 2026-05-23

Polish + acceptance pass. No headline features, just smaller fixes that
follow from going through the whole UI screen by screen.

### Added
- **Telemetry poll interval is now actually wired.** The Settings
  segment used to be cosmetic; it now drives the Rust poller through a
  new `set_poll_interval` command. Choices are 3 s / 5 s / 10 s (1 s
  was removed — too aggressive on the EC, see `0.1.2-beta`). Choice is
  persisted and re-applied to the poller on every Settings mount.
- **Daemon version mismatch gets its own overlay.** When the IPC
  handshake rejects the GUI because of a protocol-major mismatch, the
  `DaemonOverlay` now reads `Daemon version mismatch` with an explicit
  "reinstall both from the same MSI" message instead of the generic
  `Daemon error` title.
- **`pnpm i18n:check` script** walks `en.json` / `ru.json` / `zh.json`,
  prints missing keys, extra keys, and untranslated leaves. Wired into
  the CI workflow so future translation drift fails the build instead
  of shipping silently.

### Fixed
- One Russian string (`Канал IPC`) that had been left in English.

### Build
- NSIS installer was on the table for this release. After looking at it
  we decided to stick with MSI only: Tauri's NSIS bundler doesn't know
  about Windows services natively, and bolting `sc create / sc start`
  through `NSIS_HOOK_POSTINSTALL` would introduce a second install path
  to test for no real user benefit (the wizard UI is roughly the same
  to a Windows user either way). Revisit if there is demand.

## [0.1.2-beta] - 2026-05-23

Acting on community feedback ([upstream maintainer's tech write-up on
SMI behaviour][smi-thread]): the GUI no longer evaluates fan curves
client-side, and it pesters the EC noticeably less often.

[smi-thread]: https://4pda.to/forum/index.php?showtopic=1115067 (Lenovo Lecoo Pro 14 thread on 4pda)

### Removed
- **Custom fan curves removed from the Fans page.** Evaluating a curve
  in the GUI meant polling the EC every 500 ms and writing back a PWM
  value, which on these boards triggers SMIs (System Management
  Interrupts) — those briefly pause the entire CPU and show up as DPC
  latency, audio glitches and FPS drops. A correct implementation has
  to live in the daemon (with hysteresis and a failsafe-on-crash), and
  that's upstream's call to make. Until then the Fan page exposes only
  the EC's two modes: **Auto** (the built-in thermal table, respects
  the active power profile) and **Full** (both fans at 100%).
- `gui/src/curve.rs`, `gui/src/curve_runner.rs`, the SVG fan-curve
  editor, the Silent/Balanced/Aggressive presets, and the
  `get_fan_curve` / `set_fan_curve` / `set_fan_curve_enabled` Tauri
  commands are all gone. The remaining `set_fan_mode` command stays
  the same.

### Changed
- **Telemetry poll rate lowered from 1 Hz to 0.33 Hz** (one sample
  every 3 s). That's still smooth enough for a chart someone is
  looking at, and it cuts our EC port-I/O traffic to a third.
- **The poller now parks while the window is hidden.** When the user
  closes the window to tray, `set_poll_paused(true)` stops further
  IPC round-trips entirely; the connection stays open so resumes are
  instant. Re-opening the window from the tray re-arms polling and
  pulls a fresh sample immediately.

### Daemon (fork-only changes)
- **EC port probing now retries up to 5 times with a 400 ms back-off.**
  On Windows 11 25H2 the Service Control Manager started releasing
  services slightly before the EC finishes its own power-on init, so
  the first probe could read `0xFF` on every port and the daemon would
  bail. Adding a short retry loop is enough to ride out that race
  without slowing the happy path (first probe almost always succeeds).
- **EC I/O lock has a watchdog.** A background thread polls
  `EcDevice::lock_age_ms` once a second and writes a `WARN`-level log
  line when a single batch holds the mutex past 2 s — usually a stuck
  SMI or a wedged super-I/O transaction. Each `with_batch` call also
  logs at WARN when its own elapsed time crosses 500 ms, so we get a
  trail in the diagnostics bundle even on milder slowdowns.

## [0.1.1-beta] - 2026-05-23

Patch release with the first batch of feedback fixes after `0.1.0-beta`.

### Added
- **Real battery info on the Overview dashboard.** `BatteryCard` was a
  placeholder; it now shows the live battery percentage, the configured
  FlexiCharger range, an AC-status line ("Charging" / "At charge limit"
  / "Plugged in" / "On battery"), and a tick mark on the progress bar
  at the upper charge limit.
- **Battery percent + AC status piped through the telemetry sample**, so
  the dashboard updates once a second alongside temperatures and RPMs.
  AC status is read from Windows' `GetSystemPowerStatus` directly in
  the GUI process — no daemon work needed.
- **Battery page now reflects the actual limit on disk.** If the daemon
  is configured for 70–80%, the page opens with "Balanced" already
  selected instead of always starting on Balanced regardless. The page
  also shows the live battery percentage in its header.

### Changed
- **Titlebar window controls follow Windows conventions** — three
  square buttons on the right (minimize, maximize/restore, close), with
  close lighting up `#e81123` on hover. The macOS-style traffic-light
  dots are gone.
- **App version is now read from `tauri.conf.json` at runtime** via
  `@tauri-apps/api/app::getVersion`. The hardcoded `0.1.0` strings in
  Titlebar and Settings are gone — one place to bump for every release.
  GUI Cargo crate has its own version (separate from the workspace one)
  to stay in sync with the Tauri config.

### Fixed
- **"Check for updates" returned HTTP 404** when every release was a
  prerelease, because GitHub's `/releases/latest` endpoint hides
  prereleases. Switched to listing `/releases` and taking the most
  recent entry regardless of the prerelease flag.

## [0.1.0-beta] - 2026-05-22

First public build of the A-mi13 fork. Ships the GUI, the MSI installer
that registers the daemon as a Windows service, and the diagnostics
plumbing needed for sensible bug reports.

### Added

#### GUI — overall shell
- Tauri 2 + React + TypeScript desktop app under `gui/`.
- Custom titlebar with macOS-style traffic-light buttons and a live
  connection-status pill driven by the Rust poller.
- Sidebar navigation with grouped sections (Hardware, Lighting, Settings)
  and active-route highlighting.
- Dark / Light / Auto theme, all colours driven from CSS variables so
  charts, sparklines and the LED preview ring follow the active theme.
- English, Русский and 中文 translations. Language is detected from the
  persisted store first, then `localStorage`, then the browser.

#### Overview dashboard
- Four stat tiles (CPU temp, system temp, CPU fan RPM, GPU fan RPM) with
  inline-SVG sparklines. The CPU tile turns warning-red at ≥ 85 °C.
- uPlot temperature chart with selectable time ranges (30 s / 60 s / 5 m /
  30 m), drawn from a bounded telemetry history (up to 30 min).
- Power-profile segmented control (Silent / Default / Performance) that
  round-trips through `set_power_profile`.
- Fans summary card with per-fan RPM bars and a Battery placeholder.

#### Fan curves
- Per-fan SVG editor for CPU and GPU. Drag points to move, double-click
  to add, right-click to remove (minimum two points enforced). A live
  cursor rides the curve at the current temperature; the > 80 °C area is
  shaded as a soft warning.
- Three starter presets (Silent / Balanced / Aggressive).
- Mode segment (Auto / Curve / Full). Auto and Full hand control back to
  the EC; Curve activates the client-side runner.
- Client-side runner: a 500 ms Tokio task evaluates the curve against the
  latest telemetry sample, maps percentages into the EC duty cycle range
  (0–220), and pushes `SetFanMode::Custom` over IPC. *(Server-side
  evaluation is the next milestone — see "Known limitations".)*

#### Power / Battery / Keyboard
- Power page with the profile segment, per-profile description, and an
  EC diagnostics card (EC value + applied-at timestamp).
- Battery page exposes all five FlexiCharger limits (Full / High /
  Balanced / Maximum Lifespan / Desk Mode) with real percentage ranges
  and a one-line rationale per option.
- Keyboard page offers Off / Low / Medium / High presets plus a 0–255
  custom slider. A three-row mini-keyboard preview lights up in real
  time so the brightness is honest before the daemon round-trips.

#### LED Ring
- Three modes: Auto (let the EC drive it), Static (slider 0–255 with a
  glowing preview ring), Animation (a full `BreathConfig` builder).
- 11 named animation presets mirroring the upstream `ipc::BreathConfig`
  constants (smooth, sleep, alert, zen, ping, energetic, warning,
  vacuum, panic, sonar, toxic). Each preset tile has its own breath-curve
  thumbnail so you can preview the shape without applying it.
- Live preview ring driven by `requestAnimationFrame`, sampling the
  same breath equation the EC will run.

#### System tray
- Tray icon shown with the real app icon (the previous placeholder
  1×1 PNGs are gone).
- Tooltip is live: CPU temp, system temp, CPU fan RPM and GPU fan RPM
  refresh on every poller tick.
- Menu offers Open window, Power-profile submenu, Fans submenu, and
  Quit. Left-clicking the icon brings the window to the front.
- Closing the window hides it instead of exiting; Quit in the tray menu
  is the real way out.

#### Settings
- Six grouped cards: Appearance, Behavior, Telemetry, Updates, Daemon,
  Diagnostics, plus an About card. Every change applies immediately.
- Autostart toggle uses `tauri-plugin-autostart` to register / remove the
  per-user `Run` key. Settings reads the OS state at mount so the toggle
  never lies about reality.
- Updates card has a "Check for updates" button that queries the GitHub
  Releases API, compares against the embedded version and shows a link
  to the release page when a newer tag exists.
- Diagnostics card opens the log folder, copies a diagnostics bundle to
  the clipboard (with a non-async `execCommand` fallback for webview
  environments that block `navigator.clipboard`), and toggles verbose
  logging at runtime through `set_log_level`.

#### Daemon connectivity
- 1 Hz Rust poller connects to the daemon over the named pipe, emits
  `telemetry` and `connection-status` events to the webview, and
  reconnects with a 2 s back-off (interruptible by a `Notify` signal so
  the "Retry now" button is instant).
- Modal `DaemonOverlay` when the connection is anything other than
  `connected`. Explains the situation, lists `sc query` / `sc start`
  commands, and offers a Retry button.

#### Diagnostics & logging
- `tracing-subscriber` with both stdout and a daily-rotating file
  appender under `%LOCALAPPDATA%\Lecoo Control Center\logs\`.
- `EnvFilter` sits behind a `reload::Handle` so verbose logging can be
  flipped at runtime without restarting.
- `get_diagnostics_bundle` Tauri command produces a copy-paste-ready
  markdown block with the GUI version, OS info, daemon state, the last
  connection error and the tail of today's log.
- React `ErrorBoundary` wraps the whole app: on a render-time crash the
  user gets the stack trace and a retry button instead of a blank
  WebView2.

### Build & release

- WiX MSI installer (`gui/wix/daemon-service.wxs`) ships
  `lecoo-ec-daemon.exe`, `inpoutx64.dll` and the GUI, then registers
  `LecooControlDaemon` as a LocalSystem auto-start service. The service
  starts on install, and stops + unregisters on uninstall, so MSI repair
  and upgrade stay clean.
- `pnpm tauri build` produces a single `.msi` — the daemon is built in
  release as a `beforeBundleCommand` step.
- `.github/workflows/release.yml`: tag-triggered (`v*.*.*`) Windows build
  that runs the unit tests, produces the MSI, attaches a SHA-256, and
  publishes a GitHub Release with notes pulled from this file.
- `.github/workflows/rust.yml`: CI on every push and PR. Workspace tests
  run on Windows (full) and Linux (`--exclude gui`, because Tauri's
  webview stack is Windows-only here). UI job runs `tsc --noEmit` and
  `vitest`.
- `branding/screenshots/` slot for the four screenshots referenced from
  the README, with a small README in that folder describing what each
  filename should show.
- `scripts/make-icon.mjs`: turns the horizontal brand logo into a square
  PNG so `pnpm tauri icon` can regenerate the full icon set whenever the
  artwork changes.

### Tests
- Rust: the `gui` crate has 11 unit tests covering fan-curve
  interpolation, EC duty-cycle mapping, update-version comparison and
  the IPC handshake error path.
- TypeScript: 11 vitest cases over the fan-curve editor helpers (sort,
  clamp, coordinate mapping, interpolation mirroring the Rust side).

### Known limitations

- The MSI is not yet code-signed, so Windows SmartScreen will show a
  "Microsoft Defender SmartScreen prevented an unrecognized app from
  starting" prompt on first run. Click **More info → Run anyway**.
- The fan curve is evaluated client-side (in the GUI) at 500 ms
  intervals. If the GUI is closed the EC's auto profile takes over.
  Server-side evaluation is the headline item in the next release.
- Tauri's full updater (auto-download + replace) requires a signed
  build, so the in-app updater currently points the user at the release
  page rather than installing the new MSI directly.

## Upstream baseline

Based on `LaVashikk/Lecoo-Control-Center` at version 0.5.0-beta. Upstream changelog preserved below.

---

## [0.5.0-beta] - upstream

### Added
- Board-profile system (`daemon/src/ec/profile/`): per-board declarative specs for fans, sensors, PWM and charge thresholds, with DMI-based auto-detection, plus a `GetCapabilities` IPC request so clients can discover what the hardware actually supports.
- `ChargeIntent` / `ChargeStatus` charge API (`Full` / `Preserve` / `Freeze`), replacing the fixed `ChargeLimit` preset list. Presets are now resolved by the daemon per board.
- `FanMode::Turbo` (unsafe, no thermal safety) alongside `Auto` / `Full`.
- `Unsupported` and `Precondition` IPC responses for unsupported boards and unmet preconditions.
- Keyboard backlight support for the Lecoo N161A (IT5570-02) chassis.
- Dynamic CLI argument parsing and localisation (`cli/locales/`, `cn.yml` renamed to `zh-CN.yml`).
- Unit tests for board settings; systemd auto-detection with terminal-logger fallback.

## [0.4.1] - 2026-07-15

### Added
- Added keyboard backlight support for the Lecoo N161A (IT5570-02) chassis. Note: battery charge limits and fan control for N161A are not yet supported.

## [0.4.0] - 2026-05-06

### Added
- Added insecure mode for daemon operation.
- Implemented flexible keyboard backlight control with custom brightness values.
- Added comprehensive i18n support for all CLI arguments (English and Russian).
- Added charge indicator status control logic.
- Added Simplified Chinese README documentation.

### Changed
- Improved help messages and output for the `charge` CLI command.
- Updated telemetry with additional system information.
- Updated README with installation instructions.

### Fixed
- Fixed EC state preservation during system Suspend/S4 (hibernation).
- Fixed PWM mux and bypass timer for custom keyboard backlight control.
- Fixed charge limit state being overridden on unknown values.

### Refactored
- Introduced atomic batching for EC I/O operations for better performance and safety.
- Centralized EC offsets into board-specific profiles.
- Simplified IPC protocol by removing `IpcResponse::Message`.

## [0.3.3] - 2026-03-23

### Added
- Added a new `monitoring` CLI command for real-time, continuous tracking of CPU/System temperatures and fan speeds.
- Added a `both` target option to the `fan` CLI command, allowing users to control CPU and GPU fans simultaneously (e.g., `fan both auto`).

### Changed
- Updated the Windows daemon initialization logic to explicitly require a `--service` flag and introduced a 3-second startup delay to improve service stability.

### Fixed
- Ensured that panic logs in the Windows service are explicitly flushed to disk before telemetry is sent, preventing log data loss during a crash.


## [0.3.2] - 2026-03-21

### Changed
- The daemon now completely restores all device settings (including battery charge limits) upon system wake-up, whereas previously only the LED mode was restored.
- The Linux installation script (`install.sh`) now features extensive pre-installation safety checks, including `/dev/port` accessibility validation and virtualization detection.
- The Linux uninstallation script (`uninstall.sh`) now interactively prompts the user before deleting saved daemon configuration data.

### Fixed
- Fixed an issue where battery charge limits were not being saved to the configuration state during system shutdown or hibernation.
- Fixed Linux daemon failing to properly detect and handle system hibernation (S4) by implementing `systemd` job monitoring alongside `logind`.
- Fixed Windows daemon power event handling to properly map Suspend events to the new hibernation logic, ensuring state is saved correctly on Windows platforms.


## [0.3.1] - 2026-03-20

### Added
- Battery charge limits are now actively applied when loading daemon settings.
- Added `RpcSs` as a dependency in the Windows installation script (`install.bat`) to ensure more reliable service startup.

### Changed
- CPU and OS information on Windows is now fetched directly from the Windows Registry instead of using `raw_cpuid`.
- Refactored the Windows daemon startup flow to explicitly wait for the OS service initialization to complete before binding the IPC server and initializing EC communication, preventing potential race conditions.

### Fixed
- Fixed a bug in EC HRAM window base address detection by correctly treating `0xFF` (instead of `0`) as the uninitialized offset.
- Prevented the daemon from crashing (panicking) during system shutdown if reading the keyboard backlight state fails.
- Ensure the active power profile is correctly read and saved alongside the keyboard backlight state during system shutdown.
- Fixed the Windows uninstaller script (`uninstall.bat`) attempting to remove the wrong service name (`LecooControlCenter` instead of `LecooControlDaemon`).
