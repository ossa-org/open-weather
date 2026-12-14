/// What the World Health Organization asks for as the mean of a day, in micrograms per cubic metre.
pub const WHO_PM25: f64 = 15.0;
pub const WHO_PM10: f64 = 45.0;

/// Whose steps the air is put on. Poland has an index of its own, which its stations send too.
/// Everywhere else it is the European one, whose best two steps are what the World Health
/// Organization asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    European,
    Polish,
}

impl Scale {
    const fn pm25(self) -> [f64; 5] {
        match self {
            Self::European => [5.0, 15.0, 50.0, 90.0, 140.0],
            Self::Polish => [13.0, 35.0, 55.0, 75.0, 110.0],
        }
    }

    const fn pm10(self) -> [f64; 5] {
        match self {
            Self::European => [15.0, 45.0, 120.0, 195.0, 270.0],
            Self::Polish => [20.0, 50.0, 80.0, 110.0, 150.0],
        }
    }
}

/// The six steps of an index of air quality, from the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    VeryGood,
    Good,
    Moderate,
    Sufficient,
    Bad,
    VeryBad,
}

impl Level {
    const ALL: [Self; 6] = [
        Self::VeryGood,
        Self::Good,
        Self::Moderate,
        Self::Sufficient,
        Self::Bad,
        Self::VeryBad,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::VeryGood => "very-good",
            Self::Good => "good",
            Self::Moderate => "moderate",
            Self::Sufficient => "sufficient",
            Self::Bad => "bad",
            Self::VeryBad => "very-bad",
        }
    }

    /// The step with this number, counted from zero at the best.
    pub fn of_number(number: u64) -> Option<Self> {
        Self::ALL.get(usize::try_from(number).ok()?).copied()
    }

    fn of_amount(amount: f64, steps: [f64; 5]) -> Self {
        let passed = steps.iter().filter(|step| amount > **step).count();
        Self::ALL[passed]
    }
}

/// Dust in the air, in micrograms per cubic metre. `index` is the verdict of the provider, which
/// may know about gases too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub at: i64,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
    pub index: Option<Level>,
}

impl Air {
    /// The worst of everything that is known.
    pub fn level(&self, scale: Scale) -> Option<Level> {
        let fine = self.pm25.map(|pm| Level::of_amount(pm, scale.pm25()));
        let coarse = self.pm10.map(|pm| Level::of_amount(pm, scale.pm10()));
        [self.index, fine, coarse].into_iter().flatten().max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air(pm25: Option<f64>, pm10: Option<f64>, index: Option<Level>) -> Air {
        Air {
            at: 0,
            pm25,
            pm10,
            index,
        }
    }

    #[test]
    fn the_worst_part_decides() {
        assert_eq!(
            air(Some(13.0), None, None).level(Scale::Polish),
            Some(Level::VeryGood)
        );
        assert_eq!(
            air(Some(23.0), Some(31.0), None).level(Scale::Polish),
            Some(Level::Good)
        );
        assert_eq!(
            air(Some(23.0), Some(90.0), None).level(Scale::Polish),
            Some(Level::Sufficient)
        );
        assert_eq!(
            air(Some(1.0), None, Some(Level::Bad)).level(Scale::Polish),
            Some(Level::Bad)
        );
        assert_eq!(
            air(Some(400.0), None, None).level(Scale::Polish),
            Some(Level::VeryBad)
        );
        assert_eq!(air(None, None, None).level(Scale::Polish), None);
    }

    #[test]
    fn steps_have_numbers_and_names() {
        assert_eq!(Level::of_number(2), Some(Level::Moderate));
        assert_eq!(Level::of_number(6), None);
        let names: std::collections::BTreeSet<_> =
            Level::ALL.iter().map(|level| level.name()).collect();
        assert_eq!(names.len(), 6);
    }

    #[test]
    fn europe_is_stricter_with_clean_air() {
        let level = |pm25| air(Some(pm25), None, None).level(Scale::European);
        assert_eq!(level(5.0), Some(Level::VeryGood));
        assert_eq!(level(12.0), Some(Level::Good));
        assert_eq!(level(30.0), Some(Level::Moderate));
        assert_eq!(level(60.0), Some(Level::Sufficient));
        assert_eq!(level(141.0), Some(Level::VeryBad));
    }
}
