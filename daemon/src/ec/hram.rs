//! Picks the HRAM window out of the candidates a board profile lists.
//!
//! Getting it wrong means writing to somebody else's registers, so the choice
//! is made here, away from the port I/O, where it can be tested.

/// What one candidate window holds where the profile expects its sensors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub base:  u16,
    pub cpu_c: u8,
    pub rsoc:  Option<u8>,
}

/// Up to this the temperature alone has always been trusted
const COOL_C: std::ops::RangeInclusive<u8> = 0x11..=0x4F;
/// The sensor tops out at 103 °C, with a little headroom
const MAX_C: u8 = 0x6E;
/// Windows and the EC may be a step apart while the battery is moving
const RSOC_TOLERANCE: u8 = 3;

/// `os_percent` is the battery level the OS reports, if it knows one.
pub fn pick(readings: &[Reading], os_percent: Option<u8>) -> Option<u16> {
    let only = |matches: Vec<&Reading>| match matches[..] {
        [one] => Some(one.base),
        _ => None,
    };
    let plausible = |r: &&Reading| (*COOL_C.start()..=MAX_C).contains(&r.cpu_c);

    // Two independent values agreeing beats any guess about temperatures
    if let Some(percent) = os_percent {
        let agrees = |r: &&Reading| r.rsoc.is_some_and(|s| s.abs_diff(percent) <= RSOC_TOLERANCE);
        if let Some(base) = only(readings.iter().filter(plausible).filter(agrees).collect()) {
            return Some(base);
        }
    }

    let has_battery = |r: &&Reading| r.rsoc.is_some_and(|s| (1..=100).contains(&s));

    // A cool CPU next to a believable battery, what this has always relied on
    let cool: Vec<&Reading> = readings.iter().filter(|r| COOL_C.contains(&r.cpu_c)).collect();
    if let Some(r) = cool.iter().copied().find(has_battery) {
        return Some(r.base);
    }

    // A hot CPU used to be a hard failure: a laptop above 80 °C could not start
    // the daemon at all. Accept it, but only without any ambiguity, and ahead of
    // a cool window that has no battery in it
    let hot: Vec<&Reading> = readings.iter().filter(plausible).filter(has_battery).collect();
    if !hot.is_empty() {
        return only(hot);
    }

    // Boards without a readable battery, or one at 0%
    cool.first().map(|r| r.base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(base: u16, cpu_c: u8, rsoc: u8) -> Reading {
        Reading { base, cpu_c, rsoc: Some(rsoc) }
    }

    /// N155A: the real window is 0x0400, the others read as empty
    fn n155a(cpu_c: u8, rsoc: u8) -> Vec<Reading> {
        vec![r(0xC400, 0xFF, 0xFF), r(0xC000, 0xFF, 0xFF), r(0x0400, cpu_c, rsoc), r(0x0000, 0, 0)]
    }

    #[test]
    fn works_at_any_temperature_the_cpu_can_have() {
        for cpu_c in 20..=103 {
            assert_eq!(pick(&n155a(cpu_c, 79), Some(80)), Some(0x0400), "{cpu_c} °C, OS level known");
            assert_eq!(pick(&n155a(cpu_c, 79), None), Some(0x0400), "{cpu_c} °C, OS level unknown");
        }
    }

    /// The old check would have taken 0xC400 here and written to the wrong registers
    #[test]
    fn a_cool_looking_stranger_does_not_beat_the_window_that_matches_the_battery() {
        let readings = [r(0xC400, 0x30, 0xFF), r(0x0400, 88, 79)];
        for os_percent in [Some(80), Some(74), None] {
            assert_eq!(pick(&readings, os_percent), Some(0x0400), "OS level {os_percent:?}");
        }
    }

    #[test]
    fn refuses_to_guess_between_hot_candidates() {
        assert_eq!(pick(&[r(0xC400, 85, 40), r(0x0400, 88, 79)], None), None);
        assert_eq!(pick(&[r(0xC400, 0xFF, 0xFF), r(0x0400, 0, 0)], Some(80)), None);
        assert_eq!(pick(&[], Some(80)), None);
    }

    /// Whatever was accepted before still is
    #[test]
    fn keeps_the_old_behaviour_for_cool_machines() {
        assert_eq!(pick(&[r(0xC400, 45, 0xFF)], None), Some(0xC400));
        assert_eq!(pick(&[r(0xC400, 45, 0xFF), r(0x0400, 46, 60)], None), Some(0x0400));
        assert_eq!(pick(&[r(0xC400, 45, 0xFF), r(0x0400, 46, 0xFF)], None), Some(0xC400));
        // the OS level disagrees with every window, e.g. a stale value at boot
        assert_eq!(pick(&n155a(45, 60), Some(5)), Some(0x0400));
    }
}
