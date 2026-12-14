//! Every provider, against answers that look like the real ones.

use open_weather_app::{ProviderPort, SearchPort, WeatherError};
use open_weather_domain::{
    Hazard, Level, Provider, Scale, Sky, Source, Spot, Subject, days, suggest,
};
use open_weather_infrastructure::{Addresses, Internet, Net};
use open_weather_pretend::{LOCKER, PLAIN_LOCKER, Providers};

async fn start() -> (Providers, Internet) {
    let providers = Providers::start().await.expect("providers");
    let addresses = Addresses::all_at(&providers.address());
    let internet = Internet::new(Net::new().expect("net"), addresses);
    (providers, internet)
}

async fn town(internet: &Internet, name: &str) -> Spot {
    let found = internet.find(name, "en").await.expect("find");
    found.into_iter().next().expect("a town")
}

async fn source(internet: &Internet, spot: &Spot, subject: Subject, provider: Provider) -> Source {
    let offers = internet.offers(spot).await;
    let found = offers
        .into_iter()
        .find(|offer| offer.subject == subject && offer.source.provider == provider);
    found.expect("offer").source
}

#[tokio::test]
async fn a_town_is_found_with_its_county_in_any_language() {
    let (_providers, internet) = start().await;
    let found = internet.find("Zielonka", "en").await.expect("find");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].detail, "wołomiński, mazowieckie");
    assert_eq!(found[0].county.as_deref(), Some("1434"));
    assert_eq!(found[1].county.as_deref(), Some("2817"));
    let polish = internet.find("Zielonka", "pl").await.expect("find");
    assert_eq!(polish[0].county, found[0].county);
    let paris = town(&internet, "Paris").await;
    assert_eq!(paris.detail, "Île-de-France, France");
    assert_eq!(paris.county, None);
    assert!(
        internet
            .find("Nowhere", "en")
            .await
            .expect("find")
            .is_empty()
    );
}

#[tokio::test]
async fn the_code_of_a_locker_is_a_place_too() {
    let (_providers, internet) = start().await;
    let spot = town(&internet, "waw01x").await;
    assert_eq!(spot.name, "Zielonka");
    assert_eq!(spot.detail, "Przykładowa 12, WAW01X");
    assert_eq!(spot.county.as_deref(), Some("1434"));
    assert_eq!(spot.locker.as_deref(), Some(LOCKER));
    let plain = town(&internet, PLAIN_LOCKER).await;
    assert_eq!(plain.locker, None);
    let unknown = internet.find("WAW99Z", "en").await.expect("find");
    assert_eq!(unknown.len(), 2, "an unknown code is looked up as a name");
}

#[tokio::test]
async fn poland_has_more_to_choose_from_than_france() {
    let (_providers, internet) = start().await;
    let offers = internet.offers(&town(&internet, "Zielonka").await).await;
    let suggested = suggest(&offers);
    let of = |subject| suggested.of(subject).expect("source").provider;
    assert_eq!(of(Subject::Now), Provider::Imgw);
    assert_eq!(of(Subject::Air), Provider::Gios);
    assert_eq!(of(Subject::Forecast), Provider::OpenMeteo);
    assert_eq!(of(Subject::Warnings), Provider::Imgw);
    let station = suggested
        .of(Subject::Air)
        .and_then(|one| one.station.as_ref());
    assert_eq!(
        station.expect("station").name,
        "Bajkowa",
        "the nearer one has no dust"
    );

    let offers = internet.offers(&town(&internet, "Paris").await).await;
    let polish = [Provider::Imgw, Provider::Gios, Provider::InPost];
    let mut providers = offers.iter().map(|offer| offer.source.provider);
    assert!(providers.all(|one| !polish.contains(&one)));
}

#[tokio::test]
async fn everybody_who_measures_is_understood() {
    let (_providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    for (provider, this_hour_or_the_next, has_wind) in [
        (Provider::Imgw, &[-1.2][..], true),
        (Provider::InPost, &[0.8], false),
        (Provider::SensorCommunity, &[-0.3], false),
        (Provider::OpenMeteo, &[-0.5], true),
        (Provider::MetNorway, &[-1.2, -1.4], true),
    ] {
        let source = source(&internet, &spot, Subject::Now, provider).await;
        let now = internet.now(&spot, &source).await.expect("now");
        assert!(
            this_hour_or_the_next.contains(&now.temperature),
            "{provider:?} {}",
            now.temperature
        );
        assert_eq!(now.wind.is_some(), has_wind, "{provider:?}");
        let pressure = now.pressure.expect("pressure");
        assert!(
            (1015.0..1026.0).contains(&pressure),
            "{provider:?} {pressure}"
        );
        assert!(now.humidity.expect("humidity") > 80.0, "{provider:?}");
    }
    for (provider, pm25, level) in [
        (Provider::Gios, 23.0, Level::Good),
        (Provider::InPost, 21.2, Level::Good),
        (Provider::SensorCommunity, 11.0, Level::VeryGood),
        (Provider::OpenMeteo, 12.0, Level::VeryGood),
    ] {
        let source = source(&internet, &spot, Subject::Air, provider).await;
        let air = internet.air(&spot, &source).await.expect("air");
        assert_eq!(air.pm25, Some(pm25), "{provider:?}");
        assert_eq!(air.level(Scale::Polish), Some(level), "{provider:?}");
    }
}

#[tokio::test]
async fn both_forecasts_tell_of_snow_and_of_the_days_after() {
    let (_providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    for provider in [Provider::OpenMeteo, Provider::MetNorway] {
        let source = source(&internet, &spot, Subject::Forecast, provider).await;
        let hours = internet.forecast(&spot, &source).await.expect("forecast");
        assert!(
            hours.iter().any(|hour| hour.sky == Sky::Snow),
            "{provider:?}"
        );
        let days = days(&hours, &spot.zone).expect("days");
        assert!(days.len() >= 6, "{provider:?} {}", days.len());
        assert!(days[0].low <= days[0].high, "one hour can be left of today");
        assert!(days[1..].iter().all(|day| day.low < day.high));
    }
}

#[tokio::test]
async fn a_warning_reaches_only_its_county() {
    let (_providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    let source = source(&internet, &spot, Subject::Warnings, Provider::Imgw).await;
    let warnings = internet.warnings(&spot, &source).await.expect("warnings");
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].hazard, Some(Hazard::FreezingRain));
    assert_eq!((warnings[0].degree, warnings[0].chance), (1, Some(80)));
    assert!(warnings[0].from < warnings[0].until);
}

#[tokio::test]
async fn each_country_hears_its_own_weather_service() {
    let (providers, internet) = start().await;
    for (town_name, provider, hazard, title, degree) in [
        (
            "Buffalo",
            Provider::Nws,
            Hazard::Snow,
            "Lake Effect Snow Warning",
            2,
        ),
        (
            "Ottawa",
            Provider::Canada,
            Hazard::FreezingRain,
            "Freezing rain warning",
            2,
        ),
        ("Dresden", Provider::Dwd, Hazard::Ice, "Markante Glätte", 1),
        ("Bergen", Provider::MetNorway, Hazard::Wind, "Gale", 3),
    ] {
        let spot = town(&internet, town_name).await;
        assert_eq!(spot.scale(), Scale::European);
        let suggested = suggest(&internet.offers(&spot).await);
        let source = suggested.of(Subject::Warnings).expect("warnings");
        assert_eq!(source.provider, provider);
        assert!(!source.provider.is_model(Subject::Warnings));
        let warnings = internet.warnings(&spot, source).await.expect("warnings");
        let first = &warnings[0];
        assert_eq!(first.hazard, Some(hazard));
        assert_eq!((&*first.title, first.degree), (title, degree));
        assert!(!first.text.contains('\n'));
        assert!(first.from < first.until);
        let again = internet.warnings(&spot, source).await.expect("warnings");
        assert_eq!(warnings.len(), again.len());
        let expected = if provider == Provider::Canada { 2 } else { 1 };
        assert_eq!(warnings.len(), expected, "{town_name}");
    }
    let asked = providers.asked();
    for exact in ["42.886", "75.698", "51.050", "60.392"] {
        assert!(asked.iter().all(|one| !one.contains(exact)), "{exact}");
    }
    let paris = suggest(&internet.offers(&town(&internet, "Paris").await).await);
    assert!(paris.of(Subject::Warnings).is_none());
    assert!(paris.of(Subject::Now).is_some());
}

#[tokio::test]
async fn lockers_are_found_by_street_and_by_code() {
    let (_providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    let names = async |words: &str| {
        let found = internet.lockers(&spot, words).await.expect("lockers");
        found.into_iter().map(|one| one.id).collect::<Vec<_>>()
    };
    assert_eq!(names("").await, [LOCKER, "WAW02X"]);
    assert_eq!(names("leśna").await, ["WAW02X"]);
    assert_eq!(names("waw01x").await, [LOCKER]);
    assert!(names(PLAIN_LOCKER).await.is_empty());
    let paris = town(&internet, "Paris").await;
    assert!(internet.lockers(&paris, "").await.expect("none").is_empty());
}

#[tokio::test]
async fn nobody_learns_where_exactly_the_home_is() {
    let (providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    for offer in internet.offers(&spot).await {
        let source = &offer.source;
        let _ = internet.now(&spot, source).await;
        let _ = internet.forecast(&spot, source).await;
        let _ = internet.air(&spot, source).await;
        let _ = internet.warnings(&spot, source).await;
    }
    let asked = providers.asked();
    assert!(asked.iter().any(|one| one.contains("52.3")));
    for exact in ["52.303", "21.160", "1434"] {
        assert!(asked.iter().all(|one| !one.contains(exact)), "{exact}");
    }
}

#[tokio::test]
async fn zeros_silence_and_wrong_stations_are_no_weather() {
    let (providers, internet) = start().await;
    let spot = town(&internet, "Zielonka").await;
    providers.lose_dust();
    let model = source(&internet, &spot, Subject::Air, Provider::OpenMeteo).await;
    let air = internet.air(&spot, &model).await;
    assert_eq!(air, Err(WeatherError::NoData));

    let mut locker = source(&internet, &spot, Subject::Air, Provider::InPost).await;
    let mut put = |id: &str| {
        locker.station.as_mut().expect("station").id = id.to_owned();
        locker.clone()
    };
    let plain = put(PLAIN_LOCKER);
    assert_eq!(internet.air(&spot, &plain).await, Err(WeatherError::NoData));
    let sly = put("../../admin");
    assert_eq!(internet.air(&spot, &sly).await, Err(WeatherError::Nonsense));

    providers.silence("gios");
    providers.silence("open-meteo");
    let offers = internet.offers(&spot).await;
    assert!(
        offers
            .iter()
            .all(|one| one.source.provider != Provider::Gios)
    );
    let now = internet.now(&spot, &model).await;
    assert_eq!(now, Err(WeatherError::Unreachable));
    providers.let_speak();
    assert!(internet.now(&spot, &model).await.is_ok());

    let gios = source(&internet, &spot, Subject::Air, Provider::Gios).await;
    assert!(internet.now(&spot, &gios).await.is_err());
    assert!(internet.forecast(&spot, &gios).await.is_err());
    assert!(internet.warnings(&spot, &gios).await.is_err());
}
