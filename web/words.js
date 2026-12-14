/** How times, distances and the words of the weather are written. */

import { el, icon, say } from "./kit.js";

/** The language of the page, with the region of the browser when it speaks the same one. The region decides between 22:00 and 10 PM. */
const language = () => {
  const spoken = document.documentElement.lang || "en";
  return navigator.language.split("-")[0] === spoken ? navigator.language : spoken;
};

/** A real minus, and no minus before a zero. */
export function number(value, digits = 0) {
  const text = value.toLocaleString(language(), { minimumFractionDigits: digits, maximumFractionDigits: digits });
  return (/[1-9]/.test(text) ? text : text.replace("-", "")).replace("-", "−");
}

/** A temperature in what the person reads. The plugin has only Celsius, and Fahrenheit is fine enough without a decimal. */
export const degrees = (value, digits = 0) => (window.openHome?.degrees === "fahrenheit" ? `${number(value * 1.8 + 32)}°` : `${number(value, digits)}°`);

export const percent = (value) => `${number(value)}%`;

const at = (seconds) => new Date(seconds * 1000);

const write = (seconds, zone, options) => new Intl.DateTimeFormat(language(), { timeZone: zone, ...options }).format(at(seconds));

export const time = (seconds, zone) => write(seconds, zone, { hour: "numeric", minute: "2-digit" });

export const hour = (seconds, zone) => write(seconds, zone, { hour: "numeric" });

const dateIn = (seconds, zone) => new Intl.DateTimeFormat("en-CA", { timeZone: zone }).format(at(seconds));

export const today = (zone) => dateIn(Date.now() / 1000, zone);

const upper = (text) => text.charAt(0).toLocaleUpperCase(language()) + text.slice(1);

/** Today, tomorrow or the name of the day. */
export function day(seconds, zone) {
  const date = dateIn(seconds, zone);
  if (date === today(zone)) {
    return say("Today");
  }
  if (date === dateIn(Date.now() / 1000 + 86_400, zone)) {
    return say("Tomorrow");
  }
  return upper(write(seconds, zone, { weekday: "long" }));
}

/** The short name of a day that is written like 2026-12-15. */
export const weekday = (date) => new Intl.DateTimeFormat(language(), { weekday: "short", timeZone: "UTC" }).format(new Date(`${date}T12:00:00Z`));

/** Kilometres as a person says them: the closer, the finer. */
export function distance(kilometres) {
  if (kilometres < 1) {
    return `${number(Math.max(50, Math.round(kilometres * 20) * 50))} m`;
  }
  return `${number(kilometres, kilometres < 10 ? 1 : 0)} km`;
}

const LEVELS = {
  "very-good": ["Very good", "Very good air", "on"],
  good: ["Good", "Good air", "on"],
  moderate: ["Moderate", "Moderate air", ""],
  sufficient: ["Sufficient", "Poor air", "signal"],
  bad: ["Bad", "Bad air", "signal"],
  "very-bad": ["Very bad", "Very bad air", "signal"],
};

/** The verdict about the air in one word, or with the word for air beside it. */
export function level(name, isWhole = false) {
  const [word, whole, tone] = LEVELS[name] ?? [];
  return word ? el("small", { className: tone }, say(isWhole ? whole : word)) : null;
}

export const levelText = (name) => say((LEVELS[name] ?? ["", ""])[1]);

const HAZARDS = {
  "freezing-rain": "Freezing rain",
  ice: "Ice",
  snow: "Snow",
  blizzard: "Snowstorm",
  rain: "Heavy rain",
  thunder: "Thunderstorms",
  wind: "Strong wind",
  fog: "Dense fog",
  frost: "Hard frost",
  "spring-frost": "Ground frost",
  heat: "Heat",
  thaw: "Thaw",
  flood: "Flood",
  tornado: "Tornado",
  hurricane: "Hurricane",
};

export const hazard = ({ hazard: name, title }) => (name ? say(HAZARDS[name]) : title);

/** When a warning holds. One that has begun says only when it ends. */
export function when({ from, until }, zone) {
  const ends = { day: day(until, zone), until: time(until, zone) };
  if (from <= Date.now() / 1000) {
    return ends.day === say("Today") ? say("Until {until}", ends) : say("Until {day} {until}", { ...ends, day: ends.day.toLocaleLowerCase(language()) });
  }
  const starts = { day: day(from, zone), from: time(from, zone) };
  return starts.day === ends.day
    ? say("{day} from {from} to {until}", { ...starts, until: ends.until })
    : say("From {from} to {until}", { from: `${starts.day.toLocaleLowerCase(language())} ${starts.from}`, until: `${ends.day.toLocaleLowerCase(language())} ${ends.until}` });
}

/** The start alone, for where there is little room. */
export function begins({ from, until }, zone) {
  return from <= Date.now() / 1000 ? say("Until {until}", { until: time(until, zone) }) : say("{day} from {from}", { day: day(from, zone), from: time(from, zone) });
}

const FALLING = {
  rain: { starts: "Rain starts", stops: "Rain stops", lasts: "Rain all the time" },
  snow: { starts: "Snow starts", stops: "Snow stops", lasts: "Snow all the time" },
  sleet: { starts: "Sleet starts", stops: "Sleet stops", lasts: "Sleet all the time" },
  "freezing-rain": { starts: "Freezing rain starts", stops: "Freezing rain stops", lasts: "Freezing rain all the time" },
  thunder: { starts: "A storm starts", stops: "The storm stops", lasts: "Storms all the time" },
};

export const falling = ({ change, sky }) => (change === "dry" ? say("No rain or snow") : say((FALLING[sky] ?? FALLING.rain)[change]));

const SKIES = {
  clear: "Clear",
  fair: "Partly cloudy",
  cloudy: "Cloudy",
  fog: "Fog",
  drizzle: "Drizzle",
  rain: "Rain",
  sleet: "Sleet",
  snow: "Snow",
  "freezing-rain": "Freezing rain",
  thunder: "Thunderstorms",
};

/** The picture of a sky, with its name for who cannot see it. */
export function sky(name, isDay = true, size = 24) {
  const shape = !isDay && (name === "clear" || name === "fair") ? `${name}-night` : name;
  return el("span", { className: "sky", role: "img", ariaLabel: say(SKIES[name]) }, icon(shape, size));
}

/** Where a provider gets it from, for one kind of information. */
export function origin(subject, { provider, isModel, station }) {
  if (provider === "home") {
    return station?.name ?? "";
  }
  if (subject === "warnings") {
    return say(provider === "imgw" ? "Your county" : "The weather service of the country");
  }
  if (isModel) {
    return say(subject === "forecast" ? "Weather model" : "A model, not a measurement");
  }
  const away = { distance: distance(station?.distance ?? 0) };
  return say(provider === "sensor-community" ? "Measured by neighbors, {distance} away" : "Measured {distance} away", away);
}

export const titleOf = ({ provider, title }) => (provider === "home" ? say(title) : title);
