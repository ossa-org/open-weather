//! The whole plugin in a browser, with made-up providers and no portal.
//!
//! `cargo run -p open-weather-plugin --example workbench` and open the address it prints. With
//! `empty` at the end there is no place yet, the way a person sees it first. With `real` the
//! providers are the real ones.
#![allow(clippy::print_stdout)]

#[cfg(unix)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;

    use open_home_plugin::protocol::Caller;
    use open_home_plugin::testing::FakeHome;
    use open_home_plugin::view::axum;
    use open_home_plugin::view::axum::extract::Request;
    use open_home_plugin::view::axum::http::HeaderValue;
    use open_home_plugin::view::axum::middleware::{Next, from_fn};
    use open_weather_app::{StorePort, Weather};
    use open_weather_infrastructure::{Addresses, DocumentStore, MODEL};
    use open_weather_plugin::{WeatherPlugin, ports, view};
    use open_weather_pretend::Providers;

    const ADDRESS: &str = "127.0.0.1:1450";
    const PERSON: &str = r#"{"person":"Ala","all":"manage"}"#;

    let wish = std::env::args().nth(1).unwrap_or_default();
    let (_portal, home) = FakeHome::start(MODEL.app).await?;
    let providers = Providers::start().await?;
    let addresses = if wish == "real" {
        Addresses::default()
    } else {
        Addresses::all_at(&providers.address())
    };
    let store = DocumentStore::new(home.documents(MODEL).await?);
    let weather = Weather::start(ports(addresses, store.clone())?).await?;
    if wish.is_empty() {
        for name in ["Dresden", "Zielonka", "Buffalo"] {
            let spot = weather.find(name, "en").await?.swap_remove(0);
            let (_, sources) = weather.offers(&spot).await;
            let id = weather.add(spot, sources).await?;
            store.keep_history(&id, &a_day(weather.now())).await?;
        }
        weather.reload().await?;
        weather.ask_what_is_due().await;
    }
    let plugin = WeatherPlugin::start(home.clone(), weather).await?;
    home.attach(plugin.clone());
    let as_manager = from_fn(|mut request: Request, next: Next| async {
        let person = HeaderValue::from_static(PERSON);
        request.headers_mut().insert(Caller::HEADER, person);
        next.run(request).await
    });
    let view = view(plugin, Path::new("web")).layer(as_manager);
    let listener = tokio::net::TcpListener::bind(ADDRESS).await?;
    println!("http://{ADDRESS}");
    axum::serve(listener, view).await?;
    Ok(())
}

/// The day before now, with a warm noon.
#[cfg(unix)]
fn a_day(now: i64) -> open_weather_domain::History {
    let hours = (1..24).map(|ago| {
        let at = (now / 3600 - ago) * 3600;
        let turn = ((at % 86_400) as f64 / 86_400.0 - 0.55) * std::f64::consts::TAU;
        open_weather_domain::Moment {
            at,
            temperature: Some(-0.4 + 2.2 * turn.cos()),
            humidity: Some(85.0),
            pressure: Some(1021.0 - ago as f64 / 2.0),
            pm25: Some(22.0),
            pm10: Some(30.0),
        }
    });
    open_weather_domain::History::new(hours.collect())
}

#[cfg(not(unix))]
fn main() {}
