use crate::{Air, Now};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const KEPT: i64 = 3 * DAY;
const STEADY_HPA: f64 = 1.0;

/// What was measured in one hour.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Moment {
    pub at: i64,
    pub temperature: Option<f64>,
    pub humidity: Option<f64>,
    pub pressure: Option<f64>,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    Rising,
    Steady,
    Falling,
}

/// The last three days, one moment an hour. Providers rarely tell the past, so it is written down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History(Vec<Moment>);

impl History {
    pub fn new(mut moments: Vec<Moment>) -> Self {
        moments.sort_by_key(|moment| moment.at);
        Self(moments)
    }

    pub fn moments(&self) -> &[Moment] {
        &self.0
    }

    /// Notes the weather of the hour it was measured in.
    pub fn note(&mut self, now: &Now) {
        self.change(now.at, |moment| {
            moment.temperature = Some(now.temperature);
            moment.humidity = now.humidity;
            moment.pressure = now.pressure;
        });
    }

    pub fn note_air(&mut self, air: &Air) {
        self.change(air.at, |moment| {
            moment.pm25 = air.pm25;
            moment.pm10 = air.pm10;
        });
    }

    fn change(&mut self, at: i64, change: impl FnOnce(&mut Moment)) {
        let at = at - at.rem_euclid(HOUR);
        let found = self.0.binary_search_by_key(&at, |moment| moment.at);
        let index = found.unwrap_or_else(|index| {
            let moment = Moment {
                at,
                ..Moment::default()
            };
            self.0.insert(index, moment);
            index
        });
        change(&mut self.0[index]);
        let newest = self.0.last().map_or(at, |moment| moment.at);
        self.0.retain(|moment| moment.at > newest - KEPT);
    }

    /// The last day up to `until`.
    pub fn day(&self, until: i64) -> impl Iterator<Item = &Moment> {
        self.0
            .iter()
            .filter(move |moment| (until - DAY..=until).contains(&moment.at))
    }

    /// The mean of a day, which is what norms are about. It wants at least half of the day.
    pub fn mean(&self, until: i64, of: impl Fn(&Moment) -> Option<f64>) -> Option<f64> {
        let values: Vec<_> = self.day(until).filter_map(of).collect();
        (values.len() >= 12).then(|| values.iter().sum::<f64>() / values.len() as f64)
    }

    /// Where the pressure went in the last three hours.
    pub fn pressure_trend(&self, until: i64) -> Option<Trend> {
        let known = |from: i64, to: i64| {
            let between = self
                .0
                .iter()
                .filter(move |moment| (from..=to).contains(&moment.at));
            between.filter_map(|moment| moment.pressure)
        };
        let newest = known(until - 2 * HOUR, until).next_back()?;
        let before = known(until - 5 * HOUR, until - 3 * HOUR).next_back()?;
        Some(match newest - before {
            change if change > STEADY_HPA => Trend::Rising,
            change if change < -STEADY_HPA => Trend::Falling,
            _ => Trend::Steady,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(hour: i64, pressure: f64) -> Now {
        Now {
            at: hour * HOUR + 60,
            temperature: hour as f64,
            humidity: None,
            pressure: Some(pressure),
            wind: None,
        }
    }

    #[test]
    fn an_hour_is_kept_once_and_three_days_at_most() {
        let mut history = History::default();
        history.note(&now(1, 1000.0));
        history.note(&now(1, 1001.0));
        assert_eq!(history.moments().len(), 1);
        for hour in 2..100 {
            history.note(&now(hour, 1000.0));
        }
        assert_eq!(history.moments().len(), 72);
        assert_eq!(history.day(99 * HOUR).count(), 25);
        assert_eq!(History::new(history.moments().to_vec()), history);
    }

    #[test]
    fn the_pressure_goes_somewhere() {
        let trend = |last: f64| {
            let mut history = History::default();
            history.note(&now(10, 1010.0));
            history.note(&now(13, last));
            history.pressure_trend(13 * HOUR + 120)
        };
        assert_eq!(trend(1012.0), Some(Trend::Rising));
        assert_eq!(trend(1007.0), Some(Trend::Falling));
        assert_eq!(trend(1010.4), Some(Trend::Steady));
        assert_eq!(History::default().pressure_trend(0), None);
    }

    #[test]
    fn a_mean_needs_half_a_day() {
        let mut history = History::default();
        let air = |hour: i64| Air {
            at: hour * HOUR,
            pm25: Some(hour as f64),
            pm10: None,
            index: None,
        };
        for hour in 1..=11 {
            history.note_air(&air(hour));
        }
        assert_eq!(history.mean(11 * HOUR, |moment| moment.pm25), None);
        history.note_air(&air(12));
        assert_eq!(history.mean(12 * HOUR, |moment| moment.pm25), Some(6.5));
    }
}
