//! Providers and a store that only exist in memory, for tests.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use open_weather_domain::{
    Air, History, Hour, Now, Offer, Place, PlaceId, Position, Provider, Sky, Source, Spot, Station,
    Subject, Warning, Wind,
};

use crate::{ClockPort, Ports, ProviderPort, SearchPort, StorePort, WeatherError};

/// 14 December 2026, 19:30 in Warsaw.
pub const EVENING: i64 = 1_797_273_000;

pub fn spot(name: &str) -> Spot {
    Spot {
        name: name.to_owned(),
        detail: "Mazowieckie".to_owned(),
        position: Position {
            latitude: 52.23,
            longitude: 21.01,
        },
        elevation: Some(113.0),
        country: Some("PL".to_owned()),
        zone: "Europe/Warsaw".to_owned(),
        county: Some("1465".to_owned()),
        locker: None,
    }
}

pub fn source(provider: Provider, station: &str) -> Source {
    Source {
        provider,
        station: Some(Station {
            id: station.to_owned(),
            name: format!("Station {station}"),
            distance: Some(4.0),
        }),
    }
}

/// Plays the internet, the clock and the store. Everything answers until it is told to fail.
#[derive(Debug)]
pub struct FakeWorld {
    pub clock: AtomicI64,
    pub asked: AtomicU32,
    pub trouble: Mutex<Option<WeatherError>>,
    places: Mutex<BTreeMap<PlaceId, Place>>,
    histories: Mutex<BTreeMap<PlaceId, History>>,
}

impl Default for FakeWorld {
    fn default() -> Self {
        Self {
            clock: AtomicI64::new(EVENING),
            asked: AtomicU32::default(),
            trouble: Mutex::default(),
            places: Mutex::default(),
            histories: Mutex::default(),
        }
    }
}

impl FakeWorld {
    pub fn ports(self: &Arc<Self>) -> Ports {
        Ports {
            search: self.clone(),
            providers: self.clone(),
            store: self.clone(),
            clock: self.clone(),
        }
    }

    pub fn pass(&self, seconds: i64) {
        self.clock.fetch_add(seconds, Ordering::Relaxed);
    }

    pub fn fail(&self, trouble: Option<WeatherError>) {
        *self.trouble.lock().expect("trouble") = trouble;
    }

    fn answer<T>(&self, value: T) -> Result<T, WeatherError> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let trouble = self.trouble.lock().expect("trouble").clone();
        trouble.map_or(Ok(value), Err)
    }
}

impl ClockPort for FakeWorld {
    fn now(&self) -> i64 {
        self.clock.load(Ordering::Relaxed)
    }
}

#[async_trait]
impl SearchPort for FakeWorld {
    async fn find(&self, words: &str, _: &str) -> Result<Vec<Spot>, WeatherError> {
        self.answer(vec![spot(words)])
    }
}

#[async_trait]
impl ProviderPort for FakeWorld {
    async fn offers(&self, _: &Spot) -> Vec<Offer> {
        let offer = |subject, source| Offer { subject, source };
        vec![
            offer(Subject::Now, source(Provider::Imgw, "12375")),
            offer(
                Subject::Forecast,
                Source {
                    provider: Provider::OpenMeteo,
                    station: None,
                },
            ),
            offer(Subject::Air, source(Provider::Gios, "530")),
            offer(Subject::Warnings, source(Provider::Imgw, "1465")),
        ]
    }

    async fn lockers(&self, _: &Spot, _: &str) -> Result<Vec<Station>, WeatherError> {
        let station = source(Provider::InPost, "WAW01X").station;
        self.answer(station.into_iter().collect())
    }

    async fn now(&self, _: &Spot, source: &Source) -> Result<Now, WeatherError> {
        self.answer(Now {
            at: ClockPort::now(self),
            temperature: if source.provider == Provider::Imgw {
                -1.2
            } else {
                3.0
            },
            humidity: Some(91.0),
            pressure: Some(1021.0),
            wind: Some(Wind {
                speed: 14.0,
                from: Some(280.0),
            }),
        })
    }

    async fn forecast(&self, _: &Spot, _: &Source) -> Result<Vec<Hour>, WeatherError> {
        let now = ClockPort::now(self);
        let start = now - now.rem_euclid(3600);
        let hours = (0..120).map(|after| Hour {
            at: start + after * 3600,
            hours: 1,
            temperature: (after % 24) as f64 / 4.0 - 3.0,
            low: None,
            high: None,
            rain: if (3..8).contains(&after) { 0.6 } else { 0.0 },
            chance: Some(20.0),
            sky: if (3..8).contains(&after) {
                Sky::Snow
            } else {
                Sky::Cloudy
            },
        });
        self.answer(hours.collect())
    }

    async fn air(&self, _: &Spot, _: &Source) -> Result<Air, WeatherError> {
        self.answer(Air {
            at: ClockPort::now(self),
            pm25: Some(23.0),
            pm10: Some(31.0),
            index: None,
        })
    }

    async fn warnings(&self, _: &Spot, _: &Source) -> Result<Vec<Warning>, WeatherError> {
        self.answer(vec![Warning {
            id: "Sk1".to_owned(),
            hazard: Some(open_weather_domain::Hazard::FreezingRain),
            title: "Opady marznące".to_owned(),
            text: "Prognozowane są opady marznącego deszczu.".to_owned(),
            degree: 1,
            chance: Some(80),
            from: EVENING + 11 * 3600,
            until: EVENING + 20 * 3600,
        }])
    }
}

#[async_trait]
impl StorePort for FakeWorld {
    async fn places(&self) -> Result<Vec<Place>, WeatherError> {
        let places = self.places.lock().expect("places");
        Ok(places.values().cloned().collect())
    }

    async fn keep(&self, place: &Place) -> Result<(), WeatherError> {
        let mut places = self.places.lock().expect("places");
        places.insert(place.id.clone(), place.clone());
        Ok(())
    }

    async fn forget(&self, id: &PlaceId) -> Result<(), WeatherError> {
        self.places.lock().expect("places").remove(id);
        self.histories.lock().expect("histories").remove(id);
        Ok(())
    }

    async fn history(&self, id: &PlaceId) -> Result<History, WeatherError> {
        let histories = self.histories.lock().expect("histories");
        Ok(histories.get(id).cloned().unwrap_or_default())
    }

    async fn keep_history(&self, id: &PlaceId, history: &History) -> Result<(), WeatherError> {
        let mut histories = self.histories.lock().expect("histories");
        histories.insert(id.clone(), history.clone());
        Ok(())
    }
}
