use serde::{Deserialize, Serialize};

use crate::{DomainError, Scale, Sources};

const EARTH_KM: f64 = 6371.0;
const NAME_CHARS: usize = 60;

/// A point on the map.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub latitude: f64,
    pub longitude: f64,
}

impl Position {
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, DomainError> {
        let is_real = (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude);
        is_real
            .then_some(Self {
                latitude,
                longitude,
            })
            .ok_or(DomainError::NotOnTheMap)
    }

    /// About a kilometre off. This is all that a provider learns about where the home is.
    pub fn rounded(self) -> Self {
        let round = |value: f64| (value * 100.0).round() / 100.0;
        Self {
            latitude: round(self.latitude),
            longitude: round(self.longitude),
        }
    }

    /// The way to another point in kilometres, along the ground.
    pub fn distance_to(self, other: Self) -> f64 {
        let (here, there) = (self.latitude.to_radians(), other.latitude.to_radians());
        let up = (there - here) / 2.0;
        let along = (other.longitude - self.longitude).to_radians() / 2.0;
        let part = up.sin().powi(2) + here.cos() * there.cos() * along.sin().powi(2);
        2.0 * EARTH_KM * part.sqrt().min(1.0).asin()
    }
}

/// Somewhere a person can ask the weather for.
///
/// `country` has two letters. `county` is the code of a Polish county, which warnings go by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub name: String,
    pub detail: String,
    pub position: Position,
    #[serde(default)]
    pub elevation: Option<f64>,
    #[serde(default)]
    pub country: Option<String>,
    pub zone: String,
    #[serde(default)]
    pub county: Option<String>,
    #[serde(default)]
    pub locker: Option<String>,
}

impl Spot {
    /// Checks what came from outside.
    pub fn checked(mut self) -> Result<Self, DomainError> {
        Position::new(self.position.latitude, self.position.longitude)?;
        self.name = name(&self.name)?;
        jiff::tz::TimeZone::get(&self.zone).map_err(|_| DomainError::UnknownZone)?;
        Ok(self)
    }

    /// The steps that people there know the air by.
    pub fn scale(&self) -> Scale {
        if self.is_in("PL") {
            Scale::Polish
        } else {
            Scale::European
        }
    }

    pub fn is_in(&self, country: &str) -> bool {
        self.country.as_deref() == Some(country)
    }
}

fn name(text: &str) -> Result<String, DomainError> {
    let text = text.trim();
    let is_fine = !text.is_empty() && text.chars().count() <= NAME_CHARS;
    is_fine.then(|| text.to_owned()).ok_or(DomainError::BadName)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaceId(String);

impl PlaceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The first free one, so that a place never takes over the widgets of one that was removed
    /// while another still has its number.
    pub fn next<'a>(taken: impl Iterator<Item = &'a Self>) -> Self {
        let highest = taken
            .filter_map(|id| id.0.strip_prefix("place-")?.parse::<u32>().ok())
            .max();
        Self(format!("place-{}", highest.unwrap_or(0) + 1))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A place that a person added, with who tells what about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub id: PlaceId,
    pub spot: Spot,
    pub sources: Sources,
}

impl Place {
    pub fn rename(&mut self, to: &str) -> Result<(), DomainError> {
        self.spot.name = name(to)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64) -> Position {
        Position::new(latitude, longitude).expect("position")
    }

    #[test]
    fn the_way_between_two_cities() {
        let way = at(52.2297, 21.0118).distance_to(at(50.0614, 19.9366));
        assert!((way - 252.0).abs() < 2.0, "{way}");
        assert_eq!(at(1.0, 2.0).distance_to(at(1.0, 2.0)), 0.0);
    }

    #[test]
    fn a_position_is_blurred_before_it_is_sent() {
        assert_eq!(at(52.22977, 21.01178).rounded(), at(52.23, 21.01));
        assert_eq!(Position::new(91.0, 0.0), Err(DomainError::NotOnTheMap));
        assert!(Position::new(f64::NAN, 0.0).is_err());
    }

    #[test]
    fn a_spot_from_outside_is_checked() {
        let spot = Spot {
            name: "  Warszawa ".to_owned(),
            detail: String::new(),
            position: at(52.23, 21.01),
            elevation: None,
            country: Some("PL".to_owned()),
            zone: "Europe/Warsaw".to_owned(),
            county: None,
            locker: None,
        };
        assert_eq!(spot.clone().checked().expect("spot").name, "Warszawa");
        let nameless = Spot {
            name: " ".to_owned(),
            ..spot.clone()
        };
        assert_eq!(nameless.checked(), Err(DomainError::BadName));
        let timeless = Spot {
            zone: "Mars/Base".to_owned(),
            ..spot
        };
        assert_eq!(timeless.checked(), Err(DomainError::UnknownZone));
    }

    #[test]
    fn a_new_place_gets_a_number_of_its_own() {
        let taken = [PlaceId::new("place-1"), PlaceId::new("place-4")];
        assert_eq!(PlaceId::next(taken.iter()).as_str(), "place-5");
        assert_eq!(PlaceId::next([].iter()).as_str(), "place-1");
    }
}
