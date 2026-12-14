use crate::{Level, Now};

const ROOM: f64 = 21.0;
const COLD: f64 = 10.0;
const HOT: f64 = 24.0;

/// Whether to open the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    Open,
    Briefly,
    KeepShut,
}

/// What the advice rests on most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    CleanAir,
    DirtyAir,
    Cold,
    Heat,
}

/// Advice about airing. `humidity` is what the air from outside has once it is as warm as a room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airing {
    pub advice: Advice,
    pub reason: Reason,
    pub humidity: Option<f64>,
}

/// Works out whether it is a good time to open the windows.
///
/// Cold air holds little water, so after it warms up in a room it is dry, however damp it was
/// outside. That number says more than the humidity outside does.
pub fn airing(now: &Now, air: Option<Level>) -> Airing {
    let is_dirty = air.is_some_and(|level| level >= Level::Sufficient);
    let (advice, reason) = if is_dirty {
        (Advice::KeepShut, Reason::DirtyAir)
    } else if now.temperature > HOT {
        (Advice::KeepShut, Reason::Heat)
    } else if now.temperature < COLD {
        (Advice::Briefly, Reason::Cold)
    } else {
        (Advice::Open, Reason::CleanAir)
    };
    let humidity = now
        .humidity
        .map(|humidity| in_the_room(now.temperature, humidity));
    Airing {
        advice,
        reason,
        humidity,
    }
}

fn in_the_room(temperature: f64, humidity: f64) -> f64 {
    let warmed = humidity * saturation(temperature) / saturation(ROOM);
    warmed.clamp(0.0, 100.0)
}

/// The pressure of water in full air, after Magnus, in hectopascals.
fn saturation(temperature: f64) -> f64 {
    6.112 * (17.62 * temperature / (243.12 + temperature)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Air, Scale};

    fn now(temperature: f64) -> Now {
        Now {
            at: 0,
            temperature,
            humidity: Some(91.0),
            pressure: None,
            wind: None,
        }
    }

    fn dust(pm25: f64) -> Air {
        Air {
            at: 0,
            pm25: Some(pm25),
            pm10: None,
            index: None,
        }
    }

    #[test]
    fn frosty_air_is_dry_in_a_room() {
        let airing = airing(&now(-1.2), dust(23.0).level(Scale::Polish));
        assert_eq!(airing.advice, Advice::Briefly);
        let humidity = airing.humidity.expect("humidity");
        assert!((humidity - 20.4).abs() < 1.0, "{humidity}");
    }

    #[test]
    fn dirty_air_stays_outside_and_so_does_heat() {
        let verdict = |temperature, pm25| {
            let airing = airing(&now(temperature), dust(pm25).level(Scale::Polish));
            (airing.advice, airing.reason)
        };
        assert_eq!(verdict(15.0, 10.0), (Advice::Open, Reason::CleanAir));
        assert_eq!(verdict(15.0, 60.0), (Advice::KeepShut, Reason::DirtyAir));
        assert_eq!(verdict(31.0, 10.0), (Advice::KeepShut, Reason::Heat));
        assert_eq!(airing(&now(15.0), None).advice, Advice::Open);
    }
}
