use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;

use futures::Stream;
use open_home_plugin::protocol::{Caller, Failure, FailureCode, Level};
use open_home_plugin::view::axum::extract::{Path as Segment, Query, State};
use open_home_plugin::view::axum::response::sse::{Event, KeepAlive, Sse};
use open_home_plugin::view::axum::response::{IntoResponse, Response};
use open_home_plugin::view::axum::routing::{get, patch, post, put};
use open_home_plugin::view::axum::{Json, Router};
use open_home_plugin::view::{Person, Problem, files};
use open_weather_app::WeatherError;
use open_weather_domain::{PlaceId, Provider, Source, Sources, Spot, Station, Subject};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::WeatherPlugin;
use crate::plugin::failure;
use crate::show;

type Plugin = State<Arc<WeatherPlugin>>;

/// The page of the plugin and what it asks. `web` is the folder of the page.
pub fn view(plugin: Arc<WeatherPlugin>, web: &Path) -> Router {
    Router::new()
        .route("/api/home", get(home))
        .route("/api/changes", get(changes))
        .route("/api/search", get(search))
        .route("/api/offers", post(offers))
        .route("/api/lockers", post(lockers))
        .route("/api/places", post(add))
        .route("/api/places/{id}", patch(rename).delete(forget))
        .route("/api/places/{id}/offers", get(offers_at))
        .route("/api/places/{id}/lockers", get(lockers_at))
        .route("/api/places/{id}/sources/{subject}", put(choose))
        .with_state(plugin)
        .merge(files(web))
}

/// A failure with the code of the app, so the page can tell silence from a wrong name.
struct Trouble(WeatherError);

impl IntoResponse for Trouble {
    fn into_response(self) -> Response {
        let status = Problem(failure(&self.0)).into_response().status();
        let body = json!({ "code": self.0.code(), "message": self.0.to_string() });
        (status, Json(body)).into_response()
    }
}

/// Only who looks after the plugin may add places. A search goes out to the internet too.
fn manage(caller: &Caller) -> Result<(), Response> {
    if caller.may_all(Level::Manage) {
        return Ok(());
    }
    let refused = Failure::new(FailureCode::Refused, "you may not do this here");
    Err(Problem(refused).into_response())
}

fn trouble(error: impl Into<WeatherError>) -> Response {
    Trouble(error.into()).into_response()
}

async fn home(State(plugin): Plugin, Person(caller): Person) -> Json<Value> {
    let weather = plugin.weather();
    let now = weather.now();
    let places = weather.states().into_iter().filter_map(|state| {
        let id = state.place.id.as_str();
        caller
            .may(id, Level::View)
            .then(|| show::state(&state, now))
    });
    Json(json!({
        "places": places.collect::<Vec<_>>(),
        "mayManage": caller.may_all(Level::Manage),
    }))
}

/// Says that something changed, and nothing else. The page then asks for what it may see.
async fn changes(
    State(plugin): Plugin,
    Person(_): Person,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let changes = plugin.weather().changes();
    let events = futures::stream::unfold(changes, |mut changes| async move {
        match changes.recv().await {
            Err(RecvError::Closed) => None,
            Ok(()) | Err(RecvError::Lagged(_)) => {
                Some((Ok(Event::default().data("changed")), changes))
            }
        }
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    words: String,
    #[serde(default)]
    language: String,
}

impl Words {
    fn language(&self) -> &str {
        let is_fine =
            self.language.len() == 2 && self.language.chars().all(|one| one.is_ascii_lowercase());
        if is_fine { &self.language } else { "en" }
    }
}

async fn search(
    State(plugin): Plugin,
    Person(caller): Person,
    Query(asked): Query<Words>,
) -> Result<Json<Vec<Spot>>, Response> {
    manage(&caller)?;
    let found = plugin.weather().find(&asked.words, asked.language()).await;
    found.map(Json).map_err(trouble)
}

async fn offers(
    State(plugin): Plugin,
    Person(caller): Person,
    Json(spot): Json<Spot>,
) -> Result<Json<Value>, Response> {
    manage(&caller)?;
    let spot = spot.checked().map_err(trouble)?;
    let (offers, suggested) = plugin.weather().offers(&spot).await;
    let suggested: Map<_, _> = suggested
        .iter()
        .map(|(subject, source)| (subject.name().to_owned(), show::source(subject, source)))
        .collect();
    Ok(Json(json!({
        "offers": show::offers(&offers),
        "suggested": suggested,
    })))
}

async fn offers_at(
    State(plugin): Plugin,
    Person(caller): Person,
    Segment(id): Segment<String>,
) -> Result<Json<Value>, Response> {
    manage(&caller)?;
    let offers = plugin.weather().offers_at(&PlaceId::new(id)).await;
    Ok(Json(show::offers(&offers.map_err(trouble)?)))
}

#[derive(Deserialize)]
struct Around {
    spot: Spot,
    #[serde(default)]
    words: String,
}

fn stations(found: Vec<Station>) -> Json<Value> {
    let found = found.into_iter().map(|one| {
        json!({
            "id": one.id,
            "name": one.name,
            "distance": one.distance,
        })
    });
    Json(found.collect())
}

async fn lockers(
    State(plugin): Plugin,
    Person(caller): Person,
    Json(Around { spot, words }): Json<Around>,
) -> Result<Json<Value>, Response> {
    manage(&caller)?;
    let spot = spot.checked().map_err(trouble)?;
    let found = plugin.weather().lockers(&spot, &words).await;
    found.map(stations).map_err(trouble)
}

async fn lockers_at(
    State(plugin): Plugin,
    Person(caller): Person,
    Segment(id): Segment<String>,
    Query(asked): Query<Words>,
) -> Result<Json<Value>, Response> {
    manage(&caller)?;
    let id = PlaceId::new(id);
    let found = plugin.weather().lockers_at(&id, &asked.words).await;
    found.map(stations).map_err(trouble)
}

#[derive(Deserialize)]
struct Chosen {
    provider: String,
    station: Option<ChosenStation>,
}

#[derive(Deserialize)]
struct ChosenStation {
    id: String,
    name: String,
    distance: Option<f64>,
}

impl Chosen {
    fn read(self) -> Result<Source, WeatherError> {
        Ok(Source {
            provider: Provider::parse(&self.provider)?,
            station: self.station.map(|one| Station {
                id: one.id,
                name: one.name,
                distance: one.distance,
            }),
        })
    }
}

#[derive(Deserialize)]
struct NewPlace {
    spot: Spot,
    sources: std::collections::BTreeMap<String, Chosen>,
}

async fn add(
    State(plugin): Plugin,
    Person(caller): Person,
    Json(new): Json<NewPlace>,
) -> Result<Json<Value>, Response> {
    manage(&caller)?;
    let mut sources = Sources::default();
    for (subject, chosen) in new.sources {
        let subject = Subject::parse(&subject).map_err(trouble)?;
        let source = chosen.read().map_err(trouble)?;
        sources.choose(subject, source).map_err(trouble)?;
    }
    let added = plugin.weather().add(new.spot, sources).await;
    let id = added.map_err(trouble)?;
    Ok(Json(json!({ "id": id.as_str() })))
}

#[derive(Deserialize)]
struct NewName {
    name: String,
}

async fn rename(
    State(plugin): Plugin,
    Person(caller): Person,
    Segment(id): Segment<String>,
    Json(NewName { name }): Json<NewName>,
) -> Result<(), Response> {
    manage(&caller)?;
    let renamed = plugin.weather().rename(&PlaceId::new(id), &name).await;
    renamed.map_err(trouble)
}

async fn forget(
    State(plugin): Plugin,
    Person(caller): Person,
    Segment(id): Segment<String>,
) -> Result<(), Response> {
    manage(&caller)?;
    let forgotten = plugin.weather().forget(&PlaceId::new(id)).await;
    forgotten.map_err(trouble)
}

/// Takes `null` for nobody at all.
async fn choose(
    State(plugin): Plugin,
    Person(caller): Person,
    Segment((id, subject)): Segment<(String, String)>,
    Json(chosen): Json<Option<Chosen>>,
) -> Result<(), Response> {
    manage(&caller)?;
    let subject = Subject::parse(&subject).map_err(trouble)?;
    let source = chosen.map(Chosen::read).transpose().map_err(trouble)?;
    let chosen = plugin
        .weather()
        .choose(&PlaceId::new(id), subject, source)
        .await;
    chosen.map_err(trouble)
}
