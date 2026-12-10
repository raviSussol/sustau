//! BRK-13: the battery on the break screen, which hides the menu bar. The native layer reports what macOS says
//! ([`Power`]); this decides what the break screen shows ([`Shown`]), or that it shows nothing.

use serde::Serialize;

/// At this level or below, on battery, the level shows in the warning colour.
pub const LOW_AT: u8 = 20;

/// The power source as the native layer read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    /// The internal battery's charge, 0–100.
    pub percent: u8,
    /// The battery is being charged.
    pub charging: bool,
    /// The Mac runs on its battery (not the charger).
    pub on_battery: bool,
    /// The Mac has an internal battery (a UPS doesn't count).
    pub has_battery: bool,
}

/// What the break screen shows beside the clock (the `battery` event).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub percent: u8,
    pub charging: bool,
    /// In the warning colour: on battery, at [`LOW_AT`] or less. Never while charging: plugging in has seen to it.
    pub low: bool,
}

/// What shows for `power` (`None` until the native layer has said), with *Show battery* `on` or off. Nothing when
/// plugged in and not charging (full, or held there by macOS) or on a Mac without a battery.
pub fn shown(power: Option<Power>, on: bool) -> Option<Shown> {
    let p = power.filter(|p| on && p.has_battery)?;
    let percent = p.percent.min(100);
    if p.on_battery {
        Some(Shown { percent, charging: false, low: percent <= LOW_AT })
    } else if p.charging {
        Some(Shown { percent, charging: true, low: false })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(percent: u8, charging: bool, on_battery: bool) -> Option<Power> {
        Some(Power { percent, charging, on_battery, has_battery: true })
    }

    /// Proves BRK-13 AC1.
    #[test]
    fn what_the_break_screen_shows() {
        let show = |percent, charging, low| Some(Shown { percent, charging, low });
        // on battery: the level
        assert_eq!(shown(power(64, false, true), true), show(64, false, false));
        // low: at 20% and below, not at 21%
        assert_eq!(shown(power(21, false, true), true), show(21, false, false));
        assert_eq!(shown(power(20, false, true), true), show(20, false, true));
        assert_eq!(shown(power(3, false, true), true), show(3, false, true));
        // charging: the charging mark, never the warning colour
        assert_eq!(shown(power(64, true, false), true), show(64, true, false));
        assert_eq!(shown(power(12, true, false), true), show(12, true, false));
        // plugged in and not charging (full, or held at 80%): nothing
        assert_eq!(shown(power(100, false, false), true), None);
        assert_eq!(shown(power(80, false, false), true), None);
        // no battery (a desktop Mac, also one on a UPS), or nothing heard yet: nothing
        let desktop = Power { percent: 0, charging: false, on_battery: false, has_battery: false };
        assert_eq!(shown(Some(desktop), true), None);
        assert_eq!(shown(Some(Power { on_battery: true, ..desktop }), true), None);
        assert_eq!(shown(None, true), None);
        // the setting off: nothing, whatever the battery
        assert_eq!(shown(power(64, false, true), false), None);
        assert_eq!(shown(power(10, false, true), false), None);
        assert_eq!(shown(power(64, true, false), false), None);
        // a reading over 100 is held to 100
        assert_eq!(shown(power(130, false, true), true), show(100, false, false));
    }
}
