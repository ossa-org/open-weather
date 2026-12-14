use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde_json::{Value, json};

use crate::{LOCKER, PLAIN_LOCKER};

const HOUR: i64 = 3600;
const TEMPERATURES: [f64; 24] = [
    -1.2, -1.4, -1.7, -2.0, -2.4, -2.9, -3.3, -3.6, -3.4, -2.8, -1.9, -0.8, 0.4, 1.2, 1.6, 1.4,
    0.8, 0.1, -0.4, -0.7, -0.9, -1.0, -1.1, -1.2,
];
const SNOW: [f64; 12] = [0.0, 0.0, 0.0, 0.3, 0.6, 1.1, 1.2, 0.9, 0.7, 0.4, 0.1, 0.0];

fn this_hour() -> i64 {
    let now = Timestamp::now().as_second();
    now - now.rem_euclid(HOUR)
}

fn local(seconds_ago: i64) -> String {
    written(&TimeZone::get("Europe/Warsaw").expect("zone"), seconds_ago)
}

fn written(zone: &TimeZone, seconds_ago: i64) -> String {
    let at = Timestamp::now() - seconds_ago.seconds();
    at.to_zoned_datetime(zone.clone())
        .strftime("%Y-%m-%d %H:%M:%S")
        .to_string()
}

fn at_hour(after: i64) -> (f64, f64, u8) {
    let temperature = TEMPERATURES[(after.rem_euclid(24)) as usize] + (after / 24) as f64;
    let snow = usize::try_from(after).ok().and_then(|at| SNOW.get(at));
    let snow = snow.copied().unwrap_or(0.0);
    let code = match after {
        _ if snow > 0.0 => 73,
        0..24 => 3,
        24..48 => 2,
        48..72 => 0,
        72..96 => 61,
        _ => 45,
    };
    let rain = if code == 61 { 0.4 } else { snow };
    (temperature, rain, code)
}

pub fn open_meteo_now() -> Value {
    json!({ "current": {
        "time": Timestamp::now().as_second(),
        "temperature_2m": -0.5,
        "relative_humidity_2m": 89,
        "pressure_msl": 1020.9,
        "wind_speed_10m": 13.3,
        "wind_direction_10m": 280,
    }})
}

pub fn open_meteo_hours() -> Value {
    let hours: Vec<_> = (-5..163).collect();
    let of = |part: &dyn Fn(i64) -> Value| hours.iter().map(|after| part(*after)).collect();
    let time: Value = of(&|after| json!(this_hour() + after * HOUR));
    let temperature: Value = of(&|after| json!(at_hour(after).0));
    let rain: Value = of(&|after| json!(at_hour(after).1));
    let code: Value = of(&|after| json!(at_hour(after).2));
    let chance: Value = of(&|after| json!(if at_hour(after).1 > 0.0 { 70 } else { 10 }));
    json!({ "hourly": {
        "time": time,
        "temperature_2m": temperature,
        "precipitation": rain,
        "precipitation_probability": chance,
        "weather_code": code,
    }})
}

pub fn open_meteo_air(without_dust: bool) -> Value {
    let dust = |value: f64| if without_dust { 0.0 } else { value };
    json!({ "current": {
        "time": Timestamp::now().as_second(),
        "pm2_5": dust(12.0),
        "pm10": dust(18.0),
    }})
}

struct Abroad {
    name: &'static str,
    latitude: f64,
    longitude: f64,
    code: &'static str,
    country: &'static str,
    region: &'static str,
    zone: &'static str,
}

const fn abroad(
    name: &'static str,
    (latitude, longitude): (f64, f64),
    (code, country): (&'static str, &'static str),
    region: &'static str,
    zone: &'static str,
) -> Abroad {
    Abroad {
        name,
        latitude,
        longitude,
        code,
        country,
        region,
        zone,
    }
}

const ABROAD: [Abroad; 5] = [
    abroad(
        "Paris",
        (48.85341, 2.3488),
        ("FR", "France"),
        "Île-de-France",
        "Europe/Paris",
    ),
    abroad(
        "Buffalo",
        (42.88645, -78.87837),
        ("US", "United States"),
        "New York",
        "America/New_York",
    ),
    abroad(
        "Ottawa",
        (45.41117, -75.69812),
        ("CA", "Canada"),
        "Ontario",
        "America/Toronto",
    ),
    abroad(
        "Dresden",
        (51.05089, 13.73832),
        ("DE", "Germany"),
        "Saxony",
        "Europe/Berlin",
    ),
    abroad(
        "Bergen",
        (60.39299, 5.32415),
        ("NO", "Norway"),
        "Vestland",
        "Europe/Oslo",
    ),
];

fn moment(hours: i64) -> String {
    let at = Timestamp::now() + hours.hours();
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn american_alerts() -> Value {
    let alert = |event: &str, category: &str, severity: &str| {
        json!({ "properties": {
            "event": event,
            "category": category,
            "severity": severity,
            "description": "* WHAT...Heavy lake effect snow\nexpected.",
            "effective": moment(-1),
            "onset": moment(4),
            "expires": moment(8),
            "ends": moment(30),
        }})
    };
    json!({ "type": "FeatureCollection", "features": [
        alert("Lake Effect Snow Warning", "Met", "Severe"),
        alert("911 Telephone Outage", "Infra", "Severe"),
    ]})
}

pub fn canadian_alerts() -> Value {
    let alert = |name: &str, status: &str, colour: Option<&str>| {
        json!({ "geometry": null, "properties": {
            "alert_name_en": name,
            "alert_type": "warning",
            "risk_colour_en": colour,
            "status_en": status,
            "alert_text_en": "Ice build-up is expected.",
            "publication_datetime": moment(-1),
            "validity_datetime": moment(3),
            "event_end_datetime": moment(20),
            "expiration_datetime": moment(12),
        }})
    };
    json!({ "type": "FeatureCollection", "features": [
        alert("freezing rain warning", "issued", Some("orange")),
        alert("wind warning", "ended", Some("yellow")),
        alert("arctic outflow warning", "continued", None),
    ]})
}

pub fn german_alerts() -> Value {
    json!({ "alerts": [{
        "effective": moment(-1),
        "onset": moment(2),
        "expires": moment(14),
        "severity": "moderate",
        "event_en": "significant icy surfaces",
        "event_de": "MARKANTE GLÄTTE",
        "description_de": "Es besteht erhöhte Glättegefahr durch gefrierenden Regen.",
    }]})
}

pub fn norwegian_alerts() -> Value {
    json!({ "lang": "en", "type": "FeatureCollection", "features": [{
        "type": "Feature",
        "when": { "interval": [moment(1), moment(16)] },
        "properties": {
            "event": "gale",
            "eventAwarenessName": "Gale",
            "awareness_level": "4; red; Extreme",
            "description": "South gale on the coast.",
        },
    }]})
}

/// Two towns share the name, as towns in Poland like to do.
pub fn places(name: &str, language: &str) -> Value {
    let is_polish = language == "pl";
    let town = |id: u64, latitude: f64, longitude: f64, region: &str, county: &str| {
        let (region, county) = if is_polish {
            (format!("Województwo {region}"), format!("Powiat {county}"))
        } else {
            (region.to_owned(), county.to_owned())
        };
        json!({
            "id": id,
            "name": name,
            "latitude": latitude,
            "longitude": longitude,
            "elevation": 90.0,
            "country_code": "PL",
            "country": if is_polish { "Polska" } else { "Poland" },
            "admin1": region,
            "admin2": county,
            "timezone": "Europe/Warsaw",
        })
    };
    if let Some(abroad) = ABROAD.iter().find(|one| one.name == name) {
        return json!({ "results": [{
            "id": 3,
            "name": abroad.name,
            "latitude": abroad.latitude,
            "longitude": abroad.longitude,
            "country_code": abroad.code,
            "country": abroad.country,
            "admin1": abroad.region,
            "admin2": abroad.name,
            "timezone": abroad.zone,
        }]});
    }
    match name {
        "Nowhere" => json!({ "generationtime_ms": 0.1 }),
        _ => json!({ "results": [
            town(1, 52.30376, 21.16018, "mazowieckie", "wołomiński"),
            town(2, 53.59645, 21.03438, "warmińsko-mazurskie", "szczycieński"),
        ]}),
    }
}

pub fn met_norway() -> Value {
    let moments: Vec<_> = (0..48)
        .chain((48..150).step_by(6))
        .map(|after| {
            let (temperature, rain, code) = at_hour(after);
            let symbol = match code {
                73 => "snow",
                61 => "rain",
                45 => "fog",
                0 => "clearsky_day",
                2 => "partlycloudy_night",
                _ => "cloudy",
            };
            let next = json!({
                "summary": { "symbol_code": symbol },
                "details": {
                    "precipitation_amount": rain,
                    "air_temperature_min": temperature - 1.0,
                    "air_temperature_max": temperature + 1.0,
                },
            });
            let part = if after < 48 {
                "next_1_hours"
            } else {
                "next_6_hours"
            };
            let at = Timestamp::from_second(this_hour() + after * HOUR).expect("time");
            let mut data = json!({ "instant": { "details": {
                "air_temperature": temperature,
                "relative_humidity": 91.1,
                "air_pressure_at_sea_level": 1020.7,
                "wind_speed": 4.0,
                "wind_from_direction": 273.9,
            }}});
            data[part] = next;
            json!({ "time": at.to_string(), "data": data })
        })
        .collect();
    json!({ "properties": { "timeseries": moments } })
}

pub fn synop() -> Value {
    let now = ZonedDateTime::now().with_time_zone(TimeZone::UTC);
    json!({
        "id_stacji": "12375",
        "stacja": "Warszawa",
        "data_pomiaru": now.strftime("%Y-%m-%d").to_string(),
        "godzina_pomiaru": now.strftime("%-H").to_string(),
        "temperatura": "-1.2",
        "predkosc_wiatru": "4",
        "kierunek_wiatru": "280",
        "wilgotnosc_wzgledna": "91.0",
        "suma_opadu": "0.01",
        "cisnienie": "1021.1",
    })
}

pub fn warnings() -> Value {
    json!([
        {
            "id": "Sk1",
            "nazwa_zdarzenia": "Opady marznące",
            "stopien": "1",
            "prawdopodobienstwo": "80",
            "obowiazuje_od": local(-10 * HOUR),
            "obowiazuje_do": local(-19 * HOUR),
            "tresc": "Prognozowane są słabe opady marznącego deszczu powodujące gołoledź.",
            "teryt": ["1434", "1465"],
        },
        {
            "id": "Sk2",
            "nazwa_zdarzenia": "Silny wiatr",
            "stopien": "2",
            "prawdopodobienstwo": "90",
            "obowiazuje_od": local(0),
            "obowiazuje_do": local(-5 * HOUR),
            "tresc": "W górach.",
            "teryt": ["1217"],
        },
    ])
}

pub fn air_stations() -> Value {
    let station = |id: u64, name: &str, latitude: &str, longitude: &str| {
        json!({
            "Identyfikator stacji": id,
            "Nazwa stacji": name,
            "WGS84 φ N": latitude,
            "WGS84 λ E": longitude,
        })
    };
    json!({ "Lista stacji pomiarowych": [
        station(1, "Gazy", "52.30", "21.17"),
        station(2, "Bajkowa", "52.28", "21.22"),
        station(3, "Morska", "54.35", "18.65"),
    ]})
}

pub fn air_sensors(station: u64) -> Value {
    let sensor =
        |id: u64, code: &str| json!({ "Identyfikator stanowiska": id, "Wskaźnik - kod": code });
    let sensors = if station == 1 {
        vec![sensor(10, "NO2")]
    } else {
        vec![sensor(20, "PM2.5"), sensor(21, "PM10")]
    };
    json!({ "Lista stanowisk pomiarowych dla podanej stacji": sensors })
}

pub fn air_values(sensor: u64) -> Value {
    let value = if sensor == 20 { 23.0 } else { 31.0 };
    json!({ "Lista danych pomiarowych": [
        { "Data": local(0), "Wartość": null },
        { "Data": local(HOUR), "Wartość": value },
        { "Data": local(2 * HOUR), "Wartość": value + 9.0 },
    ]})
}

pub fn air_index() -> Value {
    json!({ "AqIndex": { "Wartość indeksu": 1 } })
}

fn one_locker(code: &str, street: &str, north: f64, level: Option<&str>) -> Value {
    json!({
        "name": code,
        "location": { "latitude": 52.30 + north, "longitude": 21.16 },
        "address": { "line1": street, "line2": "05-220 Zielonka" },
        "address_details": { "city": "Zielonka", "province": "mazowieckie" },
        "air_index_level": level,
    })
}

pub fn lockers() -> Value {
    json!({ "items": [
        one_locker("WAW02X", "Leśna 3", 0.015, Some("GOOD")),
        one_locker(LOCKER, "Przykładowa 12", 0.006, Some("GOOD")),
        one_locker(PLAIN_LOCKER, "Pusta 1", 0.001, None),
    ]})
}

pub fn locker(code: &str) -> Option<Value> {
    match code {
        LOCKER => Some(one_locker(LOCKER, "Przykładowa 12", 0.006, Some("GOOD"))),
        PLAIN_LOCKER => Some(one_locker(PLAIN_LOCKER, "Pusta 1", 0.001, None)),
        _ => None,
    }
}

pub fn locker_sensors() -> Value {
    json!({ "current": {
        "tillDateTime": Timestamp::now().to_string(),
        "values": [
            { "name": "PM25", "value": 21.2, "level": "GOOD" },
            { "name": "PM10", "value": 25.8, "level": "GOOD" },
            { "name": "TEMPERATURE", "value": 0.8, "level": null },
            { "name": "HUMIDITY", "value": 95.9, "level": null },
            { "name": "PRESSURE", "value": 1007.8, "level": null },
        ],
    }})
}

/// One of the sensors is broken and one hangs in a kitchen.
pub fn neighbours() -> Value {
    let report = |north: f64, indoor: u8, values: Value| {
        json!({
            "timestamp": written(&TimeZone::UTC, 60),
            "location": {
                "indoor": indoor,
                "latitude": (52.30 + north).to_string(),
                "longitude": "21.16",
            },
            "sensordatavalues": values,
        })
    };
    let air = |fine: &str, coarse: &str| {
        json!([
            { "value_type": "P1", "value": coarse },
            { "value_type": "P2", "value": fine },
        ])
    };
    json!([
        report(
            0.001,
            1,
            json!([{ "value_type": "temperature", "value": "22.0" }])
        ),
        report(
            0.008,
            0,
            json!([
                { "value_type": "temperature", "value": "-0.3" },
                { "value_type": "humidity", "value": "1.00" },
                { "value_type": "pressure_at_sealevel", "value": 102_254.06 },
            ])
        ),
        report(
            0.012,
            0,
            json!([
                { "value_type": "temperature", "value": "0.1" },
                { "value_type": "humidity", "value": "88.0" },
            ])
        ),
        report(0.02, 0, air("11.0", "17.0")),
        report(0.021, 0, air("999.9", "1999.9")),
        report(0.022, 0, air("9.0", "15.0")),
        report(0.023, 0, air("14.0", "20.0")),
    ])
}
