use std::time::Duration;

use futures::StreamExt;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use open_weather_app::WeatherError;
use reqwest::StatusCode;
use serde::de::DeserializeOwned;

const PATIENCE: Duration = Duration::from_secs(15);
const MOST_BYTES: usize = 8 * 1024 * 1024;

/// Who asks. Providers want to know it, and how to reach the people behind it.
const NAME: &str = concat!(
    "OpenWeather/",
    env!("CARGO_PKG_VERSION"),
    " github.com/ossa-org/open-weather"
);

/// Asks for JSON over HTTPS. No cookie, no key and nothing about the home goes with it.
#[derive(Debug, Clone)]
pub struct Net(reqwest::Client);

impl Net {
    pub fn new() -> Result<Self, reqwest::Error> {
        install_cryptography();
        let client = reqwest::Client::builder()
            .user_agent(NAME)
            .timeout(PATIENCE)
            .build()?;
        Ok(Self(client))
    }

    /// Nothing, when the provider says that there is no such thing.
    pub async fn get<T: DeserializeOwned>(
        &self,
        address: &str,
        query: &[(&str, String)],
    ) -> Result<Option<T>, WeatherError> {
        let unreachable = |error: reqwest::Error| {
            tracing::debug!(error = %error.without_url(), "no answer");
            WeatherError::Unreachable
        };
        let request = self.0.get(address).query(query);
        let answer = request.send().await.map_err(unreachable)?;
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let answer = answer.error_for_status().map_err(unreachable)?;
        let mut bytes = Vec::new();
        let mut parts = answer.bytes_stream();
        while let Some(part) = parts.next().await {
            bytes.extend_from_slice(&part.map_err(unreachable)?);
            if bytes.len() > MOST_BYTES {
                return Err(WeatherError::Nonsense);
            }
        }
        let read = serde_json::from_slice(&bytes);
        read.map(Some).map_err(|error| {
            tracing::debug!(%error, "an answer that cannot be read");
            WeatherError::Nonsense
        })
    }

    /// The same for what has to be there.
    pub async fn need<T: DeserializeOwned>(
        &self,
        address: &str,
        query: &[(&str, String)],
    ) -> Result<T, WeatherError> {
        self.get(address, query).await?.ok_or(WeatherError::NoData)
    }
}

#[expect(
    deprecated,
    reason = "the other provider needs a C compiler for every target"
)]
fn install_cryptography() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Reads a time like `2026-12-14 20:00:00` on the clocks of a zone.
pub fn seconds(text: &str, zone: &TimeZone) -> Option<i64> {
    let local: DateTime = text.parse().ok()?;
    let at = zone.to_ambiguous_zoned_datetime(local).compatible().ok()?;
    Some(at.timestamp().as_second())
}

pub fn warsaw() -> TimeZone {
    TimeZone::get("Europe/Warsaw").unwrap_or(TimeZone::UTC)
}

/// Whether something was measured lately enough to be called now.
pub fn is_recent(at: i64, hours: i64) -> bool {
    Timestamp::now().as_second() - at <= hours * 3600
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_on_the_clocks_of_its_place() {
        let text = "2026-12-14 20:00:00";
        let utc = seconds(text, &TimeZone::UTC).expect("time");
        assert_eq!(seconds(text, &warsaw()), Some(utc - 3600));
        assert_eq!(seconds("yesterday", &warsaw()), None);
        assert!(!is_recent(utc - 400 * 86_400, 24));
    }
}
