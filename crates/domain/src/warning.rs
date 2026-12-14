/// What a warning is about, so that it can be said in the language of the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hazard {
    FreezingRain,
    Ice,
    Snow,
    Blizzard,
    Rain,
    Thunder,
    Wind,
    Fog,
    Frost,
    SpringFrost,
    Heat,
    Thaw,
    Flood,
    Tornado,
    Hurricane,
}

impl Hazard {
    pub fn name(self) -> &'static str {
        match self {
            Self::FreezingRain => "freezing-rain",
            Self::Ice => "ice",
            Self::Snow => "snow",
            Self::Blizzard => "blizzard",
            Self::Rain => "rain",
            Self::Thunder => "thunder",
            Self::Wind => "wind",
            Self::Fog => "fog",
            Self::Frost => "frost",
            Self::SpringFrost => "spring-frost",
            Self::Heat => "heat",
            Self::Thaw => "thaw",
            Self::Flood => "flood",
            Self::Tornado => "tornado",
            Self::Hurricane => "hurricane",
        }
    }
}

/// A warning of the weather service. `title` and `text` are in its own words, and `degree` goes
/// from 1 to 3.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub id: String,
    pub hazard: Option<Hazard>,
    pub title: String,
    pub text: String,
    pub degree: u8,
    pub chance: Option<u8>,
    pub from: i64,
    pub until: i64,
}

/// The warnings that are not over, the most serious first and then the next one.
pub fn in_force(warnings: &[Warning], now: i64) -> Vec<&Warning> {
    let mut left: Vec<_> = warnings.iter().filter(|one| one.until > now).collect();
    left.sort_by_key(|one| (std::cmp::Reverse(one.degree), one.from));
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning(id: &str, degree: u8, from: i64, until: i64) -> Warning {
        Warning {
            id: id.to_owned(),
            hazard: None,
            title: String::new(),
            text: String::new(),
            degree,
            chance: None,
            from,
            until,
        }
    }

    #[test]
    fn the_worst_comes_first_and_the_past_is_gone() {
        let all = [
            warning("over", 3, 0, 10),
            warning("later", 1, 50, 60),
            warning("soon", 1, 20, 30),
            warning("worst", 2, 40, 60),
        ];
        let ids: Vec<_> = in_force(&all, 10).iter().map(|one| &*one.id).collect();
        assert_eq!(ids, ["worst", "soon", "later"]);
    }
}
