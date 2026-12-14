use async_trait::async_trait;
use open_weather_app::{ProviderPort, SearchPort, WeatherError};
use open_weather_domain::{
    Air, DomainError, Hour, Now, Offer, Provider, Source, Spot, Station, Subject, Warning,
};

use crate::{
    Addresses, Net, alerts, gios, imgw, inpost, met_norway, open_meteo, search, sensor_community,
};

/// All the providers on the internet behind one door.
#[derive(Debug, Clone)]
pub struct Internet {
    net: Net,
    at: Addresses,
}

impl Internet {
    pub fn new(net: Net, at: Addresses) -> Self {
        Self { net, at }
    }

    async fn air_station(&self, spot: &Spot) -> Vec<Offer> {
        let found = gios::nearest(&self.net, &self.at, spot.position).await;
        let station = found.inspect_err(|error| left_out(Provider::Gios, error));
        let station = station.ok().flatten();
        offers(Provider::Gios, station.map(|one| (Subject::Air, one)))
    }

    async fn locker(&self, spot: &Spot) -> Vec<Offer> {
        let words = spot.locker.as_deref().unwrap_or_default();
        let found = inpost::lockers(&self.net, &self.at, spot.position, words).await;
        let found = found.inspect_err(|error| left_out(Provider::InPost, error));
        let nearest = found.ok().and_then(|found| found.into_iter().next());
        let both = nearest.map(|one| [(Subject::Now, one.clone()), (Subject::Air, one)]);
        offers(Provider::InPost, both.into_iter().flatten())
    }

    async fn neighbours(&self, spot: &Spot) -> Vec<Offer> {
        let found = sensor_community::offers(&self.net, &self.at, spot.position).await;
        let found = found.inspect_err(|error| left_out(Provider::SensorCommunity, error));
        offers(Provider::SensorCommunity, found.unwrap_or_default())
    }
}

fn left_out(provider: Provider, error: &WeatherError) {
    tracing::warn!(provider = provider.name(), %error, "left out of the offer");
}

fn offers(provider: Provider, found: impl IntoIterator<Item = (Subject, Station)>) -> Vec<Offer> {
    let offers = found.into_iter().map(|(subject, station)| Offer {
        subject,
        source: Source {
            provider,
            station: Some(station),
        },
    });
    offers.collect()
}

fn station(source: &Source) -> Result<&str, WeatherError> {
    let station = source.station.as_ref().ok_or(WeatherError::NoData)?;
    let is_plain = station.id.chars().all(|one| one.is_ascii_alphanumeric());
    is_plain
        .then_some(&*station.id)
        .ok_or(WeatherError::Nonsense)
}

#[async_trait]
impl SearchPort for Internet {
    async fn find(&self, words: &str, language: &str) -> Result<Vec<Spot>, WeatherError> {
        search::find(&self.net, &self.at, words, language).await
    }
}

#[async_trait]
impl ProviderPort for Internet {
    async fn offers(&self, spot: &Spot) -> Vec<Offer> {
        let plain = |provider: Provider| {
            let given = Subject::ALL
                .into_iter()
                .filter(move |one| provider.covers(*one, spot));
            given.map(move |subject| Offer {
                subject,
                source: Source {
                    provider,
                    station: None,
                },
            })
        };
        let mut all = Vec::new();
        if Provider::Imgw.covers(Subject::Now, spot) {
            let station = imgw::nearest(spot.position);
            all.extend(offers(
                Provider::Imgw,
                station.map(|one| (Subject::Now, one)),
            ));
            let (air, lockers, neighbours) = futures::join!(
                self.air_station(spot),
                self.locker(spot),
                self.neighbours(spot)
            );
            all.extend(air.into_iter().chain(lockers).chain(neighbours));
        } else {
            all.extend(self.neighbours(spot).await);
        }
        for provider in [
            Provider::OpenMeteo,
            Provider::MetNorway,
            Provider::Nws,
            Provider::Canada,
            Provider::Dwd,
        ] {
            all.extend(plain(provider));
        }
        if spot.county.is_some() {
            let warnings = plain(Provider::Imgw).filter(|one| one.subject == Subject::Warnings);
            all.extend(warnings);
        }
        all
    }

    async fn lockers(&self, spot: &Spot, words: &str) -> Result<Vec<Station>, WeatherError> {
        if !Provider::InPost.covers(Subject::Air, spot) {
            return Ok(Vec::new());
        }
        inpost::lockers(&self.net, &self.at, spot.position, words).await
    }

    async fn now(&self, spot: &Spot, source: &Source) -> Result<Now, WeatherError> {
        let Self { net, at } = self;
        match source.provider {
            Provider::Imgw => imgw::now(net, at, station(source)?).await,
            Provider::InPost => inpost::now(net, at, spot, station(source)?).await,
            Provider::SensorCommunity => sensor_community::now(net, at, spot.position).await,
            Provider::OpenMeteo => open_meteo::now(net, at, spot.position).await,
            Provider::MetNorway => met_norway::now(net, at, spot.position).await,
            _ => Err(DomainError::NotGiven.into()),
        }
    }

    async fn forecast(&self, spot: &Spot, source: &Source) -> Result<Vec<Hour>, WeatherError> {
        let Self { net, at } = self;
        match source.provider {
            Provider::OpenMeteo => open_meteo::forecast(net, at, spot.position).await,
            Provider::MetNorway => met_norway::forecast(net, at, spot.position).await,
            _ => Err(DomainError::NotGiven.into()),
        }
    }

    async fn air(&self, spot: &Spot, source: &Source) -> Result<Air, WeatherError> {
        let Self { net, at } = self;
        match source.provider {
            Provider::Gios => gios::air(net, at, station(source)?).await,
            Provider::InPost => inpost::air(net, at, station(source)?).await,
            Provider::SensorCommunity => sensor_community::air(net, at, spot.position).await,
            Provider::OpenMeteo => open_meteo::air(net, at, spot.position).await,
            _ => Err(DomainError::NotGiven.into()),
        }
    }

    async fn warnings(&self, spot: &Spot, source: &Source) -> Result<Vec<Warning>, WeatherError> {
        let Self { net, at } = self;
        match source.provider {
            Provider::Imgw => imgw::warnings(net, at, spot).await,
            Provider::Nws => alerts::american(net, at, spot.position).await,
            Provider::Canada => alerts::canadian(net, at, spot.position).await,
            Provider::Dwd => alerts::german(net, at, spot.position).await,
            Provider::MetNorway => alerts::norwegian(net, at, spot.position).await,
            _ => Err(DomainError::NotGiven.into()),
        }
    }
}
