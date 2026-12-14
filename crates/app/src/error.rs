use open_weather_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WeatherError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("there is no such place")]
    NotFound,
    #[error("the provider does not answer")]
    Unreachable,
    #[error("the provider has nothing for this place now")]
    NoData,
    #[error("the provider answered in a way that makes no sense")]
    Nonsense,
    #[error("the places were not kept: {0}")]
    Store(String),
}

impl WeatherError {
    /// A short name for the page.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Domain(_) => "invalid",
            Self::NotFound => "not-found",
            Self::Unreachable => "unreachable",
            Self::NoData => "no-data",
            Self::Nonsense => "nonsense",
            Self::Store(_) => "store",
        }
    }
}
