use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use async_trait::async_trait;
use open_home_plugin::protocol::{
    Act, EventReport, Failure, FailureCode, Kind, Schema, Seen, Thing,
};
use open_home_plugin::{App, Home};
use open_weather_app::{HomeSensor, State, Weather, WeatherError};
use open_weather_domain::{Subject, in_force};
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::thing::{WARNING, describe};

/// The places, and what the portal was told about them last.
#[derive(Debug)]
pub struct WeatherPlugin {
    weather: Arc<Weather>,
}

impl WeatherPlugin {
    /// Shows every place to the portal and keeps it up to date from here on.
    ///
    /// A person may have refused to share the sensors of the home. The plugin does without them.
    pub async fn start(home: Home, weather: Arc<Weather>) -> Result<Arc<Self>, Failure> {
        if let Err(error) = home.watch(Kind::SENSOR).await {
            tracing::info!(%error, "there are no sensors of the home to choose from");
        }
        tokio::spawn(keep_telling(home, weather.clone()));
        Ok(Arc::new(Self { weather }))
    }

    pub fn weather(&self) -> &Arc<Weather> {
        &self.weather
    }
}

/// The failure in the words of the portal.
pub fn failure(error: &WeatherError) -> Failure {
    let code = match error {
        WeatherError::Domain(_) => FailureCode::Invalid,
        WeatherError::NotFound => FailureCode::NotFound,
        WeatherError::Unreachable | WeatherError::NoData => FailureCode::Unavailable,
        WeatherError::Nonsense | WeatherError::Store(_) => FailureCode::Failed,
    };
    Failure::new(code, error.to_string())
}

#[derive(Default)]
struct Told {
    things: BTreeMap<String, Thing>,
    warnings: BTreeSet<(String, String)>,
    measures: BTreeMap<&'static str, usize>,
}

/// Tells only what is different.
async fn keep_telling(home: Home, weather: Arc<Weather>) {
    let mut changes = weather.changes();
    let mut told = Told::default();
    loop {
        let states = weather.states();
        if let Err(error) = tell(&home, &states, weather.now(), &mut told).await {
            tracing::warn!(%error, "the home was not told");
            return;
        }
        if changes.recv().await == Err(RecvError::Closed) {
            return;
        }
        while changes.try_recv().is_ok() {}
    }
}

async fn tell(home: &Home, states: &[State], now: i64, told: &mut Told) -> Result<(), Failure> {
    let things: BTreeMap<_, _> = states
        .iter()
        .map(|state| describe(state, now))
        .map(|thing| (thing.id.clone(), thing))
        .collect();
    for (id, thing) in &things {
        if told.things.get(id) != Some(thing) {
            home.put(thing).await?;
        }
    }
    for id in told.things.keys().filter(|id| !things.contains_key(*id)) {
        home.remove(id).await?;
    }
    told.things = things;
    tell_warnings(home, states, now, told).await?;
    let silent = states
        .iter()
        .flat_map(|state| Subject::ALL.map(|subject| state.trouble(subject).is_some()))
        .filter(|is_silent| *is_silent);
    for (name, count) in [
        ("places", states.len()),
        ("providers_silent", silent.count()),
    ] {
        if told.measures.insert(name, count) != Some(count) {
            let count = u32::try_from(count).unwrap_or(u32::MAX);
            home.measure(name, count.into()).await?;
        }
    }
    Ok(())
}

/// Each warning is told once for a place, so that a rule of the home can act on it.
async fn tell_warnings(
    home: &Home,
    states: &[State],
    now: i64,
    told: &mut Told,
) -> Result<(), Failure> {
    let mut current = BTreeSet::new();
    for state in states {
        let place = state.place.id.as_str();
        let warnings = state.warnings.value.as_deref().unwrap_or_default();
        for warning in in_force(warnings, now) {
            let key = (place.to_owned(), warning.id.clone());
            if !told.warnings.contains(&key) {
                let report = EventReport::new(place, WARNING).data(json!({
                    "title": warning.title,
                    "degree": warning.degree,
                }));
                home.emit(&report).await?;
            }
            current.insert(key);
        }
    }
    told.warnings = current;
    Ok(())
}

/// The temperature and humidity of a sensor, whatever its plugin calls them.
fn sensor(id: String, thing: &Thing) -> Option<HomeSensor> {
    let of_unit = |unit: &str, name: &str| {
        let (key, _) = thing.properties.iter().find(|(key, property)| {
            property.unit.as_deref() == Some(unit) && key.to_lowercase().contains(name)
        })?;
        thing.values.get(key)?.as_f64()
    };
    let temperature = of_unit("°C", "temp");
    temperature.is_some().then(|| HomeSensor {
        name: thing.title.clone(),
        temperature,
        humidity: of_unit("%", "humid"),
        id,
    })
}

/// What an event about a warning carries.
pub fn warning_schema() -> Schema {
    let title = Schema::text().titled("Warning");
    let degree = Schema::number(1.0, 3.0).titled("Degree");
    Schema::object([("title", title), ("degree", degree)], &["title", "degree"])
}

#[async_trait]
impl App for WeatherPlugin {
    async fn act(&self, _: Act) -> Result<Value, Failure> {
        Err(Failure::new(
            FailureCode::NotFound,
            "nobody can change the weather",
        ))
    }

    async fn seen(&self, seen: Seen) {
        match seen {
            Seen::Thing { plugin, thing } => {
                let id = format!("{plugin}/{}", thing.id);
                let sensor = sensor(id.clone(), &thing).filter(|_| thing.available);
                self.weather.sense(&id, sensor);
            }
            Seen::Gone { thing } => {
                let id = format!("{}/{}", thing.plugin, thing.thing);
                self.weather.sense(&id, None);
            }
            _ => return,
        }
        self.weather.ask_what_is_due().await;
    }

    /// The places came from a backup, so all of them are asked about again.
    async fn reload(&self) {
        if let Err(error) = self.weather.reload().await {
            tracing::warn!(%error, "the places were not read again");
            return;
        }
        self.weather.ask_what_is_due().await;
    }

    async fn stop(&self) {
        self.weather.stop();
    }
}
