//! Every provider of weather with made-up answers, for tests and for a look at the interface.
//!
//! It is always a cold evening with snow on its way. The answers have the form of the real ones.

mod answers;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::Value;

/// The code of the locker that has a sensor, and of one that has none.
pub const LOCKER: &str = "WAW01X";
pub const PLAIN_LOCKER: &str = "WAW09X";

#[derive(Debug, Default)]
struct Wishes {
    asked: Vec<String>,
    silent: Vec<String>,
    without_dust: bool,
}

/// All the providers on one address. They stop when this is dropped.
#[derive(Debug)]
pub struct Providers {
    address: SocketAddr,
    wishes: Arc<Mutex<Wishes>>,
    running: tokio::task::JoinHandle<()>,
}

impl Drop for Providers {
    fn drop(&mut self) {
        self.running.abort();
    }
}

type Shared = State<Arc<Mutex<Wishes>>>;
type Asked = Query<std::collections::BTreeMap<String, String>>;

impl Providers {
    pub async fn start() -> std::io::Result<Self> {
        let wishes = Arc::new(Mutex::new(Wishes::default()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let router = router(wishes.clone());
        let running = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self {
            address,
            wishes,
            running,
        })
    }

    pub fn address(&self) -> String {
        format!("http://{}", self.address)
    }

    /// From now on a provider fails. The name is the first part of its path, such as `imgw`.
    pub fn silence(&self, provider: &str) {
        let mut wishes = self.wishes.lock().expect("wishes");
        wishes.silent.push(provider.to_owned());
    }

    pub fn let_speak(&self) {
        self.wishes.lock().expect("wishes").silent.clear();
    }

    /// The air of Open-Meteo is all zeros, as it was on 14 December 2026.
    pub fn lose_dust(&self) {
        self.wishes.lock().expect("wishes").without_dust = true;
    }

    /// Every path with its query that was asked for, the oldest first.
    pub fn asked(&self) -> Vec<String> {
        self.wishes.lock().expect("wishes").asked.clone()
    }
}

fn router(wishes: Arc<Mutex<Wishes>>) -> Router {
    Router::new()
        .route("/open-meteo/v1/forecast", get(open_meteo))
        .route("/open-meteo-air/v1/air-quality", get(open_meteo_air))
        .route("/open-meteo-places/v1/search", get(places))
        .route(
            "/met-norway/weatherapi/locationforecast/2.0/complete",
            get(async || answer(answers::met_norway())),
        )
        .route(
            "/met-norway/weatherapi/metalerts/2.0/current.json",
            get(async || answer(answers::norwegian_alerts())),
        )
        .route(
            "/nws/alerts/active",
            get(async || answer(answers::american_alerts())),
        )
        .route(
            "/canada/collections/weather-alerts/items",
            get(async || answer(answers::canadian_alerts())),
        )
        .route(
            "/bright-sky/alerts",
            get(async || answer(answers::german_alerts())),
        )
        .route(
            "/imgw/api/data/synop/id/{station}",
            get(async || answer(answers::synop())),
        )
        .route(
            "/imgw/api/data/warningsmeteo",
            get(async || answer(answers::warnings())),
        )
        .route(
            "/gios/pjp-api/v1/rest/station/findAll",
            get(async || answer(answers::air_stations())),
        )
        .route(
            "/gios/pjp-api/v1/rest/station/sensors/{station}",
            get(async |Path(station): Path<u64>| answer(answers::air_sensors(station))),
        )
        .route(
            "/gios/pjp-api/v1/rest/data/getData/{sensor}",
            get(async |Path(sensor): Path<u64>| answer(answers::air_values(sensor))),
        )
        .route(
            "/gios/pjp-api/v1/rest/aqindex/getIndex/{station}",
            get(async || answer(answers::air_index())),
        )
        .route(
            "/inpost/v1/points",
            get(async || answer(answers::lockers())),
        )
        .route("/inpost/v1/points/{code}", get(locker))
        .route("/inpost/v1/points/{code}/air-sensors", get(air_sensors))
        .route(
            "/sensor-community/airrohr/v1/filter/{area}",
            get(async || answer(answers::neighbours())),
        )
        .layer(axum::middleware::from_fn_with_state(
            wishes.clone(),
            async |State(wishes): Shared, uri: Uri, request, next: axum::middleware::Next| {
                let is_silent = {
                    let mut wishes = wishes.lock().expect("wishes");
                    wishes.asked.push(uri.to_string());
                    let provider = uri.path().split('/').nth(1).unwrap_or_default();
                    wishes.silent.iter().any(|one| one == provider)
                };
                if is_silent {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                next.run(request).await
            },
        ))
        .with_state(wishes)
}

fn answer(value: Value) -> Response {
    axum::Json(value).into_response()
}

async fn open_meteo(Query(asked): Asked) -> Response {
    answer(if asked.contains_key("hourly") {
        answers::open_meteo_hours()
    } else {
        answers::open_meteo_now()
    })
}

async fn open_meteo_air(State(wishes): Shared) -> Response {
    let without_dust = wishes.lock().expect("wishes").without_dust;
    answer(answers::open_meteo_air(without_dust))
}

async fn places(Query(asked): Asked) -> Response {
    let of = |name: &str| asked.get(name).map_or("", String::as_str);
    answer(answers::places(of("name"), of("language")))
}

async fn locker(Path(code): Path<String>) -> Response {
    let found = answers::locker(&code);
    found.map_or_else(|| StatusCode::NOT_FOUND.into_response(), answer)
}

async fn air_sensors(Path(code): Path<String>) -> Response {
    if code == LOCKER {
        answer(answers::locker_sensors())
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
