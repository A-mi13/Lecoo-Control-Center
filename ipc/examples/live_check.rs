//! Changes every setting on a real laptop through the running daemon, reads each
//! one back and restores what was there:
//!
//!     cargo run -p ipc --example live_check
//!
//! Takes about 20 seconds. The keyboard, the LED ring and the fans will react.

use std::{thread::sleep, time::Duration};

use ipc::{DaemonCommand, IpcClient, IpcRequest as Req, IpcResponse as Res};
use lecoo_types::{caps::Capabilities, ec_types::*, metrics::Metrics, settings::CurrentSettings};

struct Check {
    client: IpcClient,
    failed: u32,
}

impl Check {
    fn ask(&mut self, req: Req) -> Res {
        self.client.request(&req).expect("daemon connection")
    }

    fn settings(&mut self) -> CurrentSettings {
        match self.ask(Req::DaemonCommand(DaemonCommand::GetSettings)) {
            Res::Settings(s) => *s,
            other => panic!("GetSettings: {other:?}"),
        }
    }

    fn metrics(&mut self) -> Metrics {
        match self.ask(Req::GetMetrics { live: Some(1000), since: None }) {
            Res::Metrics(m) => m,
            other => panic!("GetMetrics: {other:?}"),
        }
    }

    fn rpm(&mut self) -> (u16, u16) {
        match self.ask(Req::GetFansRPM) {
            Res::FanRpm { cpu, gpu } => (cpu, gpu),
            other => panic!("GetFansRPM: {other:?}"),
        }
    }

    fn set(&mut self, req: Req) {
        let res = self.ask(req.clone());
        if res != Res::Success {
            self.report(false, &format!("{req:?} -> {res:?}"));
        }
    }

    fn report(&mut self, ok: bool, what: &str) {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        self.failed += !ok as u32;
    }
}

fn main() {
    let client = IpcClient::connect().expect("the daemon is not running");
    let mut c = Check { client, failed: 0 };
    let caps: Capabilities = match c.ask(Req::DaemonCommand(DaemonCommand::GetCapabilities)) {
        Res::Capabilities(caps) => *caps,
        other => panic!("GetCapabilities: {other:?}"),
    };
    let before = c.settings();
    println!("{} · daemon {}", caps.board, caps.daemon_version);

    for profile in caps.power_profiles.clone() {
        c.set(Req::SetPowerProfile(profile));
        let on_ec = c.ask(Req::GetPowerProfile) == Res::PowerLimit(profile);
        let stored = c.settings().power_profile == profile;
        c.report(on_ec && stored, &format!("power profile {profile}: EC {on_ec}, stored {stored}"));
    }
    c.set(Req::SetPowerProfile(before.power_profile));

    if caps.kbd.levels {
        use KeyboardBacklightLevel as L;
        for level in [L::Off, L::Low, L::Medium, L::High, L::Custom(90)] {
            c.set(Req::SetKeyboardBacklight(level));
            let on_ec = c.ask(Req::GetKeyboardBacklight) == Res::KeyboardBacklight(level);
            let stored = c.settings().keyboard_backlight == level;
            c.report(on_ec && stored, &format!("keyboard {level}: EC {on_ec}, stored {stored}"));
        }
        c.set(Req::SetKeyboardBacklight(before.keyboard_backlight));
    }

    if caps.led.animation {
        for mode in
            [PowerLedMode::Auto, PowerLedMode::Custom(60), PowerLedMode::Animation(BreathConfig::PING)]
        {
            c.set(Req::SetLedMode(mode));
            let stored = c.settings().led_mode == mode;
            c.report(stored, &format!("LED {mode:?}: stored {stored}"));
            sleep(Duration::from_millis(700));
        }
        c.set(Req::SetLedMode(before.led_mode));

        c.set(Req::DaemonCommand(DaemonCommand::SetLedOnSleep(PowerLedMode::Custom(0))));
        let stored = c.settings().led_on_sleep == PowerLedMode::Custom(0);
        c.report(stored, "LED while asleep stored");
        c.set(Req::DaemonCommand(DaemonCommand::SetLedOnSleep(before.led_on_sleep)));

        c.set(Req::DaemonCommand(DaemonCommand::SetOverheatAlert(Some(99))));
        let stored = c.settings().overheat_alert_c == Some(99);
        c.report(stored, "overheat alarm stored");
        c.set(Req::DaemonCommand(DaemonCommand::SetOverheatAlert(before.overheat_alert_c)));
    }

    let ranges = caps.charge.custom_range.map(|_| ChargeRange { min: 65, max: 75 });
    let intents = caps.charge.presets.iter().map(|(_, i)| *i);
    for intent in intents.chain(ranges.map(|r| ChargeIntent::Preserve(Some(r)))) {
        // A precondition is a valid answer on boards that have them
        let _ = c.ask(Req::SetChargeIntent(intent));
        let Res::ChargeStatus(st) = c.ask(Req::GetChargeStatus) else {
            panic!("GetChargeStatus")
        };
        let ok = st.desired == intent && (st.effective == intent || st.pending.is_some());
        c.report(ok, &format!("charge {intent:?}: in force {:?}", st.effective));
    }
    let _ = c.ask(Req::SetChargeIntent(before.charge));

    if !caps.fans.is_empty() {
        let idle = c.rpm();
        c.set(Req::BoostFans { seconds: 30 });
        sleep(Duration::from_secs(6));
        let (left, fast) = (c.metrics().fan_boost_left_s, c.rpm());
        c.report(fast.0 > idle.0 && fast.1 > idle.1, &format!("fan boost: {idle:?} -> {fast:?} rpm"));
        c.report(left.is_some_and(|s| (20..=26).contains(&s)), &format!("boost countdown: {left:?} s"));
        let untouched = c.settings_same_fans(&before);
        c.report(untouched, "boost leaves the saved fan mode alone");
        c.set(Req::BoostFans { seconds: 0 });
        sleep(Duration::from_secs(6));
        let (left, slow) = (c.metrics().fan_boost_left_s, c.rpm());
        c.report(left.is_none() && slow.0 < fast.0, &format!("boost stopped: {slow:?} rpm"));
        let res = c.ask(Req::SetFanMode { fan: FanIndex::Cpu, mode: FanMode::Custom(0) });
        c.report(matches!(res, Res::Error(_)), "stopping a fan is refused");
    }

    let after = c.settings();
    c.report(after == before, "everything is back as it was");
    if after != before {
        println!("before {before:#?}\nafter {after:#?}");
    }
    println!("\n{} failed", c.failed);
    std::process::exit(c.failed.min(1) as i32);
}

impl Check {
    fn settings_same_fans(&mut self, before: &CurrentSettings) -> bool {
        let now = self.settings();
        (now.fan_mode_cpu, now.fan_mode_gpu) == (before.fan_mode_cpu, before.fan_mode_gpu)
    }
}
