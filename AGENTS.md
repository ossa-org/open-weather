# Open Weather

Open Weather is a plugin of [Open Home](https://github.com/ossa-org/open-home) for the weather, the air and warnings at places a person chooses. The map of the system is [ARCHITECTURE.md](ARCHITECTURE.md). What a plugin can do is in the [Open Home SDK](https://github.com/ossa-org/open-home-sdk).

## Map

Nested `AGENTS.md` files hold area rules and the closest one wins. This repo has none.

| Path | What | Stack | Skill | Risk |
| --- | --- | --- | --- | --- |
| `crates/domain` | Places, sources, readings, the level of the air, airing, the sun | Rust | | |
| `crates/app` | Places kept up to date, who is asked and when, behind ports | Rust | | concurrency |
| `crates/infrastructure` | The providers, the search, documents | Rust | | input |
| `crates/plugin` | Things and widgets of Open Home, the requests of the page | Rust | | auth, input |
| `crates/pretend` | Made-up providers for tests and the workbench. Not shipped | Rust | | |
| `web` | The page, the widgets, the icon and the languages | JavaScript | | screen |
| `e2e` | The plugin in a real Open Home | TypeScript | | |

## Commands

```bash
cargo run -p open-weather-plugin --example workbench
cargo run -p open-weather-infrastructure --example ask Warszawa
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov --workspace --fail-under-lines 92
pnpm install
pnpm licenses:check
pnpm test:e2e
docker buildx build --output type=local,dest=package .
```

The workbench is the page with made-up providers and no portal. `empty` at the end starts it without a place, `real` with the real providers. `ask` asks every real provider once. The test command is the gate for a change, and `pnpm licenses:check` for a changed dependency. The last command builds the package for Open Home.

## Rules

**Add no account and no key.** A provider that needs one is not added. [Sources by subject](docs/decisions/sources-by-subject.md).

**Never say more about a home than needed.** A provider gets a position only through `Position::rounded`, and nothing about a place goes into a log or an error.

**Let the person choose who tells what.** Do not fall back to another provider on your own. One that is silent is named on the page.

**Keep it for everybody.** A provider of one country is welcome, and is offered only there. The defaults, the words and the pictures do not assume a country.

**Say what is measured and what is a model.** A source carries its station and distance, or says that it is a model.

**Show nothing that the provider did not send.** A missing number is missing, never zero and never a guess. The one estimate is the humidity after airing, and the page says so.

**Name every provider where its data is shown.** Their licences ask for it. The list is `OWNERS` in `web/page.js`, and the sentences of IMGW are there word for word.

**Keep the hexagon.** `crates/domain` and `crates/app` do not depend on HTTP, a database or Open Home.

**Check who asks.** Every route of the view takes a `Person`. What changes a place or asks the internet needs the right to manage the plugin.

**Ask no more often than a provider has news.** The pace is in one place, `pace` in `crates/app`.

**Keep the page without a build.** `web` is plain modules, addresses are relative, and there are no cookies and no `localStorage`.

**Keep the interface grey and symmetric.** Colors are the variables of Open Home. Only words about the air and warnings have one. A control on the left has one on the right.

**Start a widget with a drawing.** A new widget or a new look of one is agreed on as a picture in an issue, then built.

**Write titles in English.** A file in `web/languages` holds the words of each other language, with the English text as the key. A test compares the files.

**Name the same version in `Cargo.toml` and `open-home.json`.** A test compares them, and the release compares the tag.

**Do not comment code.** Documentation comments on functions, types and modules are fine. Enum variants, fields, and lines inside a body get none.

**Test what broke.** A fix comes with a test that fails without it. Tests talk to `crates/pretend`, never to a real provider.

## Boundaries

Do not read the documents of the plugin or a backup into a chat, a log or a commit. Do not put a place where somebody lives into a test, a picture or a request. Do not force-push `main`.

## Git

Commit only when the person asks. Use a conventional commit subject. The path of a change from issue to merge is [CONTRIBUTING.md](CONTRIBUTING.md).
