use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use open_home_documents::{Documents, Model};
use open_weather_app::{StorePort, WeatherError};
use open_weather_domain::{
    History, Moment, Place, PlaceId, Provider, Source, Sources, Spot, Station, Subject,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The plugin and the schema of its documents. A step is added when the form of one changes.
pub const MODEL: Model = Model {
    app: "open-weather",
    version: env!("CARGO_PKG_VERSION"),
    steps: &[],
};

const PLACES: &str = "places";
const HISTORY: &str = "history";

#[derive(Serialize, Deserialize)]
struct KeptPlace {
    spot: Spot,
    sources: BTreeMap<String, KeptSource>,
}

#[derive(Serialize, Deserialize)]
struct KeptSource {
    provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    station: Option<KeptStation>,
}

#[derive(Serialize, Deserialize)]
struct KeptStation {
    id: String,
    name: String,
    distance: Option<f64>,
}

/// An hour as a short row: when, temperature, humidity, pressure, fine and coarse dust.
#[derive(Serialize, Deserialize)]
struct KeptMoment(
    i64,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

#[derive(Serialize, Deserialize)]
struct KeptHistory {
    hours: Vec<KeptMoment>,
}

/// Keeps places and their last days as documents.
#[derive(Clone)]
pub struct DocumentStore(Arc<dyn Documents>);

impl std::fmt::Debug for DocumentStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentStore")
            .finish_non_exhaustive()
    }
}

impl DocumentStore {
    pub fn new(documents: Arc<dyn Documents>) -> Self {
        Self(documents)
    }
}

fn failed(error: impl ToString) -> WeatherError {
    WeatherError::Store(error.to_string())
}

fn read(id: &str, kept: Value) -> Result<Place, WeatherError> {
    let kept: KeptPlace = serde_json::from_value(kept).map_err(failed)?;
    let mut sources = Sources::default();
    for (subject, source) in kept.sources {
        let station = source.station.map(|one| Station {
            id: one.id,
            name: one.name,
            distance: one.distance,
        });
        let provider = Provider::parse(&source.provider)?;
        sources.choose(Subject::parse(&subject)?, Source { provider, station })?;
    }
    Ok(Place {
        id: PlaceId::new(id),
        spot: kept.spot.checked()?,
        sources,
    })
}

fn write(place: &Place) -> KeptPlace {
    let sources = place.sources.iter().map(|(subject, source)| {
        let station = source.station.as_ref().map(|one| KeptStation {
            id: one.id.clone(),
            name: one.name.clone(),
            distance: one.distance,
        });
        let provider = source.provider.name().to_owned();
        (subject.name().to_owned(), KeptSource { provider, station })
    });
    KeptPlace {
        spot: place.spot.clone(),
        sources: sources.collect(),
    }
}

#[async_trait]
impl StorePort for DocumentStore {
    async fn places(&self) -> Result<Vec<Place>, WeatherError> {
        let documents = self.0.list(PLACES, "").await.map_err(failed)?;
        documents
            .into_iter()
            .map(|document| read(&document.key, document.value))
            .collect()
    }

    async fn keep(&self, place: &Place) -> Result<(), WeatherError> {
        let kept = serde_json::to_value(write(place)).map_err(failed)?;
        let kept = self.0.put(PLACES, place.id.as_str(), kept).await;
        kept.map_err(failed)
    }

    async fn forget(&self, id: &PlaceId) -> Result<(), WeatherError> {
        for collection in [PLACES, HISTORY] {
            let gone = self.0.delete(collection, id.as_str()).await;
            gone.map_err(failed)?;
        }
        Ok(())
    }

    async fn history(&self, id: &PlaceId) -> Result<History, WeatherError> {
        let kept = self.0.get(HISTORY, id.as_str()).await.map_err(failed)?;
        let Some(kept) = kept else {
            return Ok(History::default());
        };
        let kept: KeptHistory = serde_json::from_value(kept).map_err(failed)?;
        let hours = kept.hours.into_iter().map(
            |KeptMoment(at, temperature, humidity, pressure, pm25, pm10)| Moment {
                at,
                temperature,
                humidity,
                pressure,
                pm25,
                pm10,
            },
        );
        Ok(History::new(hours.collect()))
    }

    async fn keep_history(&self, id: &PlaceId, history: &History) -> Result<(), WeatherError> {
        let hours = history.moments().iter().map(|one| {
            KeptMoment(
                one.at,
                one.temperature,
                one.humidity,
                one.pressure,
                one.pm25,
                one.pm10,
            )
        });
        let kept = KeptHistory {
            hours: hours.collect(),
        };
        let kept = serde_json::to_value(kept).map_err(failed)?;
        let kept = self.0.put(HISTORY, id.as_str(), kept).await;
        kept.map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use open_home_documents::MemoryDocuments;
    use open_weather_app::testing::{source, spot};

    use super::*;

    fn place() -> Place {
        let mut sources = Sources::default();
        let gios = source(Provider::Gios, "530");
        sources.choose(Subject::Air, gios).expect("choose");
        Place {
            id: PlaceId::new("place-1"),
            spot: spot("Dom"),
            sources,
        }
    }

    #[tokio::test]
    async fn a_place_is_kept_with_its_days_until_it_is_forgotten() {
        let store = DocumentStore::new(Arc::new(MemoryDocuments::default()));
        let place = place();
        store.keep(&place).await.expect("keep");
        assert_eq!(store.places().await, Ok(vec![place.clone()]));
        let empty = store.history(&place.id).await.expect("history");
        assert_eq!(empty, History::default());
        let history = History::new(vec![Moment {
            at: 3600,
            temperature: Some(-1.2),
            ..Moment::default()
        }]);
        let kept = store.keep_history(&place.id, &history).await;
        kept.expect("keep");
        assert_eq!(store.history(&place.id).await, Ok(history));
        store.forget(&place.id).await.expect("forget");
        assert!(store.places().await.expect("places").is_empty());
        assert_eq!(store.history(&place.id).await, Ok(History::default()));
    }

    #[tokio::test]
    async fn a_document_that_makes_no_sense_is_named() {
        let documents = Arc::new(MemoryDocuments::default());
        let wrong = serde_json::json!({ "spot": "somewhere" });
        documents.put(PLACES, "place-1", wrong).await.expect("put");
        let read = DocumentStore::new(documents).places().await;
        assert!(matches!(read, Err(WeatherError::Store(_))));
    }
}
