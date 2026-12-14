use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::{DomainError, Hour, Sky};

const WET_MM: f64 = 0.1;
const WET_DAY_MM: f64 = 1.0;
const WET_DAY_HOURS: usize = 3;
const DAYTIME: std::ops::Range<i8> = 7..21;
const AHEAD: usize = 12;

/// One day of the forecast. `date` is written like 2026-12-15, in the time of the place.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub date: String,
    pub low: f64,
    pub high: f64,
    pub rain: f64,
    pub sky: Sky,
}

/// Puts the hours of a forecast together into days, as a person there counts them.
///
/// A day that is mostly over still counts, and one that the forecast only touches does not.
pub fn days(hours: &[Hour], zone: &str) -> Result<Vec<Day>, DomainError> {
    let zone = TimeZone::get(zone).map_err(|_| DomainError::UnknownZone)?;
    let mut by_date: BTreeMap<Date, Vec<(i8, &Hour)>> = BTreeMap::new();
    for hour in hours {
        if let Ok(at) = Timestamp::from_second(hour.at) {
            let local = at.to_zoned_datetime(zone.clone());
            let of_day = by_date.entry(local.date()).or_default();
            of_day.push((local.hour(), hour));
        }
    }
    let first = by_date.keys().next().copied();
    let days = by_date.into_iter().filter_map(|(date, parts)| {
        let covered: u32 = parts.iter().map(|(_, hour)| u32::from(hour.hours)).sum();
        (covered >= 18 || Some(date) == first).then(|| day(date, &parts))
    });
    Ok(days.collect())
}

fn day(date: Date, parts: &[(i8, &Hour)]) -> Day {
    let lows = parts
        .iter()
        .map(|(_, hour)| hour.low.unwrap_or(hour.temperature));
    let highs = parts
        .iter()
        .map(|(_, hour)| hour.high.unwrap_or(hour.temperature));
    Day {
        date: date.to_string(),
        low: lows.fold(f64::INFINITY, f64::min),
        high: highs.fold(f64::NEG_INFINITY, f64::max),
        rain: parts.iter().map(|(_, hour)| hour.rain).sum(),
        sky: sky_of(parts),
    }
}

/// The sky a person would remember the day by. Night does not count while there is any day left,
/// and a short drizzle does not make a wet day.
fn sky_of(parts: &[(i8, &Hour)]) -> Sky {
    let by_day: Vec<_> = parts
        .iter()
        .filter(|(hour, _)| DAYTIME.contains(hour))
        .map(|(_, hour)| *hour)
        .collect();
    let seen: Vec<_> = if by_day.is_empty() {
        parts.iter().map(|(_, hour)| *hour).collect()
    } else {
        by_day
    };
    let wet: Vec<_> = seen
        .iter()
        .copied()
        .filter(|hour| hour.sky.is_wet() && hour.rain >= WET_MM)
        .collect();
    let fallen: f64 = wet.iter().map(|hour| hour.rain).sum();
    let lasted: usize = wet.iter().map(|hour| usize::from(hour.hours)).sum();
    if fallen >= WET_DAY_MM || lasted >= WET_DAY_HOURS {
        return most(&wet);
    }
    let dry: Vec<_> = seen
        .iter()
        .copied()
        .filter(|hour| !hour.sky.is_wet())
        .collect();
    if dry.is_empty() {
        Sky::Cloudy
    } else {
        most(&dry)
    }
}

fn most(hours: &[&Hour]) -> Sky {
    let mut counts: BTreeMap<Sky, u32> = BTreeMap::new();
    for hour in hours {
        *counts.entry(hour.sky).or_default() += u32::from(hour.hours);
    }
    let most = counts.into_iter().max_by_key(|(sky, count)| (*count, *sky));
    most.map_or(Sky::Cloudy, |(sky, _)| sky)
}

/// When something starts or stops falling in the next twelve hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outlook {
    Dry,
    Starts { at: i64, sky: Sky },
    Stops { at: i64, sky: Sky },
    Lasts { sky: Sky },
}

/// Looks at the hours from now on. The first one is the hour that is running.
pub fn outlook(hours: &[Hour]) -> Outlook {
    let hours = &hours[..hours.len().min(AHEAD)];
    let is_wet = |hour: &Hour| hour.rain >= WET_MM;
    let Some(first_wet) = hours.iter().position(is_wet) else {
        return Outlook::Dry;
    };
    let sky = falling(&hours[first_wet]);
    if first_wet > 0 {
        let at = hours[first_wet].at;
        return Outlook::Starts { at, sky };
    }
    let dry = hours.iter().find(|hour| !is_wet(hour));
    dry.map_or(Outlook::Lasts { sky }, |hour| Outlook::Stops {
        at: hour.at,
        sky,
    })
}

/// Rain is reported now and then under a sky that is only cloudy.
fn falling(hour: &Hour) -> Sky {
    if hour.sky.is_wet() {
        hour.sky
    } else {
        Sky::Rain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDNIGHT: i64 = 1_797_289_200;

    fn hour(after: i64, temperature: f64, rain: f64, sky: Sky) -> Hour {
        Hour {
            at: MIDNIGHT + after * 3600,
            hours: 1,
            temperature,
            low: None,
            high: None,
            rain,
            chance: None,
            sky,
        }
    }

    #[test]
    fn hours_become_the_days_of_the_place() {
        let mut hours: Vec<_> = (0..26)
            .map(|after| hour(after, after as f64, 0.0, Sky::Clear))
            .collect();
        hours[12].low = Some(-5.0);
        let days = days(&hours, "Europe/Warsaw").expect("days");
        assert_eq!(days.len(), 1, "the second day is only touched");
        assert_eq!(days[0].date, "2026-12-15");
        assert_eq!((days[0].low, days[0].high), (-5.0, 23.0));
        assert!(super::days(&hours, "Nowhere").is_err());
    }

    #[test]
    fn a_short_drizzle_does_not_make_a_wet_day() {
        let sky = |wet: std::ops::Range<i64>, rain: f64| {
            let hours: Vec<_> = (0..24)
                .map(|after| {
                    if wet.contains(&after) {
                        hour(after, 1.0, rain, Sky::Drizzle)
                    } else {
                        hour(after, 1.0, 0.0, Sky::Fair)
                    }
                })
                .collect();
            days(&hours, "Europe/Warsaw").expect("days")[0].sky
        };
        assert_eq!(sky(9..10, 0.2), Sky::Fair);
        assert_eq!(sky(9..13, 0.2), Sky::Drizzle);
        assert_eq!(sky(9..10, 2.0), Sky::Drizzle);
        assert_eq!(sky(0..5, 2.0), Sky::Fair, "nobody saw it at night");
        assert_eq!(sky(0..24, 0.0), Sky::Cloudy);
    }

    #[test]
    fn the_outlook_says_what_changes() {
        let dry = |after| hour(after, 1.0, 0.0, Sky::Cloudy);
        let snow = |after| hour(after, 1.0, 0.5, Sky::Snow);
        assert_eq!(outlook(&[]), Outlook::Dry);
        assert_eq!(outlook(&[dry(0), dry(1)]), Outlook::Dry);
        let sky = Sky::Snow;
        let at = MIDNIGHT + 3600;
        assert_eq!(outlook(&[dry(0), snow(1)]), Outlook::Starts { at, sky });
        assert_eq!(outlook(&[snow(0), dry(1)]), Outlook::Stops { at, sky });
        assert_eq!(outlook(&[snow(0), snow(1)]), Outlook::Lasts { sky });
        let odd = hour(0, 1.0, 0.4, Sky::Cloudy);
        assert_eq!(outlook(&[odd]), Outlook::Lasts { sky: Sky::Rain });
    }
}
