# Security

## Reporting a vulnerability

Use [private vulnerability reporting](https://github.com/ossa-org/open-weather/security/advisories/new). Do not open an issue or a pull request for it.

Say what an attacker can do, what they need for it, and how to repeat it. Do not send a backup or the place where you live.

You get an answer within a week. A fix is published together with an advisory that names you, unless you prefer not to be named.

## Supported versions

Only the newest version and `main` get fixes.

## What matters most

- A provider that learns more about the home than a position rounded to about a kilometre
- A place, a position or a code of a locker in a log or an error
- A person who sees a place they have no right to, or changes one
- An answer of a provider that does more than show wrong numbers
- Anything that makes the plugin talk to a host that is not on the list of providers

The places are stored in the documents of Open Home, and its backups contain them. That is known and described in [ARCHITECTURE.md](ARCHITECTURE.md#data-stores). Weaknesses of a provider belong to the provider.
