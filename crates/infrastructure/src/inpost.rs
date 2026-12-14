use jiff::Timestamp;
use open_weather_app::WeatherError;
use open_weather_domain::{Air, Now, Position, Spot, Station};
use serde::Deserialize;

use crate::{Addresses, Net};

const REACH_M: u32 = 20_000;
const MOST_ASKED: u32 = 500;
const MOST_SHOWN: usize = 30;
const FIELDS: &str = "name,location,address,address_details,air_index_level";
const SCALE_HEIGHT_M: f64 = 29.27;
const KELVIN: f64 = 273.15;

#[derive(Deserialize)]
struct Points {
    items: Vec<Locker>,
}

#[derive(Deserialize)]
pub struct Locker {
    pub name: String,
    location: Location,
    address: Address,
    #[serde(default)]
    pub address_details: Details,
    air_index_level: Option<String>,
}

#[derive(Deserialize)]
struct Location {
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct Address {
    line1: Option<String>,
    line2: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Details {
    pub city: Option<String>,
}

impl Locker {
    pub fn position(&self) -> Position {
        Position {
            latitude: self.location.latitude,
            longitude: self.location.longitude,
        }
    }

    pub fn has_sensor(&self) -> bool {
        self.air_index_level.is_some()
    }

    pub fn street(&self) -> String {
        let line = self.address.line1.as_ref().or(self.address.line2.as_ref());
        line.unwrap_or(&self.name).clone()
    }

    fn station(self, around: Position) -> Station {
        Station {
            distance: Some(around.distance_to(self.position())),
            name: self.street(),
            id: self.name,
        }
    }

    fn fits(&self, words: &str) -> bool {
        let lines = [&self.address.line1, &self.address.line2];
        let said = lines.into_iter().flatten().chain([&self.name]);
        let said = said.map(|line| line.to_lowercase()).collect::<String>();
        words
            .to_lowercase()
            .split_whitespace()
            .all(|word| said.contains(word))
    }
}

/// Whether it has the form of a code, such as `WAW44BAPP`.
pub fn is_code(words: &str) -> bool {
    let letters = words.chars().take_while(char::is_ascii_alphabetic).count();
    (3..=4).contains(&letters)
        && words.len() <= 12
        && words[letters..].starts_with(|next: char| next.is_ascii_digit())
        && words.chars().all(|one| one.is_ascii_alphanumeric())
}

pub async fn locker(net: &Net, at: &Addresses, code: &str) -> Result<Option<Locker>, WeatherError> {
    let address = format!("{}/v1/points/{}", at.inpost, code.to_uppercase());
    let query = [("fields", FIELDS.to_owned())];
    net.get(&address, &query).await
}

/// Lockers with a sensor, the nearest first. Only one in fifteen has it, so many are looked at.
pub async fn lockers(
    net: &Net,
    at: &Addresses,
    around: Position,
    words: &str,
) -> Result<Vec<Station>, WeatherError> {
    if is_code(words)
        && let Some(locker) = locker(net, at, words).await?
    {
        let with_sensor = Some(locker).filter(Locker::has_sensor);
        return Ok(with_sensor
            .map(|locker| locker.station(around))
            .into_iter()
            .collect());
    }
    let Position {
        latitude,
        longitude,
    } = around.rounded();
    let query = [
        ("relative_point", format!("{latitude},{longitude}")),
        ("max_distance", REACH_M.to_string()),
        ("limit", MOST_ASKED.to_string()),
        ("type", "parcel_locker".to_owned()),
        ("fields", FIELDS.to_owned()),
    ];
    let address = format!("{}/v1/points", at.inpost);
    let points: Option<Points> = net.get(&address, &query).await?;
    let mut stations: Vec<_> = points
        .map(|points| points.items)
        .unwrap_or_default()
        .into_iter()
        .filter(|locker| locker.has_sensor() && locker.fits(words))
        .map(|locker| locker.station(around))
        .collect();
    stations.sort_by(|one, other| one.distance.partial_cmp(&other.distance).expect("numbers"));
    stations.truncate(MOST_SHOWN);
    Ok(stations)
}

#[derive(Deserialize)]
struct Sensors {
    current: Current,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Current {
    till_date_time: Timestamp,
    values: Vec<Value>,
}

#[derive(Deserialize)]
struct Value {
    name: String,
    value: Option<f64>,
}

impl Current {
    fn of(&self, name: &str) -> Option<f64> {
        self.values.iter().find(|one| one.name == name)?.value
    }
}

async fn read(net: &Net, at: &Addresses, locker: &str) -> Result<Current, WeatherError> {
    let address = format!("{}/v1/points/{locker}/air-sensors", at.inpost);
    let sensors: Sensors = net.need(&address, &[]).await?;
    let is_recent = crate::net::is_recent(sensors.current.till_date_time.as_second(), 6);
    is_recent
        .then_some(sensors.current)
        .ok_or(WeatherError::NoData)
}

pub async fn now(
    net: &Net,
    at: &Addresses,
    spot: &Spot,
    locker: &str,
) -> Result<Now, WeatherError> {
    let current = read(net, at, locker).await?;
    let temperature = current.of("TEMPERATURE").ok_or(WeatherError::NoData)?;
    let pressure = current.of("PRESSURE");
    Ok(Now {
        at: current.till_date_time.as_second(),
        temperature,
        humidity: current.of("HUMIDITY"),
        pressure: pressure
            .map(|pressure| at_sea_level(pressure, temperature, spot.elevation.unwrap_or(0.0))),
        wind: None,
    })
}

pub async fn air(net: &Net, at: &Addresses, locker: &str) -> Result<Air, WeatherError> {
    let current = read(net, at, locker).await?;
    let (pm25, pm10) = (current.of("PM25"), current.of("PM10"));
    if pm25.is_none() && pm10.is_none() {
        return Err(WeatherError::NoData);
    }
    Ok(Air {
        at: current.till_date_time.as_second(),
        pm25,
        pm10,
        index: None,
    })
}

/// A locker tells the pressure where it stands. Forecasts and other stations bring theirs down to
/// the level of the sea, so that a hill does not look like bad weather.
fn at_sea_level(pressure: f64, temperature: f64, elevation: f64) -> f64 {
    pressure * (elevation / (SCALE_HEIGHT_M * (temperature + KELVIN))).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_told_from_the_name_of_a_town() {
        for code in ["WAW44BAPP", "waw804m", "KRA01A"] {
            assert!(is_code(code), "{code}");
        }
        for words in ["Warszawa", "00-530", "Łódź1", "W1", "Nowy Sącz 12", ""] {
            assert!(!is_code(words), "{words}");
        }
    }

    #[test]
    fn pressure_is_brought_down_to_the_sea() {
        let pressure = at_sea_level(1007.8, 0.8, 113.0);
        assert!((pressure - 1022.1).abs() < 0.5, "{pressure}");
        assert_eq!(at_sea_level(1000.0, 10.0, 0.0), 1000.0);
    }
}
