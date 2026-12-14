use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use open_weather_domain::{
    Air, DomainError, History, Hour, Now, Offer, Place, PlaceId, Provider, Source, Sources, Spot,
    Station, Subject, Warning, suggest,
};
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use crate::{HomeSensor, Ports, WeatherError};

const MINUTE: i64 = 60;
const AGAIN: i64 = 2 * MINUTE;
const LOOK: Duration = Duration::from_secs(20);
const WAITING: usize = 16;

/// The last answer of a provider. It stays for a while after the provider went silent.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading<T> {
    pub value: Option<T>,
    pub at: i64,
    pub trouble: Option<WeatherError>,
}

impl<T> Default for Reading<T> {
    fn default() -> Self {
        Self {
            value: None,
            at: 0,
            trouble: None,
        }
    }
}

impl<T> Reading<T> {
    fn take(&mut self, answer: Result<T, WeatherError>, now: i64, kept: i64) {
        match answer {
            Ok(value) => {
                *self = Self {
                    value: Some(value),
                    at: now,
                    trouble: None,
                };
            }
            Err(error) => {
                if now - self.at > kept {
                    self.value = None;
                }
                self.trouble = Some(error);
            }
        }
    }
}

/// A place and what is known about it.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub place: Place,
    pub now: Reading<Now>,
    pub forecast: Reading<Vec<Hour>>,
    pub air: Reading<Air>,
    pub warnings: Reading<Vec<Warning>>,
    pub history: History,
    due: BTreeMap<Subject, i64>,
}

impl State {
    fn new(place: Place, history: History) -> Self {
        Self {
            place,
            now: Reading::default(),
            forecast: Reading::default(),
            air: Reading::default(),
            warnings: Reading::default(),
            history,
            due: BTreeMap::new(),
        }
    }

    /// What went wrong last with this kind of information.
    pub fn trouble(&self, subject: Subject) -> Option<&WeatherError> {
        match subject {
            Subject::Now => self.now.trouble.as_ref(),
            Subject::Forecast => self.forecast.trouble.as_ref(),
            Subject::Air => self.air.trouble.as_ref(),
            Subject::Warnings => self.warnings.trouble.as_ref(),
        }
    }

    fn forget(&mut self, subject: Subject) {
        match subject {
            Subject::Now => self.now = Reading::default(),
            Subject::Forecast => self.forecast = Reading::default(),
            Subject::Air => self.air = Reading::default(),
            Subject::Warnings => self.warnings = Reading::default(),
        }
        self.due.remove(&subject);
    }
}

/// How often a provider is asked, and how long its answer is worth showing after it went silent.
const fn pace(subject: Subject) -> (i64, i64) {
    match subject {
        Subject::Now => (10 * MINUTE, 3 * 60 * MINUTE),
        Subject::Forecast => (30 * MINUTE, 12 * 60 * MINUTE),
        Subject::Air => (30 * MINUTE, 4 * 60 * MINUTE),
        Subject::Warnings => (15 * MINUTE, 6 * 60 * MINUTE),
    }
}

enum Answer {
    Now(Result<Now, WeatherError>),
    Forecast(Result<Vec<Hour>, WeatherError>),
    Air(Result<Air, WeatherError>),
    Warnings(Result<Vec<Warning>, WeatherError>),
}

#[derive(Default)]
struct Kept {
    states: BTreeMap<PlaceId, State>,
    sensors: BTreeMap<String, HomeSensor>,
}

/// The places of a home. It asks the providers on its own and tells who listens.
pub struct Weather {
    ports: Ports,
    kept: Mutex<Kept>,
    changes: broadcast::Sender<()>,
    asking: Mutex<Option<JoinHandle<()>>>,
}

impl std::fmt::Debug for Weather {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Weather").finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Weather {
    /// Reads the places that were kept and starts to ask about them.
    pub async fn start(ports: Ports) -> Result<Arc<Self>, WeatherError> {
        let weather = Arc::new(Self {
            ports,
            kept: Mutex::default(),
            changes: broadcast::channel(WAITING).0,
            asking: Mutex::default(),
        });
        weather.reload().await?;
        let asking = tokio::spawn({
            let weather = Arc::downgrade(&weather);
            async move {
                while let Some(weather) = weather.upgrade() {
                    weather.ask_what_is_due().await;
                    drop(weather);
                    tokio::time::sleep(LOOK).await;
                }
            }
        });
        *lock(&weather.asking) = Some(asking);
        Ok(weather)
    }

    pub fn stop(&self) {
        if let Some(asking) = lock(&self.asking).take() {
            asking.abort();
        }
    }

    /// The places came from somewhere else, so all of them are read and asked about again.
    pub async fn reload(&self) -> Result<(), WeatherError> {
        let mut states = BTreeMap::new();
        for place in self.ports.store.places().await? {
            let history = self.ports.store.history(&place.id).await?;
            states.insert(place.id.clone(), State::new(place, history));
        }
        lock(&self.kept).states = states;
        self.tell();
        Ok(())
    }

    /// Hears `()` after every change.
    pub fn changes(&self) -> broadcast::Receiver<()> {
        self.changes.subscribe()
    }

    fn tell(&self) {
        let _ = self.changes.send(());
    }

    pub fn now(&self) -> i64 {
        self.ports.clock.now()
    }

    pub fn states(&self) -> Vec<State> {
        lock(&self.kept).states.values().cloned().collect()
    }

    pub fn sensors(&self) -> Vec<HomeSensor> {
        lock(&self.kept).sensors.values().cloned().collect()
    }

    fn place(&self, id: &PlaceId) -> Result<Place, WeatherError> {
        let kept = lock(&self.kept);
        let state = kept.states.get(id).ok_or(WeatherError::NotFound)?;
        Ok(state.place.clone())
    }

    pub async fn find(&self, words: &str, language: &str) -> Result<Vec<Spot>, WeatherError> {
        let words = words.trim();
        if words.chars().count() < 2 {
            return Ok(Vec::new());
        }
        self.ports.search.find(words, language).await
    }

    /// What there is for a place, with what would be chosen if nobody minds. Who typed the code of
    /// a locker wants to hear that locker.
    pub async fn offers(&self, spot: &Spot) -> (Vec<Offer>, Sources) {
        let mut offers = self.ports.providers.offers(spot).await;
        let mut suggested = suggest(&offers);
        if spot.locker.is_some() {
            let of_locker = offers
                .iter()
                .filter(|offer| offer.source.provider == Provider::InPost);
            for offer in of_locker {
                let _ = suggested.choose(offer.subject, offer.source.clone());
            }
        }
        let own = self
            .sensors()
            .into_iter()
            .filter(|one| one.temperature.is_some());
        offers.extend(own.map(|sensor| Offer {
            subject: Subject::Now,
            source: Source {
                provider: Provider::Home,
                station: Some(Station {
                    id: sensor.id,
                    name: sensor.name,
                    distance: None,
                }),
            },
        }));
        (offers, suggested)
    }

    /// The same for a place that was already added.
    pub async fn offers_at(&self, id: &PlaceId) -> Result<Vec<Offer>, WeatherError> {
        let place = self.place(id)?;
        Ok(self.offers(&place.spot).await.0)
    }

    pub async fn lockers(&self, spot: &Spot, words: &str) -> Result<Vec<Station>, WeatherError> {
        self.ports.providers.lockers(spot, words.trim()).await
    }

    pub async fn lockers_at(
        &self,
        id: &PlaceId,
        words: &str,
    ) -> Result<Vec<Station>, WeatherError> {
        let place = self.place(id)?;
        self.lockers(&place.spot, words).await
    }

    /// Adds a place and asks about it at once.
    pub async fn add(&self, spot: Spot, sources: Sources) -> Result<PlaceId, WeatherError> {
        let place = Place {
            id: PlaceId::next(lock(&self.kept).states.keys()),
            spot: spot.checked()?,
            sources,
        };
        self.ports.store.keep(&place).await?;
        let id = place.id.clone();
        let state = State::new(place, History::default());
        lock(&self.kept).states.insert(id.clone(), state);
        self.ask_what_is_due().await;
        self.tell();
        Ok(id)
    }

    pub async fn rename(&self, id: &PlaceId, name: &str) -> Result<(), WeatherError> {
        let mut place = self.place(id)?;
        place.rename(name)?;
        self.keep(place, None).await
    }

    /// Takes another provider for one kind of information, or none.
    pub async fn choose(
        &self,
        id: &PlaceId,
        subject: Subject,
        source: Option<Source>,
    ) -> Result<(), WeatherError> {
        let mut place = self.place(id)?;
        match source {
            Some(source) if !source.provider.covers(subject, &place.spot) => {
                return Err(DomainError::NotGiven.into());
            }
            Some(source) => place.sources.choose(subject, source)?,
            None => place.sources.leave_out(subject),
        }
        self.keep(place, Some(subject)).await?;
        self.ask_what_is_due().await;
        self.tell();
        Ok(())
    }

    async fn keep(&self, place: Place, changed: Option<Subject>) -> Result<(), WeatherError> {
        self.ports.store.keep(&place).await?;
        if let Some(state) = lock(&self.kept).states.get_mut(&place.id) {
            state.place = place;
            if let Some(subject) = changed {
                state.forget(subject);
            }
        }
        self.tell();
        Ok(())
    }

    pub async fn forget(&self, id: &PlaceId) -> Result<(), WeatherError> {
        self.place(id)?;
        self.ports.store.forget(id).await?;
        lock(&self.kept).states.remove(id);
        self.tell();
        Ok(())
    }

    /// A sensor of the home changed, or is gone when there is none.
    pub fn sense(&self, id: &str, sensor: Option<HomeSensor>) {
        let now = self.now();
        {
            let mut kept = lock(&self.kept);
            let before = kept.sensors.remove(id);
            if before == sensor {
                kept.sensors.extend(before.map(|one| (id.to_owned(), one)));
                return;
            }
            kept.sensors.extend(sensor.map(|one| (id.to_owned(), one)));
            for state in kept.states.values_mut() {
                let source = state.place.sources.of(Subject::Now);
                let is_this = source.is_some_and(|source| {
                    let station = source.station.as_ref();
                    source.provider == Provider::Home && station.is_some_and(|one| one.id == id)
                });
                if is_this {
                    state.due.insert(Subject::Now, now);
                }
            }
        }
        self.tell();
    }

    /// Asks everybody whose time has come, all at once.
    pub async fn ask_what_is_due(&self) {
        let now = self.now();
        let mut due = Vec::new();
        for state in lock(&self.kept).states.values_mut() {
            for (subject, source) in state.place.sources.iter() {
                if state.due.get(&subject).is_none_or(|at| *at <= now) {
                    due.push((state.place.clone(), subject, source.clone()));
                }
            }
            for (_, subject, _) in due.iter().filter(|(place, ..)| place.id == state.place.id) {
                state.due.insert(*subject, now + AGAIN);
            }
        }
        if due.is_empty() {
            return;
        }
        let answers = due.iter().map(|(place, subject, source)| async move {
            let answer = self.ask(&place.spot, *subject, source).await;
            self.take(&place.id, *subject, source, answer);
        });
        futures::future::join_all(answers).await;
        self.keep_histories(due.iter().map(|(place, ..)| &place.id))
            .await;
        self.tell();
    }

    async fn keep_histories(&self, ids: impl Iterator<Item = &PlaceId>) {
        for id in ids.collect::<BTreeSet<_>>() {
            let state = lock(&self.kept).states.get(id).cloned();
            let Some(state) = state else {
                continue;
            };
            let kept = self.ports.store.keep_history(id, &state.history).await;
            if let Err(error) = kept {
                tracing::warn!(%error, "the history was not kept");
            }
        }
    }

    async fn ask(&self, spot: &Spot, subject: Subject, source: &Source) -> Answer {
        let providers = &self.ports.providers;
        match subject {
            Subject::Now if source.provider == Provider::Home => {
                Answer::Now(self.read_sensor(source))
            }
            Subject::Now => Answer::Now(providers.now(spot, source).await),
            Subject::Forecast => Answer::Forecast(providers.forecast(spot, source).await),
            Subject::Air => Answer::Air(providers.air(spot, source).await),
            Subject::Warnings => Answer::Warnings(providers.warnings(spot, source).await),
        }
    }

    fn read_sensor(&self, source: &Source) -> Result<Now, WeatherError> {
        let kept = lock(&self.kept);
        let id = source.station.as_ref().map_or("", |station| &station.id);
        let sensor = kept.sensors.get(id).ok_or(WeatherError::Unreachable)?;
        Ok(Now {
            at: self.now(),
            temperature: sensor.temperature.ok_or(WeatherError::NoData)?,
            humidity: sensor.humidity,
            pressure: None,
            wind: None,
        })
    }

    /// Writes an answer down, unless the person chose somebody else in the meantime.
    fn take(&self, id: &PlaceId, subject: Subject, source: &Source, answer: Answer) {
        let now = self.now();
        let (period, kept_for) = pace(subject);
        let mut kept = lock(&self.kept);
        let Some(state) = kept.states.get_mut(id) else {
            return;
        };
        if state.place.sources.of(subject) != Some(source) {
            return;
        }
        match answer {
            Answer::Now(answer) => {
                if let Ok(weather) = &answer {
                    state.history.note(weather);
                }
                state.now.take(answer, now, kept_for);
            }
            Answer::Air(answer) => {
                if let Ok(air) = &answer {
                    state.history.note_air(air);
                }
                state.air.take(answer, now, kept_for);
            }
            Answer::Forecast(answer) => state.forecast.take(answer, now, kept_for),
            Answer::Warnings(answer) => state.warnings.take(answer, now, kept_for),
        }
        let next = if let Some(error) = state.trouble(subject) {
            let provider = source.provider.name();
            tracing::warn!(provider, subject = subject.name(), %error, "no new answer");
            AGAIN
        } else {
            period
        };
        state.due.insert(subject, now + next);
    }
}

#[cfg(test)]
#[path = "weather_tests.rs"]
mod tests;
