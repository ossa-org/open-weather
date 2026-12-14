//! Asks the real providers about a town and prints what they say.
//!
//! `cargo run -p open-weather-infrastructure --example ask Warszawa`
#![allow(clippy::print_stdout)]

use open_weather_app::{ProviderPort, SearchPort};
use open_weather_domain::{Subject, suggest};
use open_weather_infrastructure::{Addresses, Internet, Net};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words = std::env::args().nth(1).unwrap_or("Warszawa".to_owned());
    let internet = Internet::new(Net::new()?, Addresses::default());
    let spots = internet.find(&words, "en").await?;
    let spot = spots.first().ok_or("there is no such place")?;
    println!("{spot:?}\n");
    let offers = internet.offers(spot).await;
    println!("suggested: {:?}\n", suggest(&offers));
    for offer in &offers {
        let source = &offer.source;
        print!("{} {:?}: ", source.provider.title(), offer.subject);
        match offer.subject {
            Subject::Now => println!("{:?}", internet.now(spot, source).await),
            Subject::Air => println!("{:?}", internet.air(spot, source).await),
            Subject::Warnings => println!("{:?}", internet.warnings(spot, source).await),
            Subject::Forecast => {
                let hours = internet.forecast(spot, source).await?;
                let days = open_weather_domain::days(&hours, &spot.zone)?;
                println!("{} hours, {days:?}", hours.len());
            }
        }
    }
    Ok(())
}
