//! What the page is told about a place.

use open_weather_app::{Reading, State};
use open_weather_domain::{
    Advice, Air, History, Hour, Now, Offer, Outlook, Reason, Scale, Source, Spot, Subject, SunTurn,
    Trend, WHO_PM10, WHO_PM25, airing, days, in_force, is_up, next_turn, outlook,
};
use serde_json::{Map, Value, json};

const HOURS_SHOWN: usize = 48;

pub fn source(subject: Subject, source: &Source) -> Value {
    let station = source.station.as_ref();
    json!({
        "provider": source.provider.name(),
        "title": source.provider.title(),
        "isModel": source.provider.is_model(subject),
        "station": station.map(|one| json!({
            "id": one.id,
            "name": one.name,
            "distance": one.distance,
        })),
    })
}

pub fn offers(offers: &[Offer]) -> Value {
    let mut all = Map::new();
    for subject in Subject::ALL {
        let of = offers.iter().filter(|offer| offer.subject == subject);
        let of: Vec<_> = of.map(|offer| source(subject, &offer.source)).collect();
        all.insert(subject.name().to_owned(), of.into());
    }
    all.into()
}

/// Everything about a place but where it is.
pub fn state(state: &State, now: i64) -> Value {
    let spot = &state.place.spot;
    let mut sources = Map::new();
    for (subject, one) in state.place.sources.iter() {
        let mut shown = source(subject, one);
        let trouble = state.trouble(subject);
        shown["trouble"] = trouble.map(|error| error.code()).into();
        sources.insert(subject.name().to_owned(), shown);
    }
    let warnings = state.warnings.value.as_deref().unwrap_or_default();
    let warnings = in_force(warnings, now).into_iter().map(|one| {
        json!({
            "hazard": one.hazard.map(|hazard| hazard.name()),
            "title": one.title,
            "text": one.text,
            "degree": one.degree,
            "chance": one.chance,
            "from": one.from,
            "until": one.until,
        })
    });
    json!({
        "id": state.place.id.as_str(),
        "name": spot.name,
        "zone": spot.zone,
        "sources": sources,
        "now": state.now.value.as_ref().map(|one| weather(one, &state.history, now)),
        "air": state.air.value.as_ref().map(|one| air(one, spot.scale(), &state.history, now)),
        "airing": state.now.value.as_ref().map(|one| advice(one, &state.air, spot.scale())),
        "forecast": forecast(state, now),
        "warnings": warnings.collect::<Vec<_>>(),
        "sun": sun(spot, now),
        "history": history(&state.history, now),
    })
}

fn weather(one: &Now, history: &History, now: i64) -> Value {
    let trend = history.pressure_trend(now).map(|trend| match trend {
        Trend::Rising => "rising",
        Trend::Steady => "steady",
        Trend::Falling => "falling",
    });
    json!({
        "at": one.at,
        "temperature": one.temperature,
        "humidity": one.humidity,
        "pressure": one.pressure,
        "trend": trend,
        "wind": one.wind.map(|wind| json!({ "speed": wind.speed, "from": wind.from })),
    })
}

/// How many times over the norm is counted from the mean of a day, or from now while there is no
/// such mean yet.
fn air(one: &Air, scale: Scale, history: &History, now: i64) -> Value {
    let fine = history.mean(now, |moment| moment.pm25).or(one.pm25);
    let coarse = history.mean(now, |moment| moment.pm10).or(one.pm10);
    json!({
        "at": one.at,
        "level": one.level(scale).map(|level| level.name()),
        "pm25": one.pm25,
        "pm10": one.pm10,
        "overNorm": {
            "pm25": fine.map(|value| value / WHO_PM25),
            "pm10": coarse.map(|value| value / WHO_PM10),
        },
    })
}

fn advice(one: &Now, air: &Reading<Air>, scale: Scale) -> Value {
    let airing = airing(one, air.value.as_ref().and_then(|air| air.level(scale)));
    json!({
        "advice": match airing.advice {
            Advice::Open => "open",
            Advice::Briefly => "briefly",
            Advice::KeepShut => "keep-shut",
        },
        "reason": match airing.reason {
            Reason::CleanAir => "clean-air",
            Reason::DirtyAir => "dirty-air",
            Reason::Cold => "cold",
            Reason::Heat => "heat",
        },
        "humidity": airing.humidity,
    })
}

/// The parts of the forecast that are not over.
pub(crate) fn ahead(state: &State, now: i64) -> Vec<Hour> {
    let all = state.forecast.value.iter().flatten();
    all.filter(|one| one.at + i64::from(one.hours) * 3600 > now)
        .copied()
        .collect()
}

fn forecast(state: &State, now: i64) -> Value {
    let spot = &state.place.spot;
    if state.forecast.value.is_none() {
        return Value::Null;
    }
    let left = ahead(state, now);
    let hours = left.iter().take(HOURS_SHOWN).map(|one| {
        json!({
            "at": one.at,
            "hours": one.hours,
            "temperature": one.temperature,
            "rain": one.rain,
            "chance": one.chance,
            "sky": one.sky.name(),
            "isDay": is_up(spot.position, one.at + 1800),
        })
    });
    let days = days(&left, &spot.zone).unwrap_or_default();
    let days = days.iter().map(|day| {
        json!({
            "date": day.date,
            "low": day.low,
            "high": day.high,
            "rain": day.rain,
            "sky": day.sky.name(),
        })
    });
    let (change, at, sky) = match outlook(&left) {
        Outlook::Dry => ("dry", None, None),
        Outlook::Starts { at, sky } => ("starts", Some(at), Some(sky)),
        Outlook::Stops { at, sky } => ("stops", Some(at), Some(sky)),
        Outlook::Lasts { sky } => ("lasts", None, Some(sky)),
    };
    json!({
        "hours": hours.collect::<Vec<_>>(),
        "days": days.collect::<Vec<_>>(),
        "outlook": { "change": change, "at": at, "sky": sky.map(|sky| sky.name()) },
    })
}

fn sun(spot: &Spot, now: i64) -> Value {
    let turn = next_turn(spot.position, now).map(|(turn, at)| {
        let turn = match turn {
            SunTurn::Rise => "rise",
            SunTurn::Set => "set",
        };
        json!({ "turn": turn, "at": at })
    });
    json!({ "isUp": is_up(spot.position, now), "next": turn })
}

fn history(history: &History, now: i64) -> Value {
    let hours = history.day(now).filter_map(|one| {
        let temperature = one.temperature?;
        Some(json!({ "at": one.at, "temperature": temperature }))
    });
    hours.collect()
}
