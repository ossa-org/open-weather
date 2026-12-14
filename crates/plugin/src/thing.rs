use open_home_plugin::protocol::{
    EventSpec, Kind, Property, Schema, Thing, WidgetSize, WidgetSpec,
};
use open_weather_app::State;
use open_weather_domain::{Provider, Subject, in_force};

use crate::plugin::warning_schema;

/// The event of a new warning.
pub const WARNING: &str = "warning";

const LEVELS: [(&str, &str); 6] = [
    ("very-good", "Very good"),
    ("good", "Good"),
    ("moderate", "Moderate"),
    ("sufficient", "Sufficient"),
    ("bad", "Bad"),
    ("very-bad", "Very bad"),
];

/// A place as the portal sees it. It has only what its providers can tell.
pub fn describe(state: &State, now: i64) -> Thing {
    let place = &state.place;
    let has = |subject| place.sources.of(subject).is_some();
    let is_known = state.now.value.is_some()
        || state.air.value.is_some()
        || state.forecast.value.is_some()
        || state.warnings.value.is_some();
    let mut thing = Thing::new(place.id.as_str(), &place.spot.name)
        .is(Kind::SENSOR)
        .available(is_known)
        .view(format!("/?place={}", place.id.as_str()));
    if has(Subject::Now) {
        thing = with_now(thing, state);
    }
    if has(Subject::Air) {
        thing = with_air(thing, state);
    }
    if has(Subject::Warnings) {
        let warnings = state.warnings.value.as_deref().unwrap_or_default();
        let count = in_force(warnings, now).len();
        let property = Property::new(Schema::number(0.0, 50.0)).titled("Warnings");
        let event = EventSpec::new("New warning").data(warning_schema());
        thing = thing
            .property("warnings", property, count)
            .event(WARNING, event);
    }
    with_widgets(thing, state)
}

fn with_now(thing: Thing, state: &State) -> Thing {
    let now = state.now.value.as_ref();
    let tenths = |value: f64| (value * 10.0).round() / 10.0;
    let temperature = Property::new(Schema::number(-90.0, 60.0))
        .titled("Temperature")
        .unit("°C");
    let mut thing = thing.property(
        "temperature",
        temperature,
        now.map(|now| tenths(now.temperature)),
    );
    if let Some(humidity) = now.and_then(|now| now.humidity) {
        let property = Property::new(Schema::number(0.0, 100.0))
            .titled("Humidity")
            .unit("%");
        thing = thing.property("humidity", property, humidity.round().clamp(0.0, 100.0));
    }
    if let Some(pressure) = now.and_then(|now| now.pressure) {
        let property = Property::new(Schema::number(850.0, 1100.0))
            .titled("Pressure")
            .unit("hPa");
        thing = thing.property("pressure", property, pressure.round().clamp(850.0, 1100.0));
    }
    if let Some(wind) = now.and_then(|now| now.wind) {
        let property = Property::new(Schema::number(0.0, 500.0))
            .titled("Wind")
            .unit("km/h");
        thing = thing.property("wind", property, wind.speed.round().clamp(0.0, 500.0));
    }
    thing
}

fn with_air(thing: Thing, state: &State) -> Thing {
    let air = state.air.value.as_ref();
    let level = air.and_then(|air| air.level(state.place.spot.scale()));
    let quality = Property::new(Schema::named_choice(LEVELS)).titled("Air");
    let mut thing = thing.property("air", quality, level.map(|level| level.name()));
    for (name, title, value) in [
        ("pm25", "PM2.5", air.and_then(|air| air.pm25)),
        ("pm10", "PM10", air.and_then(|air| air.pm10)),
    ] {
        if let Some(value) = value {
            let property = Property::new(Schema::number(0.0, 2000.0))
                .titled(title)
                .unit("µg/m³");
            thing = thing.property(name, property, value.round().clamp(0.0, 2000.0));
        }
    }
    thing
}

/// Only the widgets that the providers of the place have something for.
fn with_widgets(mut thing: Thing, state: &State) -> Thing {
    use WidgetSize::{Large, Mini, Small, Wide};

    let sources = &state.place.sources;
    let has = |subject| sources.of(subject).is_some();
    let has_wind = sources.of(Subject::Now).is_some_and(|source| {
        matches!(
            source.provider,
            Provider::Imgw | Provider::OpenMeteo | Provider::MetNorway
        )
    });
    let (now, air) = (has(Subject::Now), has(Subject::Air));
    let (forecast, warnings) = (has(Subject::Forecast), has(Subject::Warnings));
    let offers: [(&str, bool, &str, &[WidgetSize], &str); 11] = [
        ("outside", now, "Outside", &[Small, Mini], "How warm it is"),
        (
            "day",
            now,
            "Last 24 hours",
            &[Wide],
            "The temperature of the last day",
        ),
        (
            "all",
            now,
            "Weather",
            &[Large],
            "Everything about the place at once",
        ),
        (
            "airing",
            now,
            "Airing",
            &[Wide],
            "Whether to open the windows",
        ),
        (
            "wind",
            has_wind,
            "Wind",
            &[Small],
            "How strong it is and where it comes from",
        ),
        (
            "air",
            air,
            "Air",
            &[Small, Mini, Wide],
            "Dust in the air and what it means",
        ),
        ("hours", forecast, "Hours", &[Wide], "The next six hours"),
        ("days", forecast, "Days", &[Wide], "The next five days"),
        (
            "rain",
            forecast,
            "Rain and snow",
            &[Small],
            "When it starts and when it stops",
        ),
        (
            "warning",
            warnings,
            "Warning",
            &[Wide, Mini],
            "The most serious warning",
        ),
        ("sun", true, "Sun", &[Mini], "The next sunrise or sunset"),
    ];
    let id = state.place.id.as_str();
    for (name, is_offered, title, sizes, about) in offers {
        if is_offered {
            let view = format!("/?place={id}&widget={name}");
            thing = thing.widget(name, WidgetSpec::new(title, view, sizes).description(about));
        }
    }
    thing
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use open_home_plugin::testing::check;
    use open_weather_app::Weather;
    use open_weather_app::testing::{EVENING, FakeWorld, source, spot};
    use open_weather_domain::Sources;

    use super::*;

    async fn thing(sources: Sources) -> Thing {
        let world = Arc::new(FakeWorld::default());
        let weather = Weather::start(world.ports()).await.expect("start");
        weather.add(spot("Dom"), sources).await.expect("add");
        let thing = describe(&weather.states()[0], EVENING);
        check(&thing);
        thing
    }

    async fn suggested() -> Sources {
        let world = Arc::new(FakeWorld::default());
        let weather = Weather::start(world.ports()).await.expect("start");
        weather.offers(&spot("Dom")).await.1
    }

    #[tokio::test]
    async fn a_place_with_everything_has_every_widget() {
        let thing = thing(suggested().await).await;
        assert_eq!(thing.values["temperature"], -1.2);
        assert_eq!(thing.values["air"], "good");
        assert_eq!(thing.values["warnings"], 1);
        assert_eq!(thing.values["wind"], 14.0);
        assert_eq!(thing.widgets.len(), 11);
        assert!(thing.events.contains_key(WARNING));
    }

    #[tokio::test]
    async fn what_nobody_tells_is_not_offered() {
        let mut sources = Sources::default();
        let locker = source(Provider::InPost, "WAW01X");
        sources.choose(Subject::Now, locker).expect("choose");
        let thing = thing(sources).await;
        let widgets: Vec<_> = thing.widgets.keys().map(String::as_str).collect();
        assert_eq!(widgets, ["airing", "all", "day", "outside", "sun"]);
        assert!(!thing.values.contains_key("air"));
    }

    #[tokio::test]
    async fn a_place_without_providers_still_has_the_sun() {
        let thing = thing(Sources::default()).await;
        assert!(!thing.available);
        assert_eq!(thing.widgets.keys().collect::<Vec<_>>(), ["sun"]);
    }
}
