//! The plugin as it is released, with made-up providers inside. The test of the whole path
//! installs it in a portal, so that it needs no internet.

#[cfg(unix)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use open_weather_infrastructure::Addresses;
    use open_weather_pretend::Providers;

    let providers = Providers::start().await?;
    let addresses = Addresses::all_at(&providers.address());
    open_weather_plugin::run(addresses, std::path::Path::new("web")).await
}

#[cfg(not(unix))]
fn main() {}
