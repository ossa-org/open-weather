use jiff::tz::TimeZone;
use open_weather_app::WeatherError;
use open_weather_domain::{Air, Now, Position, Station, Subject};
use serde::Deserialize;
use serde_json::Value;

use crate::net::seconds;
use crate::{Addresses, Net};

const REACH_KM: u32 = 5;
const VOICES: usize = 5;
const AROUND: &str = "around";
const PASCALS: f64 = 100.0;

#[derive(Deserialize)]
struct Report {
    timestamp: String,
    location: Location,
    sensordatavalues: Vec<Measured>,
}

#[derive(Deserialize)]
struct Location {
    latitude: String,
    longitude: String,
    #[serde(default)]
    indoor: u8,
}

#[derive(Deserialize)]
struct Measured {
    value_type: String,
    value: Value,
}

/// What the sensors around measured, the nearest first. Those inside a home are left out.
struct Around(Vec<(f64, i64, Report)>);

impl Around {
    async fn ask(net: &Net, at: &Addresses, position: Position) -> Result<Self, WeatherError> {
        let Position {
            latitude,
            longitude,
        } = position.rounded();
        let address = format!(
            "{}/airrohr/v1/filter/area={latitude},{longitude},{REACH_KM}",
            at.sensor_community
        );
        let reports: Option<Vec<Report>> = net.get(&address, &[]).await?;
        let mut around: Vec<_> = reports
            .unwrap_or_default()
            .into_iter()
            .filter(|report| report.location.indoor == 0)
            .filter_map(|report| {
                let place = &report.location;
                let there =
                    Position::new(place.latitude.parse().ok()?, place.longitude.parse().ok()?);
                let time = seconds(&report.timestamp, &TimeZone::UTC)?;
                Some((position.distance_to(there.ok()?), time, report))
            })
            .collect();
        around.sort_by(|one, other| one.0.total_cmp(&other.0));
        Ok(Self(around))
    }

    /// The middle one of the nearest few. One broken sensor on a wall cannot move it, and broken
    /// ones are common: many show a humidity of 1 or 100 for years.
    fn middle(&self, kind: &str, likely: std::ops::Range<f64>) -> Option<(f64, i64, f64)> {
        let mut heard: Vec<_> = self
            .0
            .iter()
            .filter_map(|(distance, time, report)| {
                let mut values = report.sensordatavalues.iter();
                let value = &values.find(|one| one.value_type == kind)?.value;
                let value = value
                    .as_f64()
                    .or_else(|| value.as_str()?.parse::<f64>().ok())?;
                likely.contains(&value).then_some((*distance, *time, value))
            })
            .take(VOICES)
            .collect();
        let nearest = heard.first()?.0;
        let newest = heard.iter().map(|(_, time, _)| *time).max()?;
        heard.sort_by(|one, other| one.2.total_cmp(&other.2));
        Some((nearest, newest, heard[(heard.len() - 1) / 2].2))
    }

    fn fine(&self) -> Option<(f64, i64, f64)> {
        self.middle("P2", 0.1..900.0)
    }

    fn temperature(&self) -> Option<(f64, i64, f64)> {
        self.middle("temperature", -45.0..50.0)
    }
}

/// What there is around, with how far the nearest sensor is.
pub async fn offers(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<(Subject, Station)>, WeatherError> {
    let around = Around::ask(net, at, position).await?;
    let station = |distance: f64| Station {
        id: AROUND.to_owned(),
        name: String::new(),
        distance: Some(distance),
    };
    let now = around.temperature();
    let air = around.fine();
    let found = [
        now.map(|(distance, ..)| (Subject::Now, station(distance))),
        air.map(|(distance, ..)| (Subject::Air, station(distance))),
    ];
    Ok(found.into_iter().flatten().collect())
}

pub async fn now(net: &Net, at: &Addresses, position: Position) -> Result<Now, WeatherError> {
    let around = Around::ask(net, at, position).await?;
    let (_, time, temperature) = around.temperature().ok_or(WeatherError::NoData)?;
    let pressure = around.middle("pressure_at_sealevel", 90_000.0..110_000.0);
    Ok(Now {
        at: time,
        temperature,
        humidity: around
            .middle("humidity", 2.0..99.9)
            .map(|(_, _, value)| value),
        pressure: pressure.map(|(_, _, value)| value / PASCALS),
        wind: None,
    })
}

pub async fn air(net: &Net, at: &Addresses, position: Position) -> Result<Air, WeatherError> {
    let around = Around::ask(net, at, position).await?;
    let (_, time, pm25) = around.fine().ok_or(WeatherError::NoData)?;
    let coarse = around.middle("P1", 0.1..1900.0);
    Ok(Air {
        at: time,
        pm25: Some(pm25),
        pm10: coarse.map(|(_, _, value)| value),
        index: None,
    })
}
