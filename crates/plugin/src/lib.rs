//! Open Weather as a plugin of Open Home.
//!
//! Every place is a thing of the home. The page of the plugin adds places and chooses who tells
//! what about each of them.
#![cfg(unix)]

mod plugin;
mod show;
mod thing;
mod view;

use std::path::Path;
use std::sync::Arc;

use open_home_plugin::{Home, Settings};
use open_weather_app::{Ports, Weather};
use open_weather_infrastructure::{Addresses, DocumentStore, Internet, MODEL, Net, SystemClock};

pub use plugin::WeatherPlugin;
pub use view::view;

/// Connects to the portal and serves until it says to stop. `web` is the folder of the page.
pub async fn run(addresses: Addresses, web: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    let home = Home::connect(&settings, MODEL.version).await?;
    let store = DocumentStore::new(home.documents(MODEL).await?);
    let weather = Weather::start(ports(addresses, store)?).await?;
    let plugin = WeatherPlugin::start(home.clone(), weather).await?;
    let view = view(plugin.clone(), web);
    Ok(home.serve(&settings, plugin, view).await?)
}

/// The real ports, with the providers at these addresses.
pub fn ports(
    addresses: Addresses,
    store: DocumentStore,
) -> Result<Ports, Box<dyn std::error::Error>> {
    let internet = Arc::new(Internet::new(Net::new()?, addresses));
    Ok(Ports {
        search: internet.clone(),
        providers: internet,
        store: Arc::new(store),
        clock: Arc::new(SystemClock),
    })
}
