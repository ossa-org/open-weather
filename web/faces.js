/** The faces of the widgets. The page of a place is made of the same ones. */

import { el, icon, say } from "./kit.js";
import { begins, degrees, falling, hazard, hour, level, levelText, number, percent, sky, time, titleOf, today, weekday, when } from "./words.js";

const SPACE = "http://www.w3.org/2000/svg";
const FULL_DIAL = 75;
const SNOW_OF_A_FULL_BAR = 1.5;
const HOURS_OF_RAIN = 12;
const FEWEST_HOURS = 3;

function draw(tag, properties, ...children) {
  const element = document.createElementNS(SPACE, tag);
  for (const [name, value] of Object.entries(properties)) {
    element.setAttribute(name, value);
  }
  element.append(...children);
  return element;
}

const disc = (name, size = 22, tone = "") => el("i", { className: `disc ${size > 22 ? "big" : ""} ${tone}` }, icon(name, size));

const face = (kind, ...children) => el("div", { className: `face ${kind}` }, ...children);

const mini = (shape, title, under, tone) => face("row", disc(shape, 22, tone), el("span", { className: "left" }, title, under));

const stack = (...children) => el("div", { className: "stack" }, ...children);

/** Said when the provider has nothing to show. */
function nothing({ sources }, subject, shape) {
  const source = sources[subject];
  const why = source ? say("No data from {name}", { name: titleOf(source) }) : say("No provider");
  return face("stack", disc(shape), el("small", {}, why));
}

/** How steep the line is at each hour. It is flat at a peak, so it never goes over one. */
function slopes(heights) {
  const steps = heights.slice(1).map((height, index) => height - heights[index]);
  return heights.map((_, index) => {
    const [before, after] = [steps[index - 1] ?? steps[index], steps[index] ?? steps[index - 1]];
    return before * after <= 0 ? 0 : (2 * before * after) / (before + after);
  });
}

/** A smooth line through the hours, with a dot at the last one. */
function curve(values, width, height) {
  const low = Math.min(...values);
  const span = Math.max(...values) - low || 1;
  const step = (width - 8) / (values.length - 1);
  const x = (index) => 4 + index * step;
  const heights = values.map((value) => height - 6 - ((value - low) / span) * (height - 12));
  const steep = slopes(heights);
  const path = heights
    .map((y, index) =>
      index === 0
        ? `M${x(0)} ${y}`
        : `C${x(index - 1) + step / 3} ${heights[index - 1] + steep[index - 1] / 3} ${x(index) - step / 3} ${y - steep[index] / 3} ${x(index)} ${y}`,
    )
    .join("");
  const end = values.length - 1;
  return draw(
    "svg",
    { viewBox: `0 0 ${width} ${height}`, width, height, class: "curve", "aria-hidden": true },
    draw("path", { d: `${path}L${x(end)} ${height}L4 ${height}Z`, class: "under" }),
    draw("path", { d: path }),
    draw("circle", { cx: x(end), cy: heights[end], r: 3.5, class: "dot" }),
  );
}

function lastDay({ history, zone }, width, height) {
  if (history.length < FEWEST_HOURS) {
    const since = history[0] && time(history[0].at, zone);
    return el("small", { className: "waits" }, since ? say("Being written down since {time}", { time: since }) : say("Being written down"));
  }
  return curve(history.map(({ temperature }) => temperature), width, height);
}

const outsideMini = ({ now }) => mini("thermometer", el("b", {}, degrees(now.temperature, 1)), el("small", {}, say("Outside")));

const outside = ({ now, air }) =>
  face(
    "stack tight",
    el("b", { className: "huge" }, degrees(now.temperature, 1)),
    now.humidity !== null && el("small", {}, say("Humidity {percent}", { percent: percent(now.humidity) })),
    air && level(air.level, true),
  );

function day(place) {
  const { history, now, zone } = place;
  const values = history.map(({ temperature }) => temperature);
  const isKnown = values.length >= FEWEST_HOURS;
  return face(
    "wide-stack",
    el(
      "div",
      { className: "ends" },
      el("small", {}, isKnown ? degrees(Math.min(...values), 1) : ""),
      el("b", { className: "large" }, degrees(now.temperature, 1)),
      el("small", {}, isKnown ? degrees(Math.max(...values), 1) : ""),
    ),
    lastDay(place, 324, 78),
    isKnown &&
      el(
        "div",
        { className: "ends" },
        el("small", {}, time(history[0].at, zone)),
        el("small", {}, time(history[Math.floor(history.length / 2)].at, zone)),
        el("small", {}, say("now")),
      ),
  );
}

const TRENDS = { rising: "hPa, rising", steady: "hPa, steady", falling: "hPa, falling" };

const cell = (shape, value, name) => el("div", {}, icon(shape), el("b", {}, value), el("small", {}, name));

function all(place) {
  const { now, air } = place;
  return face(
    "stack",
    el("b", { className: "huge" }, degrees(now.temperature, 1)),
    air && level(air.level, true),
    lastDay(place, 316, 92),
    el(
      "div",
      { className: "cells" },
      now.humidity !== null && cell("humidity", percent(now.humidity), say("Humidity")),
      now.pressure !== null && cell("pressure", number(now.pressure), now.trend ? say(TRENDS[now.trend]) : "hPa"),
      air?.pm25 != null && cell("air", number(air.pm25), "PM2.5"),
    ),
  );
}

const airMini = ({ air }) => mini("air", el("strong", {}, say("Air")), level(air.level));

function ring(share, inner) {
  const size = 132;
  const radius = 57;
  const around = 2 * Math.PI * radius;
  const arc = (part, name) =>
    draw("circle", { cx: size / 2, cy: size / 2, r: radius, class: name, "stroke-dasharray": `${around * 0.75 * part} ${around}`, transform: `rotate(135 ${size / 2} ${size / 2})` });
  return el(
    "div",
    { className: "dial" },
    draw("svg", { viewBox: `0 0 ${size} ${size}`, width: size, height: size, "aria-hidden": true }, arc(1, "track"), arc(Math.min(1, Math.max(0.005, share)), "fill")),
    stack(...inner),
  );
}

function air({ air: { pm25, pm10, level: name } }) {
  const [value, title] = pm25 === null ? [pm10, "PM10"] : [pm25, "PM2.5"];
  return face("stack dialed", ring(value / FULL_DIAL, [el("b", { className: "large" }, number(value)), el("small", {}, title)]), level(name));
}

function bar(name, value, share) {
  return el(
    "div",
    { className: "bar" },
    el("small", {}, name),
    el("i", {}, el("em", { className: share > 1 ? "over" : "", style: { width: `${Math.min(100, share * 100)}%` } })),
    el("b", {}, number(value)),
  );
}

function airWide({ air: { pm25, pm10, overNorm, level: name } }) {
  const parts = [
    ["PM2.5", pm25, overNorm.pm25],
    ["PM10", pm10, overNorm.pm10],
  ].filter(([, value]) => value !== null);
  const [worst, , times] = parts.reduce((one, other) => (other[2] > one[2] ? other : one));
  return face(
    "bars",
    el("strong", {}, levelText(name)),
    ...parts.map((part) => bar(...part)),
    el("small", {}, times > 1.05 ? say("{name} is {times} × the WHO norm", { name: worst, times: number(times, 1) }) : say("Within the WHO norm")),
  );
}

const ADVICE = { open: "A good time to air", briefly: "Air briefly", "keep-shut": "Keep the windows shut" };
const REASONS = { "clean-air": "The air is clean", "dirty-air": "The air is dirty", cold: "It is cold outside", heat: "It is hot outside" };

const airing = ({ airing: { advice, reason, humidity } }) =>
  face(
    "halves",
    disc("air", 34),
    stack(
      el("strong", { className: "title" }, say(ADVICE[advice])),
      el("small", {}, say(REASONS[reason])),
      humidity !== null && el("small", {}, say("Humidity {percent} once warm", { percent: percent(humidity) })),
    ),
  );

function wind({ now: { wind: blowing } }) {
  const arrow = blowing.from === null ? [] : [draw("path", { d: "M19 66L3 57V75Z", class: "arrow", transform: `rotate(${blowing.from - 270} 66 66)` })];
  return face(
    "stack",
    el(
      "div",
      { className: "dial" },
      draw("svg", { viewBox: "0 0 132 132", width: 132, height: 132, "aria-hidden": true }, draw("circle", { cx: 66, cy: 66, r: 56, class: "track thin" }), ...arrow),
      stack(el("b", { className: "large" }, number(blowing.speed)), el("small", {}, "km/h")),
    ),
  );
}

export const hourColumn = ({ at, sky: name, isDay, temperature, chance, rain }, zone) =>
  el(
    "div",
    {},
    el("small", {}, hour(at, zone)),
    sky(name, isDay),
    el("b", {}, degrees(temperature)),
    el("small", {}, chance !== null && chance >= 10 ? percent(chance) : chance === null && rain >= 0.1 ? `${number(rain, 1)} mm` : " "),
  );

const hours = ({ forecast, zone }) => face("columns", forecast.hours.slice(0, 6).map((one) => hourColumn(one, zone)));

const days = ({ forecast, zone }) =>
  face(
    "columns",
    forecast.days
      .filter(({ date }) => date > today(zone))
      .slice(0, 5)
      .map(({ date, sky: name, high, low }) => el("div", {}, el("small", {}, weekday(date)), sky(name, true, 26), el("b", {}, degrees(high)), el("small", {}, degrees(low)))),
  );

function rain({ forecast: { hours: ahead, outlook }, zone }) {
  const title = outlook.at === null ? el("strong", { className: "title" }, falling(outlook)) : el("b", { className: "large" }, time(outlook.at, zone));
  return face(
    "stack",
    stack(title, outlook.at !== null && el("small", {}, falling(outlook))),
    el(
      "div",
      { className: "rain", ariaHidden: "true" },
      ahead.slice(0, HOURS_OF_RAIN).map(({ rain: fallen }) => el("i", { className: fallen >= 0.1 ? "wet" : "", style: { height: `${4 + (fallen >= 0.1 ? Math.min(1, fallen / SNOW_OF_A_FULL_BAR) * 34 : 0)}px` } })),
    ),
    el("small", {}, say("Next 12 hours")),
  );
}

function warning({ warnings: [worst], zone }) {
  if (!worst) {
    return face("halves", disc("check", 34), el("strong", { className: "title" }, say("No warnings")));
  }
  return face(
    "halves",
    disc("warning", 34, "signal"),
    stack(
      el("strong", { className: "title" }, hazard(worst)),
      el("small", { className: "signal" }, when(worst, zone)),
      el("small", {}, say("Degree {degree} of 3", worst)),
    ),
  );
}

function warningMini({ warnings: [worst], zone }) {
  return worst
    ? mini("warning", el("strong", {}, hazard(worst)), el("small", { className: "signal" }, begins(worst, zone)), "signal")
    : mini("check", el("strong", {}, say("Warnings")), el("small", {}, say("None")));
}

function sun({ sun: { isUp, next }, zone }) {
  if (!next) {
    return mini(isUp ? "clear" : "clear-night", el("strong", {}, say("Sun")), el("small", {}, say(isUp ? "Up all day" : "Down all day")));
  }
  return mini(next.turn, el("b", {}, time(next.at, zone)), el("small", {}, say(next.turn === "rise" ? "Sunrise" : "Sunset")));
}

/** Each face with what it needs, and the picture for when that is missing. */
const FACES = {
  outside: ["now", "thermometer", { mini: outsideMini, small: outside }],
  day: ["now", "thermometer", { wide: day }],
  all: ["now", "thermometer", { large: all }],
  airing: ["now", "air", { wide: airing }],
  wind: ["now", "air", { small: wind }],
  air: ["air", "air", { mini: airMini, small: air, wide: airWide }],
  hours: ["forecast", "fair", { wide: hours }],
  days: ["forecast", "fair", { wide: days }],
  rain: ["forecast", "rain", { small: rain }],
  warning: ["warnings", "warning", { wide: warning, mini: warningMini }],
  sun: [null, "clear", { mini: sun }],
};

/** Whether the chosen providers can fill it. */
export function isThere(place, name) {
  const [subject] = FACES[name];
  if (subject && !place.sources[subject]) {
    return false;
  }
  return name !== "wind" || place.now?.wind != null;
}

export function drawFace(place, name, size) {
  const [subject, shape, sizes] = FACES[name] ?? [];
  if (!sizes) {
    return face("stack", el("small", {}, say("This widget is gone")));
  }
  const isSilent = subject === "warnings" ? place.sources.warnings?.trouble && place.warnings.length === 0 : subject && place[subject] === null;
  if (isSilent || !isThere(place, name)) {
    return nothing(place, subject, shape);
  }
  return (sizes[size] ?? Object.values(sizes)[0])(place);
}
