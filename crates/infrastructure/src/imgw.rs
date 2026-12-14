use jiff::tz::TimeZone;
use open_weather_app::WeatherError;
use open_weather_domain::{Hazard, Now, Position, Spot, Station, Warning, Wind};
use serde::Deserialize;

use crate::net::{is_recent, seconds, warsaw};
use crate::{Addresses, Net};

const KMH_IN_MS: f64 = 3.6;
const HOURS_FRESH: i64 = 3;

#[derive(Deserialize)]
struct Synop {
    data_pomiaru: String,
    godzina_pomiaru: String,
    temperatura: Option<String>,
    predkosc_wiatru: Option<String>,
    kierunek_wiatru: Option<String>,
    wilgotnosc_wzgledna: Option<String>,
    cisnienie: Option<String>,
}

#[derive(Deserialize)]
struct Alert {
    id: String,
    nazwa_zdarzenia: String,
    stopien: String,
    prawdopodobienstwo: Option<String>,
    obowiazuje_od: String,
    obowiazuje_do: String,
    #[serde(default)]
    tresc: String,
    #[serde(default)]
    teryt: Vec<String>,
}

/// The weather station that is the closest. The list is here, so nobody is asked about the place.
pub fn nearest(position: Position) -> Option<Station> {
    let stations = STATIONS.iter().map(|(id, name, latitude, longitude)| {
        let there = Position {
            latitude: *latitude,
            longitude: *longitude,
        };
        (position.distance_to(there), *id, *name)
    });
    let (distance, id, name) = stations.min_by(|one, other| one.0.total_cmp(&other.0))?;
    Some(Station {
        id: id.to_owned(),
        name: name.to_owned(),
        distance: Some(distance),
    })
}

/// What a station measured at the last full hour. Its times are in UTC.
pub async fn now(net: &Net, at: &Addresses, station: &str) -> Result<Now, WeatherError> {
    let address = format!("{}/api/data/synop/id/{station}", at.imgw);
    let synop: Synop = net.need(&address, &[]).await?;
    let number = |text: &Option<String>| text.as_ref()?.parse::<f64>().ok();
    let hour: u8 = synop.godzina_pomiaru.parse().unwrap_or_default();
    let time = format!("{} {hour:02}:00:00", synop.data_pomiaru);
    let measured = seconds(&time, &TimeZone::UTC).ok_or(WeatherError::Nonsense)?;
    if !is_recent(measured, HOURS_FRESH) {
        return Err(WeatherError::NoData);
    }
    Ok(Now {
        at: measured,
        temperature: number(&synop.temperatura).ok_or(WeatherError::NoData)?,
        humidity: number(&synop.wilgotnosc_wzgledna),
        pressure: number(&synop.cisnienie),
        wind: number(&synop.predkosc_wiatru).map(|speed| Wind {
            speed: speed * KMH_IN_MS,
            from: number(&synop.kierunek_wiatru),
        }),
    })
}

/// The county is picked out here, so the service is not told which one it is.
pub async fn warnings(
    net: &Net,
    at: &Addresses,
    spot: &Spot,
) -> Result<Vec<Warning>, WeatherError> {
    let county = spot.county.as_ref().ok_or(WeatherError::NoData)?;
    let address = format!("{}/api/data/warningsmeteo", at.imgw);
    let alerts: Option<Vec<Alert>> = net.get(&address, &[]).await?;
    let zone = warsaw();
    let here = alerts
        .unwrap_or_default()
        .into_iter()
        .filter(|alert| alert.teryt.contains(county));
    let warnings = here.filter_map(|alert| {
        Some(Warning {
            from: seconds(&alert.obowiazuje_od, &zone)?,
            until: seconds(&alert.obowiazuje_do, &zone)?,
            hazard: hazard(&alert.nazwa_zdarzenia),
            degree: alert.stopien.parse().unwrap_or(1),
            chance: alert.prawdopodobienstwo.and_then(|text| text.parse().ok()),
            id: alert.id,
            title: alert.nazwa_zdarzenia,
            text: alert.tresc,
        })
    });
    Ok(warnings.collect())
}

/// What the Polish name of a warning is about. An unknown one is shown as it is.
fn hazard(name: &str) -> Option<Hazard> {
    let name = name.to_lowercase();
    let parts = [
        ("marzn", Hazard::FreezingRain),
        ("oblodz", Hazard::Ice),
        ("zawie", Hazard::Blizzard),
        ("zamie", Hazard::Blizzard),
        ("burz", Hazard::Thunder),
        ("śnieg", Hazard::Snow),
        ("deszcz", Hazard::Rain),
        ("wiatr", Hazard::Wind),
        ("mgł", Hazard::Fog),
        ("przymroz", Hazard::SpringFrost),
        ("mróz", Hazard::Frost),
        ("upał", Hazard::Heat),
        ("roztop", Hazard::Thaw),
    ];
    let found = parts.into_iter().find(|(part, _)| name.contains(part));
    found.map(|(_, hazard)| hazard)
}

/// The stations that report every hour, with where they stand.
const STATIONS: [(&str, &str, f64, f64); 61] = [
    ("12295", "Białystok", 53.11, 23.16),
    ("12600", "Bielsko Biała", 49.81, 19.0),
    ("12235", "Chojnice", 53.72, 17.53),
    ("12550", "Częstochowa", 50.81, 19.09),
    ("12160", "Elbląg", 54.22, 19.54),
    ("12155", "Gdańsk", 54.33, 18.93),
    ("12300", "Gorzów", 52.74, 15.28),
    ("12135", "Hel", 54.6, 18.81),
    ("12500", "Jelenia Góra", 50.9, 15.79),
    ("12435", "Kalisz", 51.78, 18.08),
    ("12650", "Kasprowy Wierch", 49.23, 19.98),
    ("12560", "Katowice", 50.24, 19.03),
    ("12185", "Kętrzyn", 54.07, 21.37),
    ("12570", "Kielce", 50.81, 20.69),
    ("12520", "Kłodzko", 50.44, 16.61),
    ("12345", "Koło", 52.36, 18.71),
    ("12100", "Kołobrzeg", 54.16, 15.39),
    ("12105", "Koszalin", 54.2, 16.16),
    ("12488", "Kozienice", 51.56, 21.54),
    ("12566", "Kraków", 50.08, 19.8),
    ("12670", "Krosno", 49.71, 21.77),
    ("12415", "Legnica", 51.19, 16.21),
    ("12690", "Lesko", 49.47, 22.34),
    ("12418", "Leszno", 51.84, 16.53),
    ("12125", "Lębork", 54.55, 17.76),
    ("12495", "Lublin", 51.22, 22.39),
    ("12120", "Łeba", 54.75, 17.53),
    ("12465", "Łódź", 51.72, 19.39),
    ("12280", "Mikołajki", 53.79, 21.59),
    ("12270", "Mława", 53.1, 20.36),
    ("12660", "Nowy Sącz", 49.63, 20.69),
    ("12272", "Olsztyn", 53.77, 20.42),
    ("12530", "Opole", 50.63, 17.97),
    ("12285", "Ostrołęka", 53.07, 21.53),
    ("12230", "Piła", 53.13, 16.75),
    ("12360", "Płock", 52.59, 19.73),
    ("12330", "Poznań", 52.42, 16.83),
    ("12695", "Przemyśl", 49.8, 22.77),
    ("12540", "Racibórz", 50.06, 18.19),
    ("12210", "Resko", 53.76, 15.39),
    ("12580", "Rzeszów", 50.11, 22.04),
    ("12585", "Sandomierz", 50.7, 21.72),
    ("12385", "Siedlce", 52.18, 22.24),
    ("12310", "Słubice", 52.35, 14.62),
    ("12469", "Sulejów", 51.35, 19.87),
    ("12195", "Suwałki", 54.13, 22.95),
    ("12205", "Szczecin", 53.4, 14.62),
    ("12215", "Szczecinek", 53.72, 16.75),
    ("12510", "Śnieżka", 50.74, 15.74),
    ("12200", "Świnoujście", 53.92, 14.24),
    ("12575", "Tarnów", 50.03, 20.94),
    ("12399", "Terespol", 52.08, 23.62),
    ("12250", "Toruń", 53.04, 18.6),
    ("12115", "Ustka", 54.59, 16.85),
    ("12375", "Warszawa", 52.16, 20.96),
    ("12455", "Wieluń", 51.21, 18.56),
    ("12497", "Włodawa", 51.55, 23.53),
    ("12424", "Wrocław", 51.1, 16.9),
    ("12625", "Zakopane", 49.29, 19.96),
    ("12595", "Zamość", 50.7, 23.21),
    ("12400", "Zielona Góra", 51.93, 15.52),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_station_is_found() {
        let warsaw = Position::new(52.23, 21.01).expect("position");
        let station = nearest(warsaw).expect("station");
        assert_eq!(station.name, "Warszawa");
        assert!(station.distance.expect("distance") < 12.0);
    }

    #[test]
    fn a_polish_name_becomes_a_hazard() {
        for (name, expected) in [
            ("Opady marznące", Some(Hazard::FreezingRain)),
            ("Oblodzenie", Some(Hazard::Ice)),
            ("Zawieje/zamiecie śnieżne", Some(Hazard::Blizzard)),
            ("Silny deszcz z burzami", Some(Hazard::Thunder)),
            ("Intensywne opady śniegu", Some(Hazard::Snow)),
            ("Intensywne opady deszczu", Some(Hazard::Rain)),
            ("Silny wiatr", Some(Hazard::Wind)),
            ("Gęsta mgła osadzająca szadź", Some(Hazard::Fog)),
            ("Przymrozki", Some(Hazard::SpringFrost)),
            ("Silny mróz", Some(Hazard::Frost)),
            ("Upał", Some(Hazard::Heat)),
            ("Roztopy", Some(Hazard::Thaw)),
            ("Deszcz żab", Some(Hazard::Rain)),
            ("Zaćmienie", None),
        ] {
            assert_eq!(hazard(name), expected, "{name}");
        }
    }
}
