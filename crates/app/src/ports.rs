use std::sync::Arc;

use async_trait::async_trait;
use open_weather_domain::{
    Air, History, Hour, Now, Offer, Place, PlaceId, Source, Spot, Station, Warning,
};

use crate::WeatherError;

/// Finds places by what a person types.
#[async_trait]
pub trait SearchPort: Send + Sync {
    /// `language` has two letters, for the names.
    async fn find(&self, words: &str, language: &str) -> Result<Vec<Spot>, WeatherError>;
}

/// Everybody who tells the weather over the internet.
#[async_trait]
pub trait ProviderPort: Send + Sync {
    /// What there is for a place. A provider that does not answer is left out.
    async fn offers(&self, spot: &Spot) -> Vec<Offer>;
    /// Lockers with a sensor around a place, the nearest first.
    async fn lockers(&self, spot: &Spot, words: &str) -> Result<Vec<Station>, WeatherError>;
    async fn now(&self, spot: &Spot, source: &Source) -> Result<Now, WeatherError>;
    async fn forecast(&self, spot: &Spot, source: &Source) -> Result<Vec<Hour>, WeatherError>;
    async fn air(&self, spot: &Spot, source: &Source) -> Result<Air, WeatherError>;
    async fn warnings(&self, spot: &Spot, source: &Source) -> Result<Vec<Warning>, WeatherError>;
}

#[async_trait]
pub trait StorePort: Send + Sync {
    async fn places(&self) -> Result<Vec<Place>, WeatherError>;
    async fn keep(&self, place: &Place) -> Result<(), WeatherError>;
    /// Forgets the place together with its history.
    async fn forget(&self, id: &PlaceId) -> Result<(), WeatherError>;
    async fn history(&self, id: &PlaceId) -> Result<History, WeatherError>;
    async fn keep_history(&self, id: &PlaceId, history: &History) -> Result<(), WeatherError>;
}

pub trait ClockPort: Send + Sync {
    /// Seconds since 1970.
    fn now(&self) -> i64;
}

/// A sensor of the home that another plugin looks after.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeSensor {
    pub id: String,
    pub name: String,
    pub temperature: Option<f64>,
    pub humidity: Option<f64>,
}

#[derive(Clone)]
pub struct Ports {
    pub search: Arc<dyn SearchPort>,
    pub providers: Arc<dyn ProviderPort>,
    pub store: Arc<dyn StorePort>,
    pub clock: Arc<dyn ClockPort>,
}

impl std::fmt::Debug for Ports {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Ports").finish_non_exhaustive()
    }
}
