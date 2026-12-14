use open_weather_app::WeatherError;
use open_weather_domain::{Air, Level, Position, Station};
use serde::Deserialize;

use crate::net::{is_recent, seconds, warsaw};
use crate::{Addresses, Net};

const FINE: &str = "PM2.5";
const COARSE: &str = "PM10";
const REACH_KM: f64 = 60.0;
const TRIED: usize = 3;
const HOURS_FRESH: i64 = 6;

#[derive(Deserialize)]
struct Stations {
    #[serde(rename = "Lista stacji pomiarowych")]
    all: Vec<One>,
}

#[derive(Deserialize)]
struct One {
    #[serde(rename = "Identyfikator stacji")]
    id: u64,
    #[serde(rename = "Nazwa stacji")]
    name: String,
    #[serde(rename = "WGS84 φ N")]
    latitude: String,
    #[serde(rename = "WGS84 λ E")]
    longitude: String,
}

#[derive(Deserialize)]
struct Sensors {
    #[serde(rename = "Lista stanowisk pomiarowych dla podanej stacji")]
    all: Vec<Sensor>,
}

#[derive(Deserialize)]
struct Sensor {
    #[serde(rename = "Identyfikator stanowiska")]
    id: u64,
    #[serde(rename = "Wskaźnik - kod")]
    code: String,
}

#[derive(Deserialize)]
struct Measured {
    #[serde(rename = "Lista danych pomiarowych")]
    all: Vec<Value>,
}

#[derive(Deserialize)]
struct Value {
    #[serde(rename = "Data")]
    time: String,
    #[serde(rename = "Wartość")]
    value: Option<f64>,
}

#[derive(Deserialize)]
struct Index {
    #[serde(rename = "AqIndex")]
    index: IndexValue,
}

#[derive(Deserialize)]
struct IndexValue {
    #[serde(rename = "Wartość indeksu")]
    value: Option<u64>,
}

/// The closest station that measures dust. Many measure only gases, and only the finest dust makes
/// a station as good as the next one.
pub async fn nearest(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Option<Station>, WeatherError> {
    let address = format!("{}/pjp-api/v1/rest/station/findAll", at.gios);
    let Stations { all } = net.need(&address, &[("size", "500".to_owned())]).await?;
    let mut stations: Vec<_> = all
        .into_iter()
        .filter_map(|one| {
            let there = Position::new(one.latitude.parse().ok()?, one.longitude.parse().ok()?);
            let distance = position.distance_to(there.ok()?);
            (distance <= REACH_KM).then(|| Station {
                id: one.id.to_string(),
                name: one.name,
                distance: Some(distance),
            })
        })
        .collect();
    stations.sort_by(|one, other| one.distance.partial_cmp(&other.distance).expect("numbers"));
    let mut second_best = None;
    for station in stations.into_iter().take(TRIED) {
        let sensors = sensors(net, at, &station.id).await?;
        let has = |code: &str| sensors.iter().any(|sensor| sensor.code == code);
        if has(FINE) {
            return Ok(Some(station));
        }
        if has(COARSE) {
            second_best = second_best.or(Some(station));
        }
    }
    Ok(second_best)
}

async fn sensors(net: &Net, at: &Addresses, station: &str) -> Result<Vec<Sensor>, WeatherError> {
    let address = format!("{}/pjp-api/v1/rest/station/sensors/{station}", at.gios);
    let sensors: Option<Sensors> = net.get(&address, &[]).await?;
    Ok(sensors.map(|sensors| sensors.all).unwrap_or_default())
}

pub async fn air(net: &Net, at: &Addresses, station: &str) -> Result<Air, WeatherError> {
    let sensors = sensors(net, at, station).await?;
    let dust = async |code: &str| match sensors.iter().find(|sensor| sensor.code == code) {
        Some(sensor) => last(net, at, sensor.id).await,
        None => Ok(None),
    };
    let address = format!("{}/pjp-api/v1/rest/aqindex/getIndex/{station}", at.gios);
    let (fine, coarse, index) =
        futures::join!(dust(FINE), dust(COARSE), net.get::<Index>(&address, &[]));
    let (fine, coarse) = (fine?, coarse?);
    let index = index.ok().flatten().and_then(|index| index.index.value);
    let times = [fine, coarse].into_iter().flatten().map(|(time, _)| time);
    Ok(Air {
        at: times.max().ok_or(WeatherError::NoData)?,
        pm25: fine.map(|(_, value)| value),
        pm10: coarse.map(|(_, value)| value),
        index: index.and_then(Level::of_number),
    })
}

/// The last hour that has a value. The newest one is often still empty.
async fn last(net: &Net, at: &Addresses, sensor: u64) -> Result<Option<(i64, f64)>, WeatherError> {
    let address = format!("{}/pjp-api/v1/rest/data/getData/{sensor}", at.gios);
    let query = [("size", HOURS_FRESH.to_string())];
    let measured: Option<Measured> = net.get(&address, &query).await?;
    let zone = warsaw();
    let values = measured.map(|measured| measured.all).unwrap_or_default();
    let known = values
        .iter()
        .filter_map(|one| Some((seconds(&one.time, &zone)?, one.value?)));
    let newest = known.max_by_key(|(time, _)| *time);
    Ok(newest.filter(|(time, _)| is_recent(*time, HOURS_FRESH)))
}
