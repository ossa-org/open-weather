//! What weather, air and a place are, and what can be said about them without asking anybody.

mod air;
mod airing;
mod error;
mod forecast;
mod history;
mod place;
mod source;
mod sun;
mod warning;
mod weather;

pub use air::{Air, Level, Scale, WHO_PM10, WHO_PM25};
pub use airing::{Advice, Airing, Reason, airing};
pub use error::DomainError;
pub use forecast::{Day, Outlook, days, outlook};
pub use history::{History, Moment, Trend};
pub use place::{Place, PlaceId, Position, Spot};
pub use source::{Offer, Provider, Source, Sources, Station, Subject, suggest};
pub use sun::{SunTurn, is_up, next_turn};
pub use warning::{Hazard, Warning, in_force};
pub use weather::{Hour, Now, Sky, Wind};
