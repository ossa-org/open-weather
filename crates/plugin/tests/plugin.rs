//! The plugin between a portal and providers that only exist in this test.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use http_body_util::BodyExt;
use open_home_plugin::App;
use open_home_plugin::documents::Archive;
use open_home_plugin::protocol::{
    Act, Caller, Kind, Manifest, PluginId, Property, Schema, Seen, Thing,
};
use open_home_plugin::testing::FakeHome;
use open_home_plugin::view::axum::Router;
use open_home_plugin::view::axum::body::Body;
use open_home_plugin::view::axum::http::{Method, Request, StatusCode};
use open_weather_app::Weather;
use open_weather_infrastructure::{Addresses, DocumentStore, MODEL};
use open_weather_plugin::{WeatherPlugin, ports, view};
use open_weather_pretend::{LOCKER, PLAIN_LOCKER, Providers};
use serde_json::{Value, json};
use tower::ServiceExt;

const ALA: &str = r#"{"person":"Ala","all":"manage"}"#;
const PATIENCE: Duration = Duration::from_secs(5);

struct Stage {
    portal: FakeHome,
    providers: Providers,
    plugin: Arc<WeatherPlugin>,
    view: Router,
}

async fn start() -> Stage {
    let (portal, home) = FakeHome::start(MODEL.app).await.expect("portal");
    let providers = Providers::start().await.expect("providers");
    let store = DocumentStore::new(home.documents(MODEL).await.expect("documents"));
    let ports = ports(Addresses::all_at(&providers.address()), store).expect("ports");
    let weather = Weather::start(ports).await.expect("weather");
    let plugin = WeatherPlugin::start(home.clone(), weather).await;
    let plugin = plugin.expect("plugin");
    home.attach(plugin.clone());
    let view = view(plugin.clone(), Path::new("../../web"));
    Stage {
        portal,
        providers,
        plugin,
        view,
    }
}

impl Stage {
    async fn thing(&self, title: &str, is_so: impl Fn(&Thing) -> bool) -> Thing {
        let look = async {
            loop {
                let things = self.portal.things();
                let found = things.into_iter().find(|thing| thing.title == title);
                if let Some(thing) = found.filter(|thing| is_so(thing)) {
                    return thing;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(PATIENCE, look).await.expect("in time")
    }

    async fn ask(
        &self,
        caller: &str,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(Caller::HEADER, caller)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()));
        let answer = self.view.clone().oneshot(request.expect("request")).await;
        let answer = answer.expect("answer");
        let status = answer.status();
        let body = answer.into_body().collect().await.expect("body").to_bytes();
        (status, serde_json::from_slice(&body).unwrap_or_default())
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.ask(ALA, Method::GET, path, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    async fn spot(&self, words: &str) -> Value {
        self.get(&format!("/api/search?words={words}&language=en"))
            .await[0]
            .clone()
    }

    /// Adds a place the way the page does: search, offers, then the suggested providers.
    async fn add(&self, words: &str) -> String {
        let spot = self.spot(words).await;
        let (_, found) = self
            .ask(ALA, Method::POST, "/api/offers", spot.clone())
            .await;
        let body = json!({ "spot": spot, "sources": found["suggested"] });
        let (status, added) = self.ask(ALA, Method::POST, "/api/places", body).await;
        assert_eq!(status, StatusCode::OK, "{added}");
        added["id"].as_str().expect("id").to_owned()
    }
}

#[test]
fn the_manifest_names_this_version() {
    let manifest = Manifest::parse(include_str!("../../../open-home.json")).expect("manifest");
    assert_eq!(manifest.id.to_string(), MODEL.app);
    assert_eq!(manifest.version, MODEL.version);
}

#[test]
fn every_language_has_the_same_words() {
    let read = |path: &Path| {
        let text = std::fs::read_to_string(path).expect("file");
        let words: BTreeMap<String, String> = serde_json::from_str(&text).expect("words");
        assert!(words.values().all(|word| !word.is_empty()), "{path:?}");
        words.into_keys().collect::<Vec<_>>()
    };
    let folder = Path::new("../../web/languages");
    let polish = read(&folder.join("pl.json"));
    for file in std::fs::read_dir(folder).expect("languages") {
        let path = file.expect("file").path();
        assert_eq!(read(&path), polish, "{path:?}");
    }
    for script in ["page", "faces", "sources", "words"] {
        let text = std::fs::read_to_string(format!("../../web/{script}.js")).expect("script");
        for word in text
            .split("say(\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
        {
            assert!(polish.iter().any(|known| known == word), "{word}");
        }
    }
}

#[tokio::test]
async fn what_the_portal_shows_is_in_every_language() {
    let stage = start().await;
    stage.add("Zielonka").await;
    let thing = stage.thing("Zielonka", |thing| thing.available).await;
    let polish = include_str!("../../../web/languages/pl.json");
    let known: BTreeMap<String, String> = serde_json::from_str(polish).expect("words");
    let names = ["PM2.5", "PM10"];
    let properties = thing
        .properties
        .values()
        .filter_map(|one| one.title.clone());
    let widgets = thing.widgets.values();
    let widgets = widgets.flat_map(|one| [Some(one.title.clone()), one.description.clone()]);
    for word in properties.chain(widgets.flatten()) {
        let is_fine = known.contains_key(&word) || names.contains(&word.as_str());
        assert!(is_fine, "{word}");
    }
}

#[tokio::test]
async fn a_town_becomes_a_thing_with_its_weather() {
    let stage = start().await;
    assert_eq!(stage.get("/api/home").await["places"], json!([]));
    let id = stage.add("Zielonka").await;
    let thing = stage
        .thing("Zielonka", |thing| thing.values.contains_key("air"))
        .await;
    assert_eq!(thing.id, id);
    assert_eq!(thing.values["temperature"], -1.2);
    let home = stage.get("/api/home").await;
    let place = &home["places"][0];
    assert_eq!(place["sources"]["now"]["provider"], "imgw");
    assert_eq!(place["sources"]["warnings"]["provider"], "imgw");
    assert_eq!(place["warnings"][0]["hazard"], "freezing-rain");
    assert!(place["forecast"]["hours"].as_array().expect("hours").len() > 20);
    let refused = stage.portal.act(&Act::write(&id, "temperature", 25)).await;
    assert!(refused.is_err());
    let events = stage.portal.events();
    assert_eq!(
        events.iter().filter(|one| one.event == "warning").count(),
        1
    );
}

#[tokio::test]
async fn a_locker_is_chosen_for_the_air_of_a_place() {
    let stage = start().await;
    let id = stage.add("Zielonka").await;
    let offers = stage.get(&format!("/api/places/{id}/offers")).await;
    let providers: Vec<_> = offers["air"].as_array().expect("offers").iter().collect();
    assert!(providers.iter().any(|one| one["provider"] == "inpost"));
    let lockers = stage.get(&format!("/api/places/{id}/lockers")).await;
    assert_eq!(lockers[0]["id"], LOCKER);
    assert!(!lockers.to_string().contains(PLAIN_LOCKER));
    let spot = stage.spot("Zielonka").await;
    let asked = json!({ "spot": spot, "words": "le" });
    let (_, some) = stage.ask(ALA, Method::POST, "/api/lockers", asked).await;
    assert_eq!(some.as_array().expect("lockers").len(), 1);

    let station =
        json!({ "id": LOCKER, "name": lockers[0]["name"], "distance": lockers[0]["distance"] });
    let source = json!({ "provider": "inpost", "station": station });
    let path = format!("/api/places/{id}/sources/air");
    let (status, _) = stage.ask(ALA, Method::PUT, &path, source.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let home = stage.get("/api/home").await;
    assert_eq!(home["places"][0]["sources"]["air"]["station"]["id"], LOCKER);

    let path = format!("/api/places/{id}/sources/warnings");
    let (status, _) = stage.ask(ALA, Method::PUT, &path, source).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = stage.ask(ALA, Method::PUT, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let thing = stage
        .thing("Zielonka", |thing| !thing.widgets.contains_key("warning"))
        .await;
    assert!(!thing.values.contains_key("warnings"));
    let path = format!("/api/places/{id}/sources/smell");
    let (status, _) = stage.ask(ALA, Method::PUT, &path, Value::Null).await;
    assert!(status.is_client_error());
}

#[tokio::test]
async fn a_place_gets_another_name_and_goes() {
    let stage = start().await;
    let path = format!("/api/places/{}", stage.add("Zielonka").await);
    for (name, expected) in [
        ("Garden", StatusCode::OK),
        ("  ", StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let (status, _) = stage
            .ask(ALA, Method::PATCH, &path, json!({ "name": name }))
            .await;
        assert_eq!(status, expected);
    }
    stage.thing("Garden", |_| true).await;
    let (status, _) = stage.ask(ALA, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, lost) = stage.ask(ALA, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(lost["message"], "there is no such place");
    let gone = async {
        while !stage.portal.things().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(PATIENCE, gone).await.expect("gone");
}

#[tokio::test]
async fn a_guest_sees_only_a_shared_place_and_changes_nothing() {
    let stage = start().await;
    let shared = stage.add("Zielonka").await;
    let hidden = stage.add("Paris").await;
    let guest = json!({ "person": "Jan", "things": { &shared: "control" } }).to_string();
    let (_, home) = stage
        .ask(&guest, Method::GET, "/api/home", Value::Null)
        .await;
    assert_eq!(home["places"].as_array().expect("places").len(), 1);
    assert_eq!(home["places"][0]["id"], shared.as_str());
    assert_eq!(home["mayManage"], false);
    let spot = stage.spot("Zielonka").await;
    for (method, path, body) in [
        (
            Method::GET,
            "/api/search?words=Paris".to_owned(),
            Value::Null,
        ),
        (Method::POST, "/api/offers".to_owned(), spot.clone()),
        (
            Method::POST,
            "/api/lockers".to_owned(),
            json!({ "spot": spot }),
        ),
        (
            Method::POST,
            "/api/places".to_owned(),
            json!({ "spot": spot, "sources": {} }),
        ),
        (
            Method::GET,
            format!("/api/places/{shared}/offers"),
            Value::Null,
        ),
        (
            Method::GET,
            format!("/api/places/{shared}/lockers"),
            Value::Null,
        ),
        (
            Method::PATCH,
            format!("/api/places/{shared}"),
            json!({ "name": "Mine" }),
        ),
        (
            Method::PUT,
            format!("/api/places/{shared}/sources/air"),
            Value::Null,
        ),
        (Method::DELETE, format!("/api/places/{hidden}"), Value::Null),
    ] {
        let (status, _) = stage.ask(&guest, method, &path, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn a_sensor_of_the_home_tells_the_temperature() {
    let stage = start().await;
    let celsius = Property::new(Schema::number(-40.0, 60.0)).unit("°C");
    let percent = Property::new(Schema::number(0.0, 100.0)).unit("%");
    let balcony = |degrees: f64| {
        Thing::new("7", "Balcony")
            .is(Kind::SENSOR)
            .property("temperature", celsius.clone(), degrees)
            .property("humidity", percent.clone(), 80)
    };
    let seen = |degrees| Seen::Thing {
        plugin: PluginId::parse("open-hue").expect("plugin"),
        thing: Box::new(balcony(degrees)),
    };
    stage.plugin.seen(seen(3.4)).await;
    let id = stage.add("Zielonka").await;
    let offers = stage.get(&format!("/api/places/{id}/offers")).await;
    let offers = offers["now"].as_array().expect("offers");
    let own = offers.iter().find(|one| one["provider"] == "home");
    let own = own.expect("own sensor");
    assert_eq!(own["station"]["name"], "Balcony");
    let source = json!({ "provider": "home", "station": own["station"] });
    let path = format!("/api/places/{id}/sources/now");
    let (status, _) = stage.ask(ALA, Method::PUT, &path, source).await;
    assert_eq!(status, StatusCode::OK);
    stage
        .thing("Zielonka", |thing| thing.values["temperature"] == 3.4)
        .await;
    stage.plugin.seen(seen(4.1)).await;
    stage
        .thing("Zielonka", |thing| thing.values["temperature"] == 4.1)
        .await;
}

#[tokio::test]
async fn a_silent_provider_is_named_on_the_page() {
    let stage = start().await;
    stage.providers.silence("gios");
    let spot = stage.spot("Zielonka").await;
    let source =
        json!({ "provider": "gios", "station": { "id": "530", "name": "Tu", "distance": 4.0 } });
    let body = json!({ "spot": spot, "sources": { "air": source } });
    let (status, _) = stage.ask(ALA, Method::POST, "/api/places", body).await;
    assert_eq!(status, StatusCode::OK);
    let home = stage.get("/api/home").await;
    let air = &home["places"][0]["sources"]["air"];
    assert!(air["trouble"].is_string(), "{home}");
    assert_eq!(home["places"][0]["air"], Value::Null);
}

#[tokio::test]
async fn a_backup_brings_the_places_back() {
    let stage = start().await;
    stage.add(LOCKER).await;
    let backup = Archive::make(stage.portal.documents(), MODEL.app, MODEL.version).await;
    let fresh = start().await;
    assert!(fresh.portal.things().is_empty());
    let import = fresh.portal.import(&backup.expect("backup")).await;
    import.expect("import");
    let thing = fresh.thing("Zielonka", |thing| thing.available).await;
    assert!(thing.values.contains_key("pm25"));
    fresh.portal.stop().await.expect("stop");
}
