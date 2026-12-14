use std::collections::BTreeMap;

use crate::{DomainError, Spot};

const POLAND: &[&str] = &["PL"];
const CANADA: &[&str] = &["CA"];
const GERMANY: &[&str] = &["DE"];
const NORWAY: &[&str] = &["NO", "SJ"];
const UNITED_STATES: &[&str] = &["US", "PR", "VI", "GU", "AS", "MP"];

/// A kind of information. A person chooses who gives it, each on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    Now,
    Forecast,
    Air,
    Warnings,
}

impl Subject {
    pub const ALL: [Self; 4] = [Self::Now, Self::Forecast, Self::Air, Self::Warnings];

    pub fn name(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Forecast => "forecast",
            Self::Air => "air",
            Self::Warnings => "warnings",
        }
    }

    pub fn parse(name: &str) -> Result<Self, DomainError> {
        let found = Self::ALL.into_iter().find(|one| one.name() == name);
        found.ok_or(DomainError::UnknownSubject)
    }
}

/// Who gives information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provider {
    Home,
    Imgw,
    Gios,
    InPost,
    SensorCommunity,
    OpenMeteo,
    MetNorway,
    Nws,
    Canada,
    Dwd,
}

impl Provider {
    pub const ALL: [Self; 10] = [
        Self::Home,
        Self::Imgw,
        Self::Gios,
        Self::InPost,
        Self::SensorCommunity,
        Self::OpenMeteo,
        Self::MetNorway,
        Self::Nws,
        Self::Canada,
        Self::Dwd,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Imgw => "imgw",
            Self::Gios => "gios",
            Self::InPost => "inpost",
            Self::SensorCommunity => "sensor-community",
            Self::OpenMeteo => "open-meteo",
            Self::MetNorway => "met-norway",
            Self::Nws => "nws",
            Self::Canada => "canada",
            Self::Dwd => "dwd",
        }
    }

    pub fn parse(name: &str) -> Result<Self, DomainError> {
        let found = Self::ALL.into_iter().find(|one| one.name() == name);
        found.ok_or(DomainError::UnknownProvider)
    }

    /// The name people know it by.
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Own sensor",
            Self::Imgw => "IMGW",
            Self::Gios => "GIOŚ",
            Self::InPost => "InPost",
            Self::SensorCommunity => "Sensor.Community",
            Self::OpenMeteo => "Open-Meteo",
            Self::MetNorway => "MET Norway",
            Self::Nws => "NWS",
            Self::Canada => "Environment Canada",
            Self::Dwd => "DWD",
        }
    }

    pub fn gives(self, subject: Subject) -> bool {
        match subject {
            Subject::Now => matches!(
                self,
                Self::Home
                    | Self::Imgw
                    | Self::InPost
                    | Self::SensorCommunity
                    | Self::OpenMeteo
                    | Self::MetNorway
            ),
            Subject::Forecast => matches!(self, Self::OpenMeteo | Self::MetNorway),
            Subject::Air => matches!(
                self,
                Self::Gios | Self::InPost | Self::SensorCommunity | Self::OpenMeteo
            ),
            Subject::Warnings => matches!(
                self,
                Self::Imgw | Self::MetNorway | Self::Nws | Self::Canada | Self::Dwd
            ),
        }
    }

    /// Whether it tells this about this part of the world.
    pub fn covers(self, subject: Subject, spot: &Spot) -> bool {
        let countries = match self {
            Self::Imgw | Self::Gios | Self::InPost => POLAND,
            Self::Nws => UNITED_STATES,
            Self::Canada => CANADA,
            Self::Dwd => GERMANY,
            Self::MetNorway if subject == Subject::Warnings => NORWAY,
            Self::Home | Self::SensorCommunity | Self::OpenMeteo | Self::MetNorway => {
                return self.gives(subject);
            }
        };
        self.gives(subject) && countries.iter().any(|country| spot.is_in(country))
    }

    /// Worked out by a computer for the place, and not measured anywhere.
    pub fn is_model(self, subject: Subject) -> bool {
        subject != Subject::Warnings && matches!(self, Self::OpenMeteo | Self::MetNorway)
    }
}

/// Where something is measured. `distance` is in kilometres from the place.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub distance: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub provider: Provider,
    pub station: Option<Station>,
}

/// Something a provider has for a place.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub subject: Subject,
    pub source: Source,
}

/// Who gives what for one place. What nobody gives is missing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sources(BTreeMap<Subject, Source>);

impl Sources {
    pub fn of(&self, subject: Subject) -> Option<&Source> {
        self.0.get(&subject)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Subject, &Source)> {
        self.0.iter().map(|(subject, source)| (*subject, source))
    }

    pub fn choose(&mut self, subject: Subject, source: Source) -> Result<(), DomainError> {
        if !source.provider.gives(subject) {
            return Err(DomainError::NotGiven);
        }
        self.0.insert(subject, source);
        Ok(())
    }

    pub fn leave_out(&mut self, subject: Subject) {
        self.0.remove(&subject);
    }
}

/// The best of what there is, until a person chooses another.
///
/// A measurement nearby comes before a model, and a national station before a sensor on
/// somebody's wall. The numbers are how far, in kilometres, a station still speaks for the place.
pub fn suggest(offers: &[Offer]) -> Sources {
    let mut sources = Sources::default();
    for subject in Subject::ALL {
        let order: &[(Provider, f64)] = match subject {
            Subject::Now => &[
                (Provider::Imgw, 40.0),
                (Provider::OpenMeteo, f64::MAX),
                (Provider::MetNorway, f64::MAX),
            ],
            Subject::Forecast => &[
                (Provider::OpenMeteo, f64::MAX),
                (Provider::MetNorway, f64::MAX),
            ],
            Subject::Air => &[
                (Provider::Gios, 15.0),
                (Provider::InPost, 5.0),
                (Provider::SensorCommunity, 5.0),
                (Provider::OpenMeteo, f64::MAX),
            ],
            Subject::Warnings => &[
                (Provider::Imgw, f64::MAX),
                (Provider::Nws, f64::MAX),
                (Provider::Canada, f64::MAX),
                (Provider::Dwd, f64::MAX),
                (Provider::MetNorway, f64::MAX),
            ],
        };
        let best = order.iter().find_map(|(provider, reach)| {
            offers.iter().find(|offer| {
                let station = offer.source.station.as_ref();
                let distance = station.and_then(|station| station.distance);
                offer.subject == subject
                    && offer.source.provider == *provider
                    && distance.unwrap_or(0.0) <= *reach
            })
        });
        if let Some(offer) = best {
            sources.0.insert(subject, offer.source.clone());
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(subject: Subject, provider: Provider, distance: Option<f64>) -> Offer {
        let station = distance.map(|distance| Station {
            id: "1".to_owned(),
            name: "Station".to_owned(),
            distance: Some(distance),
        });
        Offer {
            subject,
            source: Source { provider, station },
        }
    }

    fn air_of(offers: &[Offer]) -> Option<Provider> {
        suggest(offers)
            .of(Subject::Air)
            .map(|source| source.provider)
    }

    #[test]
    fn a_station_nearby_comes_before_a_model() {
        let model = offer(Subject::Air, Provider::OpenMeteo, None);
        let near = offer(Subject::Air, Provider::Gios, Some(6.0));
        let far = offer(Subject::Air, Provider::Gios, Some(60.0));
        let locker = offer(Subject::Air, Provider::InPost, Some(1.0));
        assert_eq!(
            air_of(&[model.clone(), locker.clone(), near]),
            Some(Provider::Gios)
        );
        assert_eq!(
            air_of(&[model.clone(), far.clone(), locker]),
            Some(Provider::InPost)
        );
        assert_eq!(air_of(&[model, far.clone()]), Some(Provider::OpenMeteo));
        assert_eq!(air_of(&[far]), None);
    }

    #[test]
    fn a_provider_is_chosen_only_for_what_it_has() {
        let mut sources = Sources::default();
        let gios = offer(Subject::Air, Provider::Gios, None).source;
        assert_eq!(
            sources.choose(Subject::Forecast, gios.clone()),
            Err(DomainError::NotGiven)
        );
        sources.choose(Subject::Air, gios).expect("choose");
        assert_eq!(sources.iter().count(), 1);
        sources.leave_out(Subject::Air);
        assert_eq!(sources, Sources::default());
    }

    #[test]
    fn names_are_read_back() {
        for provider in Provider::ALL {
            assert_eq!(Provider::parse(provider.name()), Ok(provider));
            assert!(!provider.title().is_empty());
            assert!(Subject::ALL.iter().any(|one| provider.gives(*one)));
        }
        for subject in Subject::ALL {
            assert_eq!(Subject::parse(subject.name()), Ok(subject));
        }
        assert!(Provider::parse("crystal-ball").is_err());
        assert!(Subject::parse("horoscope").is_err());
    }
}
