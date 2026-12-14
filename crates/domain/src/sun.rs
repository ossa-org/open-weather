use crate::Position;

const HORIZON: f64 = -0.833;
const STEP: i64 = 600;
const AHEAD: i64 = 36 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SunTurn {
    Rise,
    Set,
}

/// Whether any of the sun is over the horizon.
pub fn is_up(position: Position, at: i64) -> bool {
    height(position, at) > HORIZON
}

/// The next sunrise or sunset. Beyond the polar circle there may be none for weeks.
pub fn next_turn(position: Position, from: i64) -> Option<(SunTurn, i64)> {
    let was_up = is_up(position, from);
    let mut steps = (from..from + AHEAD).step_by(STEP as usize);
    let before = steps.find(|at| is_up(position, at + STEP) != was_up)?;
    let (mut early, mut late) = (before, before + STEP);
    while late - early > 1 {
        let middle = early + (late - early) / 2;
        if is_up(position, middle) == was_up {
            early = middle;
        } else {
            late = middle;
        }
    }
    let turn = if was_up { SunTurn::Set } else { SunTurn::Rise };
    Some((turn, late))
}

/// The height of the sun in degrees, after the low precision formulas of the Astronomical Almanac.
fn height(position: Position, at: i64) -> f64 {
    let days = at as f64 / 86_400.0 - 10_957.5;
    let mean = (280.460 + 0.985_647_4 * days).to_radians();
    let anomaly = (357.528 + 0.985_600_3 * days).to_radians();
    let along = mean + (1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin()).to_radians();
    let tilt = (23.439 - 0.000_000_4 * days).to_radians();
    let ascension = (tilt.cos() * along.sin()).atan2(along.cos());
    let declination = (tilt.sin() * along.sin()).asin();
    let sidereal = (280.460_618_37 + 360.985_647_366_29 * days + position.longitude).to_radians();
    let angle = sidereal - ascension;
    let latitude = position.latitude.to_radians();
    let sine =
        latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * angle.cos();
    sine.asin().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: i64 = 1_797_246_000;

    fn minutes_off(found: Option<(SunTurn, i64)>, turn: SunTurn, at: i64) -> i64 {
        let (what, when) = found.expect("a turn");
        assert_eq!(what, turn);
        (when - at).abs() / 60
    }

    #[test]
    fn a_winter_day_in_warsaw() {
        let warsaw = Position::new(52.23, 21.01).expect("position");
        assert!(is_up(warsaw, NOON));
        let dusk = NOON + 3 * 3600 + 23 * 60;
        assert!(minutes_off(next_turn(warsaw, NOON), SunTurn::Set, dusk) <= 3);
        let dawn = NOON + 19 * 3600 + 38 * 60;
        assert!(minutes_off(next_turn(warsaw, dusk + 600), SunTurn::Rise, dawn) <= 3);
    }

    #[test]
    fn the_polar_night_has_no_dawn() {
        let svalbard = Position::new(78.2, 15.6).expect("position");
        assert!(!is_up(svalbard, NOON));
        assert_eq!(next_turn(svalbard, NOON), None);
    }
}
