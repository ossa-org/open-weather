use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("this place is not on the map")]
    NotOnTheMap,
    #[error("the place needs a name of at most 60 characters")]
    BadName,
    #[error("there is no such provider")]
    UnknownProvider,
    #[error("there is no such kind of information")]
    UnknownSubject,
    #[error("this provider does not have that information here")]
    NotGiven,
    #[error("the time zone is not known")]
    UnknownZone,
}
