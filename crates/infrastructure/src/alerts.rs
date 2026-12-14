//! Warnings of weather services that answer for a position: the United States, Canada, Germany and
//! Norway.

use jiff::Timestamp;
use open_weather_app::WeatherError;
use open_weather_domain::{Hazard, Position, Warning};
use serde::Deserialize;

use crate::{Addresses, Net};

const NEARBY: f64 = 0.01;

#[derive(Deserialize)]
struct Features<P> {
    #[serde(default = "Vec::new")]
    features: Vec<Feature<P>>,
}

#[derive(Deserialize)]
struct Feature<P> {
    properties: P,
    when: Option<When>,
}

#[derive(Deserialize)]
struct When {
    interval: [Timestamp; 2],
}

#[derive(Deserialize)]
struct American {
    event: String,
    category: String,
    severity: String,
    description: Option<String>,
    effective: Timestamp,
    onset: Option<Timestamp>,
    expires: Timestamp,
    ends: Option<Timestamp>,
}

#[derive(Deserialize)]
struct Canadian {
    alert_name_en: String,
    alert_type: String,
    risk_colour_en: Option<String>,
    status_en: Option<String>,
    alert_text_en: Option<String>,
    validity_datetime: Option<Timestamp>,
    publication_datetime: Timestamp,
    event_end_datetime: Option<Timestamp>,
    expiration_datetime: Timestamp,
}

#[derive(Deserialize)]
struct Norwegian {
    event: String,
    #[serde(rename = "eventAwarenessName")]
    title: String,
    awareness_level: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct Germans {
    alerts: Vec<German>,
}

#[derive(Deserialize)]
struct German {
    event_en: Option<String>,
    event_de: Option<String>,
    description_de: Option<String>,
    severity: Option<String>,
    effective: Timestamp,
    onset: Option<Timestamp>,
    expires: Option<Timestamp>,
}

/// A service gives a warning a new number with every update. Its name and its beginning stay.
fn warning(
    name: &str,
    title: String,
    text: &str,
    degree: u8,
    from: Timestamp,
    until: Timestamp,
) -> Warning {
    Warning {
        id: format!("{title} {}", from.as_second()),
        hazard: hazard(name),
        title,
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        degree,
        chance: None,
        from: from.as_second(),
        until: until.as_second(),
    }
}

/// From the words of the Common Alerting Protocol.
fn degree(severity: &str) -> u8 {
    match severity.to_lowercase().as_str() {
        "extreme" => 3,
        "severe" => 2,
        _ => 1,
    }
}

fn degree_of_colour(colour: &str) -> u8 {
    match colour.to_lowercase().as_str() {
        "red" => 3,
        "orange" => 2,
        _ => 1,
    }
}

/// The National Weather Service of the United States.
pub async fn american(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Warning>, WeatherError> {
    let Position {
        latitude,
        longitude,
    } = position.rounded();
    let address = format!("{}/alerts/active", at.nws);
    let query = [("point", format!("{latitude},{longitude}"))];
    let found: Features<American> = net.need(&address, &query).await?;
    let found = found.features.into_iter().map(|one| one.properties);
    let warnings = found.filter(|one| one.category == "Met").map(|one| {
        warning(
            &one.event.clone(),
            one.event,
            what(one.description.as_deref().unwrap_or_default()),
            degree(&one.severity),
            one.onset.unwrap_or(one.effective),
            one.ends.unwrap_or(one.expires),
        )
    });
    Ok(warnings.collect())
}

/// Environment and Climate Change Canada. It is asked for a spot of about a kilometre.
pub async fn canadian(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Warning>, WeatherError> {
    let Position {
        latitude,
        longitude,
    } = position.rounded();
    let address = format!("{}/collections/weather-alerts/items", at.canada);
    let (north, east) = (latitude + NEARBY, longitude + NEARBY);
    let query = [
        ("f", "json".to_owned()),
        (
            "bbox",
            format!("{longitude:.2},{latitude:.2},{east:.2},{north:.2}"),
        ),
    ];
    let found: Features<Canadian> = net.need(&address, &query).await?;
    let found = found.features.into_iter().map(|one| one.properties);
    let warnings = found
        .filter(|one| one.status_en.as_deref() != Some("ended"))
        .map(|one| {
            let degree = match (one.risk_colour_en.as_deref(), one.alert_type.as_str()) {
                (Some(colour), _) => degree_of_colour(colour),
                (None, "warning") => 2,
                (None, _) => 1,
            };
            warning(
                &one.alert_name_en,
                capital(&one.alert_name_en),
                one.alert_text_en.as_deref().unwrap_or_default(),
                degree,
                one.validity_datetime.unwrap_or(one.publication_datetime),
                one.event_end_datetime.unwrap_or(one.expiration_datetime),
            )
        });
    Ok(warnings.collect())
}

/// The German weather service, as Bright Sky passes it on. Its own server sends only whole files
/// for the country.
pub async fn german(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Warning>, WeatherError> {
    let found: Option<Germans> = net
        .get(&format!("{}/alerts", at.bright_sky), &around(position))
        .await?;
    let alerts = found.map(|found| found.alerts).unwrap_or_default();
    let warnings = alerts.into_iter().filter_map(|one| {
        let name = one.event_en.unwrap_or_default();
        Some(warning(
            &name,
            german_title(one.event_de.as_ref().unwrap_or(&name)),
            one.description_de.as_deref().unwrap_or_default(),
            degree(one.severity.as_deref().unwrap_or_default()),
            one.onset.unwrap_or(one.effective),
            one.expires?,
        ))
    });
    Ok(warnings.collect())
}

/// The warnings of MET Norway. They are only for Norway, unlike its forecast.
pub async fn norwegian(
    net: &Net,
    at: &Addresses,
    position: Position,
) -> Result<Vec<Warning>, WeatherError> {
    let address = format!("{}/weatherapi/metalerts/2.0/current.json", at.met_norway);
    let [latitude, longitude] = around(position);
    let query = [latitude, longitude, ("lang", "en".to_owned())];
    let found: Features<Norwegian> = net.need(&address, &query).await?;
    let warnings = found.features.into_iter().filter_map(|one| {
        let [from, until] = one.when?.interval;
        let about = one.properties;
        let colour = about.awareness_level.split(';').nth(1).unwrap_or_default();
        Some(warning(
            &about.event,
            about.title,
            &about.description,
            degree_of_colour(colour.trim()),
            from,
            until,
        ))
    });
    Ok(warnings.collect())
}

fn around(position: Position) -> [(&'static str, String); 2] {
    let position = position.rounded();
    [
        ("lat", position.latitude.to_string()),
        ("lon", position.longitude.to_string()),
    ]
}

/// A long warning has parts, such as `* WHAT...` and `* WHERE...`. Only the first one is news here.
fn what(text: &str) -> &str {
    let Some((_, rest)) = text.split_once("* WHAT...") else {
        return text;
    };
    rest.split("\n* ").next().unwrap_or(rest)
}

/// The names come in capitals only, and a noun keeps one.
fn german_title(name: &str) -> String {
    let words = name.to_lowercase();
    let words: Vec<_> = words.split_whitespace().map(capital).collect();
    words.join(" ")
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

/// What the English name of a warning is about. An unknown one is shown as it is.
fn hazard(name: &str) -> Option<Hazard> {
    let name = format!(" {}", name.to_lowercase());
    let parts = [
        ("freezing rain", Hazard::FreezingRain),
        ("ice storm", Hazard::FreezingRain),
        ("tornado", Hazard::Tornado),
        ("hurricane force", Hazard::Wind),
        ("hurricane", Hazard::Hurricane),
        ("typhoon", Hazard::Hurricane),
        ("tropical", Hazard::Hurricane),
        ("thunder", Hazard::Thunder),
        ("lightning", Hazard::Thunder),
        ("blizzard", Hazard::Blizzard),
        ("snow squall", Hazard::Blizzard),
        ("blowing snow", Hazard::Blizzard),
        ("blowingsnow", Hazard::Blizzard),
        ("snowdrift", Hazard::Blizzard),
        ("flood", Hazard::Flood),
        ("surge", Hazard::Flood),
        ("snow", Hazard::Snow),
        ("winter", Hazard::Snow),
        ("rain", Hazard::Rain),
        ("wind", Hazard::Wind),
        ("gale", Hazard::Wind),
        ("gust", Hazard::Wind),
        ("fog", Hazard::Fog),
        (" ice", Hazard::Ice),
        (" icy", Hazard::Ice),
        (" icing", Hazard::Ice),
        ("cold", Hazard::Frost),
        ("severe frost", Hazard::Frost),
        ("freeze", Hazard::SpringFrost),
        ("frost advisory", Hazard::SpringFrost),
        ("heat", Hazard::Heat),
        ("thaw", Hazard::Thaw),
    ];
    let found = parts.into_iter().find(|(part, _)| name.contains(part));
    found.map(|(_, hazard)| hazard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_english_name_becomes_a_hazard() {
        for (name, expected) in [
            ("Ice Storm Warning", Some(Hazard::FreezingRain)),
            ("Tornado Watch", Some(Hazard::Tornado)),
            ("Hurricane Force Wind Warning", Some(Hazard::Wind)),
            ("Tropical Storm Warning", Some(Hazard::Hurricane)),
            ("Severe Thunderstorm Warning", Some(Hazard::Thunder)),
            ("snow squall warning", Some(Hazard::Blizzard)),
            ("Flash Flood Warning", Some(Hazard::Flood)),
            ("Winter Weather Advisory", Some(Hazard::Snow)),
            ("rainfall warning", Some(Hazard::Rain)),
            ("gale", Some(Hazard::Wind)),
            ("Freezing Fog Advisory", Some(Hazard::Fog)),
            ("significant icy surfaces", Some(Hazard::Ice)),
            ("Extreme Cold Warning", Some(Hazard::Frost)),
            ("Freeze Warning", Some(Hazard::SpringFrost)),
            ("Extreme Heat Warning", Some(Hazard::Heat)),
            ("frost", None),
            ("Special Weather Statement", None),
            ("Tsunami Warning", None),
        ] {
            assert_eq!(hazard(name), expected, "{name}");
        }
    }

    #[test]
    fn words_and_colours_have_a_degree() {
        assert_eq!(["Extreme", "Severe", "Moderate"].map(degree), [3, 2, 1]);
        assert_eq!(["red", "Orange", "yellow"].map(degree_of_colour), [3, 2, 1]);
        assert_eq!(capital("ölwetter"), "Ölwetter");
        assert_eq!(capital(""), "");
        assert_eq!(what("* WHAT...Snow.\n\n* WHERE...Here."), "Snow.\n");
        assert_eq!(what("Snow."), "Snow.");
    }
}
