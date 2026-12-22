# Open Weather

Open Weather keeps a list of places and asks providers about the weather, the air and warnings there. Every place is a thing of Open Home. The portal starts the plugin as a process of its own and talks to it over the bus of the [Open Home SDK](https://github.com/ossa-org/open-home-sdk).

## Shape

```mermaid
flowchart LR
  page["Page and widgets in web"] --> plugin["crates/plugin"]
  portal["Open Home"] --> plugin
  plugin --> app["crates/app"]
  app --> domain["crates/domain"]
  infra["crates/infrastructure"] --> app
  plugin --> infra
  infra --> providers["Providers on the internet"]
  infra --> documents["Documents in Open Home"]
```

`crates/domain` has no I/O. `crates/app` decides who is asked and when, behind four ports: search, providers, store and clock. `crates/infrastructure` implements them. `crates/plugin` wires it together and is the only one that knows Open Home.

## Codemap

| Path | Holds |
| --- | --- |
| `crates/domain` | Positions and places, the four subjects and their sources, readings and hours, the level of the air, when to air, sunrise and sunset, the last three days, warnings |
| `crates/app` | `Weather`, the places with the last answers; the ports and their fakes |
| `crates/infrastructure` | The providers, with `alerts` for the services that only warn, the search for towns and lockers, the codes of Polish counties, the documents |
| `crates/plugin` | Things with their properties, events and widgets, the requests of the page |
| `crates/pretend` | Every provider with made-up answers on one address |
| `web/page.js` | The page: the list of places, one place, its settings |
| `web/sources.js` | Adding a place and choosing providers and lockers |
| `web/faces.js` | The widgets. The page of a place is made of the same ones |
| `web/words.js` | Numbers, times, and the names of skies, levels and hazards |
| `web/kit.js` | Words, elements, requests and icons |

## Providers

| Provider | Now | Forecast | Air | Warnings | Where |
| --- | --- | --- | --- | --- | --- |
| Own sensor of the home | yes | | | | Everywhere |
| Sensor.Community | | | yes | | Where neighbours measure |
| Open-Meteo | model | yes | model | | Everywhere |
| MET Norway | model | yes | | Norway | Everywhere |
| National Weather Service | | | | yes | United States |
| Environment and Climate Change Canada | | | | yes | Canada |
| DWD, through Bright Sky | | | | yes | Germany |
| IMGW | yes | | | yes | Poland |
| GIOŚ | | | yes | | Poland |
| InPost parcel lockers | yes | | yes | | Poland |

## Flows

### Adding a place

A person types a town, or in Poland the code of a parcel locker. The search asks Open-Meteo for towns in the language of the person, also in Polish because Polish warnings go by the name of a county, and InPost for a code. For the chosen spot all providers are asked at once what they have nearby. `suggest` picks the first one that is near enough, with a measurement before a model and a national station before a private sensor. The person may change each choice before the place is added, and later.

### Staying up to date

A loop looks every twenty seconds for what is due. The weather now is asked for every ten minutes, warnings every fifteen, the air and the forecast every thirty. Places that share a source share its answer. After a failure the next try comes in two minutes.

An old answer stays for a few hours and then goes, so nobody sees yesterday's weather as today's. A provider that is silent is named on the page and counted in a metric. Another one never takes its place by itself.

### Own sensors

The portal shows the plugin the sensors of the home that the person allowed. Any that measures degrees can be the source of the weather now. A new value is shown at once, without asking anybody.

### What is worked out here

A thing carries the numbers, the sky of this hour, the days to come and the most serious warning as its status, so a program that cannot show the widgets can draw the weather too. The sky means `weather.sky`, one of the words of `Sky`. The days mean `weather.days`, a list of `date`, `low`, `high` and `sky`.

The level of the air follows the European index, and in Poland the Polish one, from the worst of PM2.5 and PM10. The comparison is with the daily norm of the WHO. The advice about airing weighs the air and the temperature. The humidity after airing is what the air outside has once it is warmed to 21 °C. Sunrise and sunset come from the position and the date.

### Rights

A person sees a place they have a right to view. Adding, changing and removing places, and every search, need the right to manage the whole plugin, because a search asks the internet.

## Data stores

A place is one document: its name, position, time zone, county and sources. The readings of its last three days are another one, saved once an hour. Open Home keeps both in the database chosen for the plugin and puts them in its backups. Forecasts, air and warnings live in memory.

## Invariants

- A provider gets a position rounded to a hundredth of a degree, which is about a kilometre, or the name of a station. It never gets the name of a place or anything else about the home.
- No request carries a key, a cookie or an account.
- A number that a provider did not send is shown as missing.
- Every request of the page passes a check of the person.
