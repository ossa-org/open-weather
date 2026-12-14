use std::sync::atomic::Ordering;

use super::*;
use crate::testing::{FakeWorld, source, spot};

async fn home() -> (Arc<FakeWorld>, Arc<Weather>, PlaceId) {
    let world = Arc::new(FakeWorld::default());
    let weather = Weather::start(world.ports()).await.expect("start");
    let (_, sources) = weather.offers(&spot("Dom")).await;
    let id = weather.add(spot("Dom"), sources).await.expect("add");
    (world, weather, id)
}

fn only(weather: &Weather) -> State {
    weather.states().pop().expect("a place")
}

#[tokio::test(start_paused = true)]
async fn a_new_place_is_known_at_once_and_after_a_restart() {
    let (world, weather, _) = home().await;
    let state = only(&weather);
    assert_eq!(state.now.value.expect("now").temperature, -1.2);
    assert!(state.forecast.value.is_some() && state.air.value.is_some());
    assert_eq!(state.warnings.value.expect("warnings").len(), 1);
    assert_eq!(state.history.moments().len(), 1);
    weather.stop();
    let again = Weather::start(world.ports()).await.expect("start");
    assert_eq!(only(&again).place, state.place);
    assert_eq!(only(&again).history, state.history);
}

#[tokio::test(start_paused = true)]
async fn each_kind_is_asked_for_at_its_own_pace() {
    let (world, weather, _) = home().await;
    weather.stop();
    let asked = || world.asked.swap(0, Ordering::Relaxed);
    assert_eq!(asked(), 4);
    weather.ask_what_is_due().await;
    assert_eq!(asked(), 0);
    world.pass(11 * MINUTE);
    weather.ask_what_is_due().await;
    assert_eq!(asked(), 1);
    world.pass(20 * MINUTE);
    weather.ask_what_is_due().await;
    assert_eq!(asked(), 4);
}

#[tokio::test(start_paused = true)]
async fn an_old_answer_outlives_a_short_silence_and_not_a_long_one() {
    let (world, weather, _) = home().await;
    weather.stop();
    world.fail(Some(WeatherError::Unreachable));
    world.pass(11 * MINUTE);
    weather.ask_what_is_due().await;
    let state = only(&weather);
    assert!(state.now.value.is_some());
    assert_eq!(
        state.trouble(Subject::Now),
        Some(&WeatherError::Unreachable)
    );
    assert_eq!(state.trouble(Subject::Forecast), None);
    world.pass(4 * 60 * MINUTE);
    weather.ask_what_is_due().await;
    let state = only(&weather);
    assert!(state.now.value.is_none());
    assert!(state.forecast.value.is_some());
    for subject in Subject::ALL {
        assert!(state.trouble(subject).is_some());
    }
    world.fail(None);
    world.pass(AGAIN);
    weather.ask_what_is_due().await;
    assert_eq!(only(&weather).trouble(Subject::Now), None);
}

#[tokio::test(start_paused = true)]
async fn another_provider_answers_right_after_it_is_chosen() {
    let (_, weather, id) = home().await;
    let met = Source {
        provider: Provider::MetNorway,
        station: None,
    };
    let chosen = weather.choose(&id, Subject::Now, Some(met)).await;
    chosen.expect("choose");
    assert_eq!(only(&weather).now.value.expect("now").temperature, 3.0);
    weather
        .choose(&id, Subject::Air, None)
        .await
        .expect("leave out");
    assert!(only(&weather).air.value.is_none());
    let gios = source(Provider::Gios, "530");
    let wrong = weather.choose(&id, Subject::Forecast, Some(gios)).await;
    assert!(matches!(wrong, Err(WeatherError::Domain(_))));
}

#[tokio::test(start_paused = true)]
async fn a_polish_provider_is_not_chosen_abroad() {
    let world = Arc::new(FakeWorld::default());
    let weather = Weather::start(world.ports()).await.expect("start");
    let mut paris = spot("Paris");
    paris.country = Some("FR".to_owned());
    let id = weather.add(paris, Sources::default()).await.expect("add");
    let gios = source(Provider::Gios, "530");
    let chosen = weather.choose(&id, Subject::Air, Some(gios)).await;
    assert_eq!(chosen, Err(DomainError::NotGiven.into()));
}

#[tokio::test(start_paused = true)]
async fn a_sensor_of_the_home_tells_the_weather() {
    let (world, weather, id) = home().await;
    weather.stop();
    let sensor = |temperature: f64| HomeSensor {
        id: "open-hue/balcony".to_owned(),
        name: "Balcony".to_owned(),
        temperature: Some(temperature),
        humidity: None,
    };
    weather.sense("open-hue/balcony", Some(sensor(2.5)));
    let (offers, suggested) = weather.offers(&spot("Dom")).await;
    let own = offers.into_iter().map(|offer| offer.source);
    let own = own
        .into_iter()
        .find(|source| source.provider == Provider::Home)
        .expect("own sensor");
    assert_ne!(
        suggested.of(Subject::Now).expect("now").provider,
        Provider::Home
    );
    weather
        .choose(&id, Subject::Now, Some(own))
        .await
        .expect("choose");
    assert_eq!(only(&weather).now.value.expect("now").temperature, 2.5);
    weather.sense("open-hue/balcony", Some(sensor(4.0)));
    weather.sense("open-hue/balcony", Some(sensor(4.0)));
    weather.ask_what_is_due().await;
    assert_eq!(only(&weather).now.value.expect("now").temperature, 4.0);
    weather.sense("open-hue/balcony", None);
    world.pass(1);
    weather.ask_what_is_due().await;
    assert_eq!(
        only(&weather).trouble(Subject::Now),
        Some(&WeatherError::Unreachable)
    );
    assert!(weather.sensors().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_place_is_renamed_and_forgotten() {
    let (world, weather, id) = home().await;
    let mut changes = weather.changes();
    weather.rename(&id, "Działka").await.expect("rename");
    assert!(changes.try_recv().is_ok());
    assert_eq!(only(&weather).place.spot.name, "Działka");
    assert!(weather.rename(&id, " ").await.is_err());
    weather.forget(&id).await.expect("forget");
    assert!(weather.states().is_empty());
    assert_eq!(weather.forget(&id).await, Err(WeatherError::NotFound));
    assert!(weather.offers_at(&id).await.is_err());
    assert!(world.ports().store.places().await.expect("all").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_search_waits_for_two_letters() {
    let (_, weather, id) = home().await;
    assert!(weather.find(" a ", "en").await.expect("find").is_empty());
    assert_eq!(weather.find("Łódź", "pl").await.expect("find").len(), 1);
    assert_eq!(weather.lockers_at(&id, "").await.expect("lockers").len(), 1);
    assert_eq!(weather.offers_at(&id).await.expect("offers").len(), 4);
}

#[tokio::test(start_paused = true)]
async fn places_from_a_backup_replace_the_others() {
    let (world, weather, id) = home().await;
    let store = world.ports().store;
    store.forget(&id).await.expect("forget");
    weather.reload().await.expect("reload");
    assert!(weather.states().is_empty());
}

#[test]
fn every_trouble_has_a_code() {
    let all = [
        WeatherError::Domain(DomainError::BadName),
        WeatherError::NotFound,
        WeatherError::Unreachable,
        WeatherError::NoData,
        WeatherError::Nonsense,
        WeatherError::Store("full".to_owned()),
    ];
    let codes: std::collections::BTreeSet<_> = all.iter().map(WeatherError::code).collect();
    assert_eq!(codes.len(), all.len());
}
