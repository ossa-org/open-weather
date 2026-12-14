<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
  <img src="docs/images/banner-light.svg" width="100%" alt="Open Weather. The weather, next to the things in your home. The sun, a drop of rain, a thermometer and Open Home connect to the Open Weather mark, a cloud with a round opening.">
</picture>

A plugin of [Open Home](https://github.com/ossa-org/open-home).

[![CI](https://github.com/ossa-org/open-weather/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ossa-org/open-weather/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/Licence-MIT%20or%20Apache--2.0-555?labelColor=333)](#license)

[Why](#why) · [What it does](#what-it-does) · [Providers](#providers) · [Getting started](#getting-started) · [Contributing](#contributing)

</div>

> [!NOTE]
> Open Weather has no release yet.

## Why

The thermometer of the airport is not your street, and one app rarely knows the frost, the smog and the storm warning at once.

[Open Home](https://github.com/ossa-org/open-home) is a portal for the things in your home that runs on your own machine. Open Weather brings the weather into it, from the providers you choose for each place. None of them needs an account or a key, and they learn your position only to about a kilometre.

## What it does

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/place-dark.png">
  <img src="docs/images/place-light.png" alt="The page of a place: the temperature, a warning about freezing rain, the next hours, the next days and the air">
</picture>

| You can | How |
| --- | --- |
| Add a place | By the name of any town in the world |
| Choose who tells what | The weather now, the forecast, the air and warnings each have their own provider |
| Use your own sensor | Any thermometer in Open Home can be the weather now |
| Read it your way | In Celsius or Fahrenheit, as each person chose in Open Home |
| Know when to air | From the air and the temperature outside |
| Act on a warning | Each new one is an event of the home |

### On a dashboard

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/widgets-dark.png">
  <img src="docs/images/widgets-light.png" alt="The widgets of Open Weather: the temperature, dust in the air, the last day, airing, snow, wind, the sun, warnings, the next hours and the next days">
</picture>

A place offers a widget only when one of its providers has the data for it.

## Providers

| Provider | What it tells | Where | Terms |
| --- | --- | --- | --- |
| [Open-Meteo](https://open-meteo.com) | Now, forecast and air from models, and the search for towns | Everywhere | [CC BY 4.0](https://open-meteo.com/en/licence), free for non-commercial use |
| [MET Norway](https://api.met.no) | Now and forecast from a model, and warnings in Norway | Everywhere | [CC BY 4.0](https://api.met.no/doc/License) |
| [Sensor.Community](https://sensor.community) | The air, measured by neighbours | Where there are sensors | [Open data](https://sensor.community) |
| [National Weather Service](https://www.weather.gov/documentation/services-web-api) | Warnings | United States | Public domain |
| [Environment Canada](https://api.weather.gc.ca) | Warnings | Canada | [Its licence](https://eccc-msc.github.io/open-data/licence/readme_en/) |
| [DWD](https://www.dwd.de), through [Bright Sky](https://brightsky.dev) | Warnings | Germany | [CC BY 4.0](https://www.dwd.de/EN/service/legal_notice/legal_notice.html) |
| [IMGW-PIB](https://danepubliczne.imgw.pl) | Now from its stations, and warnings | Poland | [Its rules](https://danepubliczne.imgw.pl/regulations): free for private use, a business may need a contract |
| [GIOŚ](https://powietrze.gios.gov.pl) | The air from its stations | Poland | [CC BY 4.0](https://powietrze.gios.gov.pl/pjp/content/terms_of_service) |
| [InPost](https://inpost.pl) | Now and the air at parcel lockers that have a sensor, found by their code too | Poland | Its public map, without published terms for this data |

Only the providers that know a place are offered for it. The page names the ones in use. Open Weather works some numbers out from their data, such as the level of the air, the airing advice and the last day.

A provider for your country is welcome: open a [provider report](https://github.com/ossa-org/open-weather/issues/new?template=provider.yml).

## Getting started

The plugin will be in the catalog of Open Home after its first release. Until then, build the package. It needs [Docker](https://docs.docker.com/get-docker/).

```bash
git clone https://github.com/ossa-org/open-weather.git
cd open-weather
docker buildx build --output type=local,dest=package .
```

1. In Open Home, open **Settings, Plugins** and drop the file from `package` there.
2. Open the page of Open Weather and type a town.
3. Look at the suggested providers, change what you like, and press **Add**.

## Contributing

Contributions are welcome. This opens the page with made-up weather on `http://127.0.0.1:1450`:

```bash
cargo run -p open-weather-plugin --example workbench
```

| Document | What it is for |
| --- | --- |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to report, change and review something |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, flows, where data lives |
| [AGENTS.md](AGENTS.md) | Rules for people and agents changing the repo |
| [docs/decisions/](docs/decisions/README.md) | Decisions that are hard to reverse |
| [MAINTAINERS.md](MAINTAINERS.md) | Who looks after what, and how decisions are made |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | How people treat each other here |

## Related projects

| Project | What it is |
| --- | --- |
| [Open Home](https://github.com/ossa-org/open-home) | The portal this plugin is for |
| [Open Home SDK](https://github.com/ossa-org/open-home-sdk) | What a plugin is built with |
| [Open Robot](https://github.com/ossa-org/open-robot) | Roomba and Braava robots, as a desktop app and as a plugin |
| [Open Klarta](https://github.com/ossa-org/open-klarta) | Klarta humidifiers, not ready yet |
| [Open Hue](https://github.com/ossa-org/open-hue) | Philips Hue lights behind a bridge |
| [Open MikroTik](https://github.com/ossa-org/open-mikrotik) | The metrics of a MikroTik router |

## License

Open Weather is a project of [OSSA](https://github.com/ossa-org), Open Source Software Anything.

Licensed under either of

- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/license/mit>)
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)

at your option. SPDX: `MIT OR Apache-2.0`.

The packages it is built from keep their own licences. [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) lists them with their texts.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

### Trademarks

Open Weather is an independent project. It is not made, endorsed or supported by any of the providers, and it has nothing to do with OpenWeather Ltd or OpenWeatherMap. The names of the providers belong to their owners and are used here only to say where the data comes from.
