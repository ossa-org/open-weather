# Sources by subject

## Context

Nobody measures and forecasts everything everywhere. A national service has good thermometers and warnings, but only in its country. A parcel locker measures the air on one street. A model covers the whole world and knows none of its streets. Which one is best depends on the place, and people trust different ones.

## Decision

The weather now, the forecast, the air and warnings are four subjects. A place has one source for each, or none. The plugin suggests sources by kind and distance, and the person changes any of them.

Only providers that need no account and no key are offered. They get a position rounded to a hundredth of a degree, or the name of a station.

A source that fails is shown as failing. Its last answer stays for a few hours.

## Rejected

- **One provider for everything.** It is simpler, and worse at something in every place. Warnings and measurements on the street would be missing.
- **Switching to another provider when one fails.** The numbers would jump without a reason that a person can see, and a history would mix two thermometers.
- **An average of all.** It belongs to no provider, so nobody can check it.
- **Providers with a key.** They would offer more, but every home would need an account with each of them, and the keys would have to be kept.
- **The exact position.** It would pick the closest locker a little better, and tell strangers where the home is.

## Consequences

- A new provider is one module and a line in the order of suggestions.
- Warnings exist only where a weather service answers for a position without a key: the United States, Canada, Germany, Norway and Poland. MeteoAlarm has all of Europe, but the shapes of its regions need a key, and guessing a region by its name could hide a warning.
- Where no national service is built in, measurements come from neighbours and the rest from models.
- The terms of every provider have to be kept, and each is named where its data is shown.
- A provider can change its API or close it. Places that use it then show it as silent until the person chooses another.
