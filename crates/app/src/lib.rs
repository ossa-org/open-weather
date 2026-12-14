//! Places, who tells the weather about each of them, and what was told last.

mod error;
mod ports;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod weather;

pub use error::WeatherError;
pub use ports::{ClockPort, HomeSensor, Ports, ProviderPort, SearchPort, StorePort};
pub use weather::{Reading, State, Weather};
