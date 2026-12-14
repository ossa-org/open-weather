/** Adding a place, and choosing who tells what about it. */

import { ask, el, icon, say } from "./kit.js";
import { distance, origin, titleOf } from "./words.js";

const PAUSE_MS = 350;
const SUBJECTS = {
  now: ["thermometer", "Now"],
  forecast: ["fair", "Forecast"],
  air: ["air", "Air"],
  warnings: ["warning", "Warnings"],
};

const button = (properties, ...children) => el("button", { type: "button", ...properties }, ...children);

const waiting = () => el("i", { className: "waiting", role: "status", ariaLabel: say("Looking around") });

const said = (text) => el("p", { className: "said" }, text);

/** A heading with the way back on its left. */
const heading = (title, back) =>
  el(
    "header",
    { className: "bar" },
    back ? button({ className: "round", ariaLabel: say("Back"), onclick: back }, icon("back")) : el("i"),
    el("h2", {}, title),
    el("i"),
  );

const option = (title, under, { isChosen, leads, onclick }) =>
  button(
    { className: "option", ariaPressed: leads ? undefined : String(Boolean(isChosen)), onclick },
    el("span", {}, el("strong", {}, title), under && el("small", {}, under)),
    isChosen ? icon("check", 18) : leads ? icon("more", 18) : null,
  );

/** A field that asks again a moment after the last letter. Late answers to older words are dropped. */
function searching({ label, find, show }) {
  const results = el("div", { className: "options", ariaLive: "polite" });
  let turn = 0;
  let pause;
  const look = async (words) => {
    turn += 1;
    const mine = turn;
    results.replaceChildren(waiting());
    try {
      const found = await find(words);
      if (mine === turn) {
        results.replaceChildren(...show(found, words));
      }
    } catch (problem) {
      if (mine === turn) {
        results.replaceChildren(said(say(problem.message)));
      }
    }
  };
  const field = el("input", {
    type: "search",
    placeholder: label,
    ariaLabel: label,
    autocomplete: "off",
    spellcheck: false,
    oninput: () => {
      clearTimeout(pause);
      pause = setTimeout(look, PAUSE_MS, field.value.trim());
    },
  });
  return { field: el("label", { className: "field" }, icon("search", 16), field), results, look };
}

/** The list of providers for one kind of information. InPost leads to its lockers. */
function providers({ subject, offers, chosen, back, lockers, take, leaveOut }) {
  const [, title] = SUBJECTS[subject];
  return [
    heading(say(title), back),
    el(
      "div",
      { className: "options" },
      offers.map((offer) => {
        const isChosen = chosen?.provider === offer.provider && (offer.provider !== "home" || chosen.station?.id === offer.station?.id);
        const leads = offer.provider === "inpost";
        const shown = isChosen ? chosen : offer;
        const under = leads && !isChosen ? say("Choose a parcel locker with a sensor") : leads ? `${shown.station.name}, ${distance(shown.station.distance ?? 0)}` : origin(subject, shown);
        return option(titleOf(offer), under, { isChosen, leads, onclick: () => (leads ? lockers(offer) : take(offer)) });
      }),
      option(say("Nobody"), say("Leave it out"), { isChosen: !chosen, onclick: leaveOut }),
    ),
  ];
}

function lockerList({ find, chosen, back, take }) {
  const { field, results, look } = searching({
    label: say("Code or street"),
    find,
    show: (found) =>
      found.length === 0
        ? [said(say("No locker with a sensor here"))]
        : found.map((station) => option(station.name, `${station.id}, ${distance(station.distance)}`, { isChosen: chosen === station.id, onclick: () => take(station) })),
  });
  look("");
  return [heading(say("Parcel locker with a sensor"), back), field, results];
}

/** Both the list of providers and the lockers, for a place that is new or old. */
function chooser(panel, { subject, offers, chosen, back, findLockers, take }) {
  const list = () =>
    panel.replaceChildren(
      ...providers({
        subject,
        offers,
        chosen,
        back,
        take,
        leaveOut: () => take(null),
        lockers: (offer) =>
          panel.replaceChildren(
            ...lockerList({
              find: findLockers,
              chosen: chosen?.provider === "inpost" ? chosen.station.id : undefined,
              back: list,
              take: (station) => take({ ...offer, station }),
            }),
          ),
      }),
    );
  list();
}

const plain = (source) => source && { provider: source.provider, station: source.station };

/** The four kinds of information, each with a button for its provider. */
export const sourceRows = (sources, choose) =>
  el(
    "div",
    { className: "sources" },
    Object.entries(SUBJECTS).map(([subject, [shape, title]]) => {
      const source = sources[subject];
      const under = source?.trouble ? el("small", { className: "signal" }, say("Does not answer")) : el("small", {}, source ? origin(subject, source) : say("Left out"));
      return el(
        "div",
        { className: "source" },
        el("i", { className: "disc" }, icon(shape, 22)),
        el("span", { className: "left" }, el("strong", {}, say(title)), under),
        button({ className: "chip", data: { key: `source-${subject}` }, ariaLabel: say("Provider: {name}", { name: say(title) }), onclick: () => choose(subject) }, source ? titleOf(source) : say("Nobody"), icon("swap", 14)),
      );
    }),
  );

/** From a name to a place with its providers. Calls `done` with the id of the new place. */
export function adding(done, cancel) {
  const panel = el("div", { className: "panel" });

  function search() {
    const { field, results } = searching({
      label: say("Town"),
      find: (words) => (words.length < 2 ? [] : ask("GET", `search?${new URLSearchParams({ words, language: document.documentElement.lang.slice(0, 2) })}`)),
      show: (found, words) => {
        if (words.length < 2) {
          return [];
        }
        return found.length === 0 ? [said(say("Nothing has this name"))] : found.map((spot) => option(spot.name, spot.detail, { leads: true, onclick: () => look(spot) }));
      },
    });
    panel.replaceChildren(
      ...(cancel ? [heading(say("Add a place"), cancel)] : [el("i", { className: "disc big" }, icon("place", 32)), el("h1", {}, say("Where should the weather be from?"))]),
      field,
      results,
    );
    field.querySelector("input").focus({ preventScroll: true });
  }

  async function look(spot) {
    panel.replaceChildren(heading(spot.name, search), waiting(), said(say("Looking around")));
    try {
      const { offers, suggested } = await ask("POST", "offers", spot);
      summary(spot, offers, suggested);
    } catch (problem) {
      panel.replaceChildren(heading(spot.name, search), said(say(problem.message)));
    }
  }

  function summary(spot, offers, sources) {
    const again = (changed) => summary(spot, offers, changed);
    const add = async ({ currentTarget }) => {
      currentTarget.disabled = true;
      try {
        const chosen = Object.fromEntries(Object.entries(sources).map(([subject, source]) => [subject, plain(source)]));
        done((await ask("POST", "places", { spot, sources: chosen })).id);
      } catch (problem) {
        panel.append(said(say(problem.message)));
        currentTarget.disabled = false;
      }
    };
    panel.replaceChildren(
      heading(spot.name, search),
      el("small", {}, spot.detail),
      sourceRows(sources, (subject) =>
        chooser(panel, {
          subject,
          offers: offers[subject],
          chosen: sources[subject],
          back: () => again(sources),
          findLockers: (words) => ask("POST", "lockers", { spot, words }),
          take: (source) => {
            const { [subject]: _, ...others } = sources;
            again(source ? { ...others, [subject]: source } : others);
          },
        }),
      ),
      button({ className: "main", onclick: add }, say("Add")),
    );
  }

  search();
  return panel;
}

/** Another provider for a place that is already here. */
export function choosing(place, subject, close) {
  const panel = el("div", { className: "panel" }, heading(say(SUBJECTS[subject][1]), close), waiting());
  const path = `places/${place.id}`;
  const start = async () => {
    const offers = await ask("GET", `${path}/offers`);
    chooser(panel, {
      subject,
      offers: offers[subject],
      chosen: place.sources[subject],
      back: close,
      findLockers: (words) => ask("GET", `${path}/lockers?${new URLSearchParams({ words })}`),
      take: async (source) => {
        panel.replaceChildren(heading(say(SUBJECTS[subject][1]), close), waiting());
        try {
          await ask("PUT", `${path}/sources/${subject}`, plain(source) ?? null);
          close();
        } catch (problem) {
          panel.replaceChildren(heading(say(SUBJECTS[subject][1]), close), said(say(problem.message)));
        }
      },
    });
  };
  start().catch((problem) => panel.replaceChildren(heading(say(SUBJECTS[subject][1]), close), said(say(problem.message))));
  return panel;
}
