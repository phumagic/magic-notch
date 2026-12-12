//! Battery reading (starship-battery) + pure transition detection.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BatterySnap {
    pub percent: u8,
    /// On AC power (charging or full).
    pub plugged: bool,
    pub minutes_left: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Low,      // <= 20%
    Critical, // <= 10%
}

pub fn level(percent: u8) -> Level {
    match percent {
        0..=10 => Level::Critical,
        11..=20 => Level::Low,
        _ => Level::Ok,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    PluggedIn,
    Unplugged,
    Low,
    Critical,
}

/// Events to fire when going from `prev` to `cur`. First sample (no prev) fires nothing.
/// Low/Critical fire only when unplugged and the level gets worse (or on unplug while already low).
pub fn detect(prev: Option<&BatterySnap>, cur: &BatterySnap) -> Vec<Event> {
    let Some(prev) = prev else { return vec![] };
    let mut out = vec![];
    if !prev.plugged && cur.plugged {
        out.push(Event::PluggedIn);
    } else if prev.plugged && !cur.plugged {
        out.push(Event::Unplugged);
    }
    if !cur.plugged {
        let (pl, cl) = (if prev.plugged { Level::Ok } else { level(prev.percent) }, level(cur.percent));
        if cl != pl {
            match cl {
                Level::Critical => out.push(Event::Critical),
                Level::Low if pl == Level::Ok => out.push(Event::Low),
                _ => {}
            }
        }
    }
    out
}

/// None on machines without a battery (desktop Mac) or on read errors.
pub fn read() -> Option<BatterySnap> {
    use starship_battery::{Manager, State};
    let mgr = Manager::new().ok()?;
    let b = mgr.batteries().ok()?.flatten().next()?;
    let plugged = matches!(b.state(), State::Charging | State::Full);
    let minutes_left = if plugged { b.time_to_full() } else { b.time_to_empty() }
        .map(|t| (t.value / 60.0).round() as u32);
    let percent = (b.state_of_charge().value * 100.0).round().clamp(0.0, 100.0) as u8;
    Some(BatterySnap { percent, plugged, minutes_left })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(percent: u8, plugged: bool) -> BatterySnap {
        BatterySnap { percent, plugged, minutes_left: None }
    }

    #[test]
    fn levels() {
        assert_eq!(level(21), Level::Ok);
        assert_eq!(level(20), Level::Low);
        assert_eq!(level(11), Level::Low);
        assert_eq!(level(10), Level::Critical);
        assert_eq!(level(0), Level::Critical);
    }

    #[test]
    fn first_sample_silent() {
        assert!(detect(None, &s(5, false)).is_empty());
    }

    #[test]
    fn plug_and_unplug() {
        assert_eq!(detect(Some(&s(50, false)), &s(50, true)), vec![Event::PluggedIn]);
        assert_eq!(detect(Some(&s(50, true)), &s(50, false)), vec![Event::Unplugged]);
        assert!(detect(Some(&s(50, true)), &s(51, true)).is_empty());
    }

    #[test]
    fn low_thresholds_fire_once() {
        assert_eq!(detect(Some(&s(21, false)), &s(20, false)), vec![Event::Low]);
        assert!(detect(Some(&s(20, false)), &s(19, false)).is_empty());
        assert_eq!(detect(Some(&s(11, false)), &s(10, false)), vec![Event::Critical]);
        assert_eq!(detect(Some(&s(21, false)), &s(9, false)), vec![Event::Critical]);
    }

    #[test]
    fn no_low_alert_while_charging() {
        assert!(detect(Some(&s(15, true)), &s(16, true)).is_empty());
        // unplug while already low -> unplug + low
        assert_eq!(detect(Some(&s(15, true)), &s(15, false)), vec![Event::Unplugged, Event::Low]);
    }
}
