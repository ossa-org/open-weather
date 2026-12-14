use open_weather_app::WeatherError;
use open_weather_domain::{Air, Hour, Now, Position, Sky, Wind};
use serde::Deserialize;

use crate::{Addresses, Net};

#[derive(Deserialize)]
struct Weather {
    current: Option<Current>,
    hourly: Option<Hourly>,
}

#[derive(Deserialize)]
struct Current {
    time: i64,
    temperature_2m: Option<f64>,
    relative_humidity_2m: Option<f64>,
    pressure_msl: Option<f64>,
    wind_speed_10m: Option<f64>,
    wind_direction_10m: Option<f64>,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f64>>,
    precipitation: Vec<Option<f64>>,
    precipitation_probability: Vec<Option<f64>>,
    weather_code: Vec<Option<u8>>,
}

#[derive(Deserialize)]
struct AirNow {
    current: AirCurrent,
}

#[derive(Deserialize)]
struct AirCurrent {
    time: i64,
    pm2_5: Option<f64>,
    pm10: Option<f64>,
}

pub fn query(position: Position) -> Vec<(&'static str, String)> {
    let Position {
        latitude,
        longitude,
    } = position.rounded();
    vec![
        ("latitude", latitude.to_string()),
        ("longitude", longitude.to_string()),
        ("timeformat", "unixtime".to_owned()),
        ("timezone", "UTC".to_owned()),
    ]
}

pub async fn now(net: &Net, at: &Addresses, position: Position) -> Result<Now, WeatherError> {
    let mut query = query(position);
    let wanted =
        "temperature_2m,relative_humidity_2m,pressure_msl,wind_speed_10m,wind_direction_10m";
    query.push(("current", wanted.to_owned()));
    let address = format!("{}/v1/forecast", at.open_meteo);
    let answer: Weather = net.need(&address, &query).await?;
    let current = answer.current.ok_or(WeatherError::NoData)?;
    Ok(Now {
        at: current.time,
        temperature: current.temperature_2m.ok_or(WeatherError::NoData)?,
        humidity: current.relative_humidity_2m,
        pressure: current.pressure_msl,
        wind: current.wind_speed_10m.map(|speed| Wind {
            speed,
            from: current.wind_direction_10m,
        }),
    })
}

pub async fn forecast(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Hour>, WeatherError> {
    let mut query = query(position);
    let wanted = "temperature_2m,precipitation,precipitation_probability,weather_code";
    query.push(("hourly", wanted.to_owned()));
    query.push(("forecast_days", "7".to_owned()));
    let address = format!("{}/v1/forecast", at.open_meteo);
    let answer: Weather = net.need(&address, &query).await?;
    let hourly = answer.hourly.ok_or(WeatherError::NoData)?;
    let hours = hourly.time.iter().enumerate().filter_map(|(index, time)| {
        let of = |values: &[Option<f64>]| values.get(index).copied().flatten();
        let code = hourly.weather_code.get(index).copied().flatten();
        Some(Hour {
            at: *time,
            hours: 1,
            temperature: of(&hourly.temperature_2m)?,
            low: None,
            high: None,
            rain: of(&hourly.precipitation).unwrap_or(0.0),
            chance: of(&hourly.precipitation_probability),
            sky: code.map_or(Sky::Cloudy, Sky::of_wmo),
        })
    });
    let hours: Vec<_> = hours.collect();
    if hours.is_empty() {
        return Err(WeatherError::NoData);
    }
    Ok(hours)
}

/// When the model behind it stands still, everything is zero. Air without any dust does not exist,
/// so that counts as no answer.
pub async fn air(net: &Net, at: &Addresses, position: Position) -> Result<Air, WeatherError> {
    let mut query = query(position);
    query.push(("current", "pm2_5,pm10".to_owned()));
    let address = format!("{}/v1/air-quality", at.open_meteo_air);
    let AirNow { current } = net.need(&address, &query).await?;
    let dust = |value: Option<f64>| value.filter(|value| *value > 0.0);
    let (pm25, pm10) = (dust(current.pm2_5), dust(current.pm10));
    if pm25.is_none() && pm10.is_none() {
        return Err(WeatherError::NoData);
    }
    Ok(Air {
        at: current.time,
        pm25,
        pm10,
        index: None,
    })
}
