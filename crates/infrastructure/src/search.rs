use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use open_weather_app::WeatherError;
use open_weather_domain::{Position, Spot};
use serde::Deserialize;

use crate::{Addresses, Net, counties, inpost};

const MOST: usize = 8;
const POLAND: &str = "PL";
const POLISH: &str = "pl";
const SAME_TOWN_KM: f64 = 60.0;

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    results: Vec<Town>,
}

#[derive(Deserialize)]
struct Town {
    id: u64,
    name: String,
    latitude: f64,
    longitude: f64,
    elevation: Option<f64>,
    country_code: Option<String>,
    country: Option<String>,
    admin1: Option<String>,
    admin2: Option<String>,
    timezone: Option<String>,
    population: Option<u64>,
}

impl Town {
    fn position(&self) -> Position {
        Position {
            latitude: self.latitude,
            longitude: self.longitude,
        }
    }

    /// Works for Polish names only, so the town has to be asked for in Polish.
    fn county(&self) -> Option<String> {
        let code = counties::code(self.admin1.as_ref()?, self.admin2.as_ref()?)?;
        Some(code.to_owned())
    }

    fn spot(self, county: Option<String>) -> Spot {
        let position = self.position();
        let is_polish = self.country_code.as_deref() == Some(POLAND);
        let country = self.country.filter(|_| !is_polish);
        let around = [self.admin2, self.admin1, country].into_iter().flatten();
        let mut detail: Vec<String> = Vec::new();
        for name in around {
            if name != self.name && !detail.contains(&name) {
                detail.push(name);
            }
        }
        Spot {
            name: self.name,
            detail: detail.join(", "),
            position,
            elevation: self.elevation,
            country: self.country_code,
            zone: self.timezone.unwrap_or_else(|| "UTC".to_owned()),
            county,
            locker: None,
        }
    }
}

async fn towns(
    net: &Net,
    at: &Addresses,
    words: &str,
    language: &str,
) -> Result<Vec<Town>, WeatherError> {
    let address = format!("{}/v1/search", at.open_meteo_places);
    let query = [
        ("name", words.to_owned()),
        ("count", MOST.to_string()),
        ("language", language.to_owned()),
    ];
    let found: Option<Found> = net.get(&address, &query).await?;
    Ok(found.map(|found| found.results).unwrap_or_default())
}

/// Towns with this name, the largest first. The code of a locker finds the locker.
///
/// A town is known by its name in one language at a time. Asked in English, `Warszawa` is a street
/// in Ohio, so the Polish names are always looked at too.
pub async fn find(
    net: &Net,
    at: &Addresses,
    words: &str,
    language: &str,
) -> Result<Vec<Spot>, WeatherError> {
    if inpost::is_code(words)
        && let Some(locker) = inpost::locker(net, at, words).await?
    {
        return Ok(vec![beside(net, at, &locker).await?]);
    }
    let (shown, polish) = if language == POLISH {
        (Vec::new(), towns(net, at, words, POLISH).await?)
    } else {
        let (shown, polish) = futures::join!(
            towns(net, at, words, language),
            towns(net, at, words, POLISH)
        );
        (shown?, polish?)
    };
    let counties: BTreeMap<_, _> = polish
        .iter()
        .filter_map(|town| Some((town.id, town.county()?)))
        .collect();
    let mut seen = BTreeSet::new();
    let mut all: Vec<_> = shown
        .into_iter()
        .chain(polish)
        .filter(|town| seen.insert(town.id))
        .collect();
    all.sort_by_key(|town| Reverse(town.population));
    all.truncate(MOST);
    let spots = all.into_iter().map(|town| {
        let county = counties.get(&town.id).cloned();
        town.spot(county)
    });
    Ok(spots.collect())
}

/// The place of a locker. Its town tells the county and how high it is.
async fn beside(net: &Net, at: &Addresses, locker: &inpost::Locker) -> Result<Spot, WeatherError> {
    let city = locker.address_details.city.clone().unwrap_or_default();
    let position = locker.position();
    let near = |town: &Town| position.distance_to(town.position());
    let town = towns(net, at, &city, POLISH)
        .await?
        .into_iter()
        .filter(|town| near(town) <= SAME_TOWN_KM)
        .min_by(|one, other| near(one).total_cmp(&near(other)));
    let name = if city.is_empty() {
        locker.name.clone()
    } else {
        city
    };
    Ok(Spot {
        name,
        detail: format!("{}, {}", locker.street(), locker.name),
        position,
        elevation: town.as_ref().and_then(|town| town.elevation),
        country: Some(POLAND.to_owned()),
        zone: "Europe/Warsaw".to_owned(),
        county: town.as_ref().and_then(Town::county),
        locker: locker.has_sensor().then(|| locker.name.clone()),
    })
}
