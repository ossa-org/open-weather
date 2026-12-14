/** The page of the plugin. The address says which place is shown, or which widget of it. */

import { drawFace, hourColumn, isThere } from "./faces.js";
import { ask, el, icon, say, speak } from "./kit.js";
import { adding, choosing, sourceRows } from "./sources.js";
import { degrees, hazard, level, when } from "./words.js";

const AWAY_AFTER = 3000;
const REDRAW_EVERY = 60_000;
const HOURS_ON_THE_PAGE = 24;
const main = document.querySelector("main");
const asked = Object.fromEntries(new URLSearchParams(location.search));
document.documentElement.dataset.widget = asked.widget ?? "";
document.documentElement.dataset.size = asked.size ?? "";

/** The words that the rules of IMGW ask for, as they are there. */
const IMGW =
  "Źródłem pochodzenia danych jest Instytut Meteorologii i Gospodarki Wodnej – Państwowy Instytut Badawczy. Dane Instytutu Meteorologii i Gospodarki Wodnej – Państwowego Instytutu Badawczego zostały przetworzone.";

const OWNERS = {
  gios: "GIOŚ - EKOINFONET (CC BY 4.0)",
  inpost: "InPost",
  "sensor-community": "Sensor.Community",
  "open-meteo": "Open-Meteo.com (CC BY 4.0)",
  "met-norway": "MET Norway (CC BY 4.0)",
  nws: "National Weather Service",
  canada: "Environment and Climate Change Canada",
  dwd: "Deutscher Wetterdienst, Bright Sky",
};

let home;
let open = asked.place;
let welcome;

function go(to) {
  open = to;
  draw();
  scrollTo(0, 0);
}

/** A window over the page. What is behind it waits until it is closed. */
function over(make) {
  const dialog = el("dialog", { onclose: () => dialog.remove() });
  dialog.append(make(() => dialog.close()));
  document.body.append(dialog);
  dialog.showModal();
}

const addPlace = () =>
  over((close) =>
    adding((id) => {
      close();
      refresh().then(() => go(id));
    }, close),
  );

const addButton = () => el("button", { type: "button", className: "add", data: { key: "add" }, onclick: addPlace }, icon("plus"), say("Add a place"));

const header = (place) =>
  el(
    "header",
    { className: "bar" },
    home.places.length > 1 ? el("button", { type: "button", className: "round", data: { key: "back" }, ariaLabel: say("All places"), onclick: () => go(undefined) }, icon("back")) : el("i"),
    el("h1", {}, place.name),
    el("i"),
  );

const hero = ({ now, air }) =>
  now &&
  el(
    "section",
    { className: "hero" },
    el("b", {}, degrees(now.temperature, 1)),
    air && level(air.level, true),
  );

const warningTile = (one, zone) =>
  el(
    "article",
    { className: "tile warning" },
    el("i", { className: "disc signal" }, icon("warning", 22)),
    el("strong", {}, hazard(one)),
    el("small", { className: "signal" }, when(one, zone)),
    el("small", {}, say("Degree {degree} of 3", one)),
    el("p", {}, one.text),
  );

const tile = (place, name, size) => isThere(place, name) && el("div", { className: `tile ${size}` }, drawFace(place, name, size));

function rename(place) {
  over((close) => {
    const field = el("input", { value: place.name, maxLength: 60, ariaLabel: say("Name"), required: true });
    const problem = el("small", { className: "signal", role: "alert" });
    const send = async (event) => {
      event.preventDefault();
      try {
        await ask("PATCH", `places/${place.id}`, { name: field.value });
        close();
      } catch ({ message }) {
        problem.textContent = say(message);
      }
    };
    return el("form", { className: "panel", onsubmit: send }, el("h2", {}, say("Name")), field, problem, el("div", { className: "choices" }, el("button", { type: "button", className: "plain", onclick: close }, say("Cancel")), el("button", { className: "main" }, say("Save"))));
  });
}

function remove(place) {
  over((close) => {
    const go_ = async () => {
      close();
      await ask("DELETE", `places/${place.id}`).catch(complain);
      go(undefined);
    };
    return el(
      "div",
      { className: "panel" },
      el("h2", {}, say("Remove {name}?", { name: place.name })),
      el("small", {}, say("Its widgets and its history go too")),
      el("div", { className: "choices" }, el("button", { type: "button", className: "plain", onclick: close }, say("Cancel")), el("button", { type: "button", className: "main danger", onclick: go_ }, say("Remove"))),
    );
  });
}

const settings = (place) =>
  el(
    "section",
    {},
    el("h2", {}, say("Sources")),
    el(
      "div",
      { className: "tile settings" },
      sourceRows(place.sources, (subject) => over((close) => choosing(place, subject, close))),
      el(
        "div",
        { className: "choices" },
        el("button", { type: "button", className: "plain", data: { key: "rename" }, onclick: () => rename(place) }, say("Rename")),
        el("button", { type: "button", className: "plain", data: { key: "remove" }, onclick: () => remove(place) }, say("Remove")),
      ),
    ),
    addButton(),
  );

/** Who the numbers are from. Their licences ask for it, and the plugin works some out on its own. */
function credits({ sources }) {
  const providers = new Set(Object.values(sources).map(({ provider }) => provider));
  const owners = [...providers].map((provider) => OWNERS[provider]).filter(Boolean);
  const lines = [
    owners.length > 0 && el("p", {}, say("Data from {names}. Some numbers are worked out from it here.", { names: owners.join(", ") })),
    providers.has("imgw") && el("p", { lang: "pl" }, IMGW),
  ].filter(Boolean);
  return lines.length > 0 && el("footer", {}, lines);
}

const placePage = (place) => [
  header(place),
  hero(place),
  place.warnings.length > 0 && el("section", { className: "tiles" }, place.warnings.map((one) => warningTile(one, place.zone))),
  place.forecast && el("section", { className: "tile hours", tabIndex: 0, role: "group", ariaLabel: say("Hours") }, place.forecast.hours.slice(0, HOURS_ON_THE_PAGE).map((one) => hourColumn(one, place.zone))),
  el("section", { className: "tiles" }, tile(place, "days", "wide"), tile(place, "day", "wide"), tile(place, "air", "wide"), tile(place, "airing", "wide")),
  el("section", { className: "tiles" }, tile(place, "rain", "small"), tile(place, "air", "small"), tile(place, "wind", "small"), tile(place, "sun", "mini")),
  home.mayManage && settings(place),
  credits(place),
];

const overview = () => [
  el(
    "section",
    { className: "tiles" },
    home.places.map((place) =>
      el(
        "button",
        { type: "button", className: "tile small open", data: { key: place.id }, onclick: () => go(place.id) },
        el("strong", {}, place.name),
        place.now ? el("b", { className: "huge" }, degrees(place.now.temperature, 1)) : el("small", {}, say("No data")),
        place.warnings[0] ? el("small", { className: "signal" }, hazard(place.warnings[0])) : place.air && level(place.air.level, true),
      ),
    ),
  ),
  home.mayManage && addButton(),
];

function content() {
  const place = home.places.find(({ id }) => id === open) ?? (home.places.length === 1 && !asked.widget ? home.places[0] : undefined);
  if (asked.widget) {
    return [place ? drawFace(place, asked.widget, asked.size) : el("p", { className: "face" }, say("This place is gone"))];
  }
  if (place) {
    return placePage(place);
  }
  if (home.places.length > 0) {
    return overview();
  }
  return [home.mayManage ? (welcome ??= el("section", { className: "welcome" }, adding(() => refresh()))) : el("p", { className: "welcome" }, say("No places yet"))];
}

/** Draws all of it again and gives the focus back. */
function draw() {
  if (!home) {
    return;
  }
  const shown = content().filter(Boolean);
  if (shown[0] === welcome && main.contains(welcome)) {
    return;
  }
  const focused = document.activeElement?.closest("main [data-key]")?.dataset.key;
  const across = main.querySelector(".hours")?.scrollLeft;
  main.replaceChildren(...shown);
  main.ariaBusy = "false";
  if (across) {
    main.querySelector(".hours")?.scrollTo({ left: across });
  }
  if (focused) {
    main.querySelector(`[data-key="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
  }
}

async function refresh() {
  try {
    home = await ask("GET", "home");
    if (home.places.length > 0) {
      welcome = undefined;
    }
    draw();
  } catch (problem) {
    complain(problem);
  }
}

let notice;

function complain(problem) {
  console.error(problem);
  notice?.remove();
  notice = el("p", { className: "notice", role: "alert" }, say(problem.message));
  document.body.append(notice);
  setTimeout((shown) => shown.remove(), 6000, notice);
}

main.ariaBusy = "true";
await speak(document.documentElement.lang);
window.addEventListener("open-home", async ({ detail }) => {
  await speak(detail.language);
  welcome = undefined;
  draw();
});
setInterval(draw, REDRAW_EVERY);

let away;
const changes = new EventSource("api/changes");
changes.onmessage = refresh;
changes.onopen = () => {
  clearTimeout(away);
  away = undefined;
  document.documentElement.dataset.away = "false";
  refresh();
};
changes.onerror = () => {
  away ??= setTimeout(() => {
    document.documentElement.dataset.away = "true";
  }, AWAY_AFTER);
};
