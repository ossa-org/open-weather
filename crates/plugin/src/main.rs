#[cfg(unix)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;

    open_home_plugin::start_log();
    let addresses = open_weather_infrastructure::Addresses::default();
    open_weather_plugin::run(addresses, Path::new("web")).await
}

#[cfg(not(unix))]
fn main() {}
