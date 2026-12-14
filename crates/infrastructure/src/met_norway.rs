use jiff::Timestamp;
use open_weather_app::WeatherError;
use open_weather_domain::{Hour, Now, Position, Sky, Wind};
use serde::Deserialize;

use crate::{Addresses, Net};

const KMH_IN_MS: f64 = 3.6;

#[derive(Deserialize)]
struct Answer {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    timeseries: Vec<Moment>,
}

#[derive(Deserialize)]
struct Moment {
    time: Timestamp,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    instant: Instant,
    next_1_hours: Option<Next>,
    next_6_hours: Option<Next>,
}

#[derive(Deserialize)]
struct Instant {
    details: Details,
}

#[derive(Deserialize)]
struct Details {
    air_temperature: Option<f64>,
    relative_humidity: Option<f64>,
    air_pressure_at_sea_level: Option<f64>,
    wind_speed: Option<f64>,
    wind_from_direction: Option<f64>,
}

#[derive(Deserialize)]
struct Next {
    summary: Summary,
    #[serde(default)]
    details: NextDetails,
}

#[derive(Deserialize)]
struct Summary {
    symbol_code: String,
}

#[derive(Default, Deserialize)]
struct NextDetails {
    air_temperature_min: Option<f64>,
    air_temperature_max: Option<f64>,
    precipitation_amount: Option<f64>,
    probability_of_precipitation: Option<f64>,
}

async fn ask(net: &Net, at: &Addresses, position: Position) -> Result<Vec<Moment>, WeatherError> {
    let Position {
        latitude,
        longitude,
    } = position.rounded();
    let query = [
        ("lat", latitude.to_string()),
        ("lon", longitude.to_string()),
    ];
    let address = format!("{}/weatherapi/locationforecast/2.0/complete", at.met_norway);
    let answer: Answer = net.need(&address, &query).await?;
    Ok(answer.properties.timeseries)
}

/// The moment of the forecast that is the closest to now.
pub async fn now(net: &Net, at: &Addresses, position: Position) -> Result<Now, WeatherError> {
    let moments = ask(net, at, position).await?;
    let now = Timestamp::now().as_second();
    let closest = moments
        .iter()
        .min_by_key(|moment| (moment.time.as_second() - now).abs());
    let details = &closest.ok_or(WeatherError::NoData)?.data.instant.details;
    Ok(Now {
        at: now,
        temperature: details.air_temperature.ok_or(WeatherError::NoData)?,
        humidity: details.relative_humidity,
        pressure: details.air_pressure_at_sea_level,
        wind: details.wind_speed.map(|speed| Wind {
            speed: speed * KMH_IN_MS,
            from: details.wind_from_direction,
        }),
    })
}

pub async fn forecast(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Hour>, WeatherError> {
    let moments = ask(net, at, position).await?;
    let hours: Vec<_> = moments.iter().filter_map(hour).collect();
    if hours.is_empty() {
        return Err(WeatherError::NoData);
    }
    Ok(hours)
}

/// The near future comes by the hour and the rest in parts of six.
fn hour(moment: &Moment) -> Option<Hour> {
    let (hours, next) = match (&moment.data.next_1_hours, &moment.data.next_6_hours) {
        (Some(next), _) => (1, next),
        (None, Some(next)) => (6, next),
        (None, None) => return None,
    };
    let is_long = hours > 1;
    let details = &next.details;
    Some(Hour {
        at: moment.time.as_second(),
        hours,
        temperature: moment.data.instant.details.air_temperature?,
        low: details.air_temperature_min.filter(|_| is_long),
        high: details.air_temperature_max.filter(|_| is_long),
        rain: details.precipitation_amount.unwrap_or(0.0),
        chance: details.probability_of_precipitation,
        sky: sky(&next.summary.symbol_code),
    })
}

/// A symbol is a name such as `lightrainshowers_day`.
fn sky(symbol: &str) -> Sky {
    let has = |part: &str| symbol.contains(part);
    if has("thunder") {
        Sky::Thunder
    } else if has("sleet") {
        Sky::Sleet
    } else if has("snow") {
        Sky::Snow
    } else if has("lightrain") {
        Sky::Drizzle
    } else if has("rain") {
        Sky::Rain
    } else if has("fog") {
        Sky::Fog
    } else if has("clearsky") {
        Sky::Clear
    } else if has("fair") || has("partlycloudy") {
        Sky::Fair
    } else {
        Sky::Cloudy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_becomes_a_sky() {
        for (symbol, expected) in [
            ("clearsky_night", Sky::Clear),
            ("fair_day", Sky::Fair),
            ("partlycloudy_night", Sky::Fair),
            ("cloudy", Sky::Cloudy),
            ("fog", Sky::Fog),
            ("lightrainshowers_day", Sky::Drizzle),
            ("heavyrain", Sky::Rain),
            ("lightsleet", Sky::Sleet),
            ("heavysnowshowers_day", Sky::Snow),
            ("rainandthunder", Sky::Thunder),
        ] {
            assert_eq!(sky(symbol), expected, "{symbol}");
        }
    }
}
