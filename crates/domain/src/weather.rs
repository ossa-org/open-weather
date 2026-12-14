/// The wind in kilometres per hour, and where it comes from in degrees, if that is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    pub speed: f64,
    pub from: Option<f64>,
}

/// How it is outside. Times are seconds since 1970, temperatures are Celsius, the pressure is in
/// hectopascals at the level of the sea.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    pub at: i64,
    pub temperature: f64,
    pub humidity: Option<f64>,
    pub pressure: Option<f64>,
    pub wind: Option<Wind>,
}

/// What the sky does, in the words every provider can be brought down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sky {
    Clear,
    Fair,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Sleet,
    Snow,
    FreezingRain,
    Thunder,
}

impl Sky {
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Fair => "fair",
            Self::Cloudy => "cloudy",
            Self::Fog => "fog",
            Self::Drizzle => "drizzle",
            Self::Rain => "rain",
            Self::Sleet => "sleet",
            Self::Snow => "snow",
            Self::FreezingRain => "freezing-rain",
            Self::Thunder => "thunder",
        }
    }

    /// Whether something falls from it.
    pub fn is_wet(self) -> bool {
        self >= Self::Drizzle
    }

    /// From the codes of the World Meteorological Organization, as Open-Meteo uses them.
    pub fn of_wmo(code: u8) -> Self {
        match code {
            0 => Self::Clear,
            1 | 2 => Self::Fair,
            45 | 48 => Self::Fog,
            51 | 53 | 55 => Self::Drizzle,
            56 | 57 | 66 | 67 => Self::FreezingRain,
            61 | 63 | 65 | 80..=82 => Self::Rain,
            71 | 73 | 75 | 77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Thunder,
            _ => Self::Cloudy,
        }
    }
}

/// A part of the forecast that starts at `at` and lasts `hours`.
///
/// `low` and `high` are there when the part is long enough to have both. `rain` is in millimetres
/// for the whole part, `chance` in percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub at: i64,
    pub hours: u8,
    pub temperature: f64,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub rain: f64,
    pub chance: Option<f64>,
    pub sky: Sky,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_becomes_a_sky() {
        for (code, sky) in [
            (0, Sky::Clear),
            (2, Sky::Fair),
            (3, Sky::Cloudy),
            (45, Sky::Fog),
            (53, Sky::Drizzle),
            (67, Sky::FreezingRain),
            (81, Sky::Rain),
            (75, Sky::Snow),
            (96, Sky::Thunder),
        ] {
            assert_eq!(Sky::of_wmo(code), sky);
            assert!(!sky.name().is_empty());
        }
        assert!(Sky::Sleet.is_wet());
        assert_eq!(Sky::Sleet.name(), "sleet");
        assert!(!Sky::Fog.is_wet());
    }
}
