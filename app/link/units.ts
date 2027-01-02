// How a setting's value is written, and where its knob points: the same answers as crates/kit/src/describe/units.rs.
// crates/kit/units.json has examples of every unit, and a test on each side reads it.
import type { Round } from "../look/dial.ts";
import { TICKS_PER_QUARTER } from "../time/map.ts";
import type { SettingInfo } from "./messages.ts";
import type { Value } from "./records.ts";

type Scale = Pick<SettingInfo, "unit" | "moves" | "low" | "high" | "choices">;

/** Six digits, as songs keep, and never "-0". */
const digits = (x: number, many = 6) => Number(x.toPrecision(many)) + 0;
const signed = (x: number) => (digits(x) > 0 ? "+" : "") + digits(x);
const NOTES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// How the window names notes in a song's key, with ♭ and ♯. The rule is that of crates/song/src/pitch.rs.
const SHARPS = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const FLATS = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];
/** How many sharps a major key on this letter has, and its pitch. */
const LETTERS: Record<string, [number, number]> = { F: [-1, 5], C: [0, 0], G: [1, 7], D: [2, 2], A: [3, 9], E: [4, 4], B: [5, 11] };
const MODE_SHARPS: Record<string, number> = { lydian: 1, major: 0, mixolydian: -1, dorian: -2, minor: -3, phrygian: -4, locrian: -5 };
const named = new Map<string, readonly string[]>();

function namesIn(key: string) {
  const [, letter = "", sign = "", mode = ""] = /^([A-G])([#b]?) (\w+)$/.exec(key) ?? [];
  const home = LETTERS[letter], by = MODE_SHARPS[mode], sharp = sign === "#" ? 7 : sign === "b" ? -7 : 0;
  if (!home || by === undefined || home[0] + sharp + by >= 0) return SHARPS;
  // Half a step below a home note without a sign leads up to it, so it's a sharp: C♯ in D minor.
  const leads = sign ? -1 : (home[1] + 11) % 12;
  return FLATS.map((name, step) => (step === leads ? SHARPS[step]! : name));
}

/** The twelve names in a song's key, such as "F minor". Sharps when it has none. Worked out once for each key. */
export function noteNames(key: string): readonly string[] {
  let names = named.get(key);
  if (!names) named.set(key, (names = namesIn(key)));
  return names;
}

/** A minus as a person reads it. Typing takes either. */
const MINUS = "−", minus = (text: string) => text.replace(/-(?=\d)/g, MINUS);

/** A sentence of dawai's, which writes "Ab1", as the window shows it: "A♭1". */
export const signs = (text: string) => text.replace(/(?<![\p{L}\d])-(?=\d+(\.\d+)?[ \u00a0]?(dB|st|%|bpm|semitones?|beats?|ms|s|Hz|kHz)(?!\p{L}))/gu, MINUS).replace(/\b([A-G])([b#])(?=-?\d+\b)/g, (_, letter: string, sign: string) => letter + (sign === "b" ? "♭" : "♯")).replace(/(?<=[A-G][♭♯]?)-(?=\d\b)/g, MINUS);

/** Where a value is on the scale it's moved along, and back: in doublings, or as it is. A semitone is part of a doubling. */
const toScale = ({ moves }: Scale, x: number) => (moves === "semitones" || moves === "times" ? Math.log2(x) : x);
const fromScale = ({ moves }: Scale, x: number) => (moves === "semitones" || moves === "times" ? 2 ** x : x);

/** From one end to the other. A choice is counted from 0, and off and on are 0 and 1. */
const ends = (s: Scale): [number, number] => (s.unit === "choice" ? [0, Math.max(0, (s.choices?.length ?? 1) - 1)] : s.unit === "switch" ? [0, 1] : [s.low ?? 0, s.high ?? 0]);

/** The number a value stands for: a choice's place among the others. None for a recording or words. */
export function asNumber(s: Scale, value: Value | undefined): number | undefined {
  if (value && typeof value === "object") value = "ticks" in value ? value.ticks / TICKS_PER_QUARTER : "whole" in value ? value.whole : "number" in value ? Number(value.number) : "switch" in value ? value.switch : undefined;
  if (typeof value === "boolean") return Number(value);
  if (typeof value === "string") { const at = s.choices?.indexOf(value) ?? -1; return at < 0 ? undefined : at; }
  return value;
}

/** And what a song keeps for that number, exactly. */
export const asValue = (s: Scale, x: number): Value => (s.unit === "choice" ? s.choices![x]! : s.unit === "switch" ? x > 0 : x);

/** The most decimals a person reads of a value that isn't moving, without zeros at the end. Hz and ms have three figures. */
const PLACES: Partial<Record<SettingInfo["unit"], number>> = { level: 1, db: 1, semitones: 2, percent: 1, ratio: 2, beats: 3 };
const short = (x: number, places: number | undefined) => (places === undefined ? digits(x) : Number(digits(x).toFixed(places)) + 0); // never "-0"

/** Such as "1.2 kHz", "−19.4 dB", "off" or "Sine", as a person reads it. `names`: of the notes. Without them a note is as
 *  dawai writes it. */
export function written(s: Scale, x: number, names: readonly string[] = NOTES): string {
  return words(s, x, names, true);
}
/** The same with all of it, as dawai writes it to agents: what a typing box opens with, so nothing is lost. */
export function inFull(s: Scale, x: number, names: readonly string[] = NOTES): string {
  return words(s, x, names, false);
}
function words(s: Scale, x: number, names: readonly string[], rounded: boolean): string {
  return s.unit === "choice" ? asKept(s, x, names, rounded) : minus(asKept(s, x, names, rounded)); // a choice is a name
}
function asKept(s: Scale, x: number, names: readonly string[], rounded: boolean): string {
  const n = short(x, rounded ? PLACES[s.unit] : undefined), figures = rounded ? 3 : 6;
  /** Rounded before the unit is picked, so it's never "1000 Hz". */
  const big = (unit: string, thousands: string) => { const m = digits(n, figures); return m >= 1000 ? `${digits(m / 1000, figures)} ${thousands}` : `${m} ${unit}`; };
  switch (s.unit) {
    case "level": if (x <= ends(s)[0]) return "off"; // it goes on to dB
    case "db": return `${n} dB`;
    case "hz": return big("Hz", "kHz");
    case "ms": return big("ms", "s");
    case "semitones": return `${signed(n)} st`;
    case "percent": return `${n} %`;
    case "beats": return n === 1 ? "1 beat" : `${n} beats`;
    case "ratio": return `${n}:1`;
    case "pitch": return `${names[((Math.round(x) % 12) + 12) % 12]}${Math.floor(Math.round(x) / 12) - 1}`;
    case "choice": return s.choices?.[x] ?? String(n);
    case "switch": return x ? "on" : "off";
    case "count": return String(n);
    default: return "";
  }
}

/** The same for a number that's on the move, which is told about 30 times a second: with as many digits from one moment
 *  to the next, so the words don't jump about in width. */
export function moving(s: Scale, x: number, names: readonly string[] = NOTES): string {
  return s.unit === "choice" ? written(s, Math.round(x), names) : minus(onTheMove(s, x, names));
}
function onTheMove(s: Scale, x: number, names: readonly string[]): string {
  const fixed = (n: number, many: number) => (Number(n.toFixed(many)) === 0 ? 0 : n).toFixed(many);
  /** Three figures: "8.20", "82.0", "820". */
  const three = (n: number) => fixed(n, Math.abs(n) < 9.995 ? 2 : Math.abs(n) < 99.95 ? 1 : 0);
  switch (s.unit) {
    case "level": return x <= ends(s)[0] ? "off" : `${fixed(x, 1)} dB`;
    case "db": return `${fixed(x, 1)} dB`;
    case "hz": return Math.abs(x) >= 999.5 ? `${three(x / 1000)} kHz` : `${three(x)} Hz`;
    case "ms": return Math.abs(x) >= 999.5 ? `${three(x / 1000)} s` : `${three(x)} ms`;
    case "semitones": return `${Number(x.toFixed(1)) > 0 ? "+" : ""}${fixed(x, 1)} st`;
    case "percent": return `${fixed(x, 0)} %`;
    case "beats": return `${fixed(x, 2)} beats`;
    case "ratio": return `${fixed(x, 1)}:1`;
    case "choice": case "count": return written(s, Math.round(x), names);
    case "switch": return written(s, Number(x > 0.5), names);
    default: return written(s, x, names);
  }
}

// Reading what's typed: as `Setting::read` and `Setting::check` in crates/kit, case by case.

/** A number as Rust reads one, such as "2.5", "+3" or "1e3". Not "0x10" or "Infinity". */
const PLAIN = /^[+-]?(\d+(\.\d*)?|\.\d+)(e[+-]?\d+)?$/;
const plain = (text: string) => (PLAIN.test(text.trim()) ? Number(text) : NaN);

/** "2.5" or "1/3". */
function readNumber(text: string): number | undefined {
  const at = text.indexOf("/"), x = at < 0 ? plain(text) : plain(text.slice(0, at)) / plain(text.slice(at + 1));
  return Number.isFinite(x) ? x : undefined;
}

/** "C4", "C#4", "Db4" or "D♭4", in small letters. */
function readPitch(text: string): number | undefined {
  const [, letter = "", sign, octave] = /^([a-g])([#♯b♭])?([+-]?\d+)$/.exec(text) ?? [];
  const home = { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 }[letter];
  if (home === undefined) return undefined;
  const from = (Number(octave) + 1) * 12;
  if (Math.abs(from) >= 2 ** 31) return undefined;
  return from + home + (sign === "#" || sign === "♯" ? 1 : sign ? -1 : 0);
}

/** "43.6535 hz" of "43.6535 hz (f1)". */
function withoutNote(text: string) {
  const [, value, note = ""] = /^([^(]*)\((.*)\)$/.exec(text) ?? [];
  return readPitch(note) === undefined ? text : value!.trimEnd();
}

/** The units that may follow a number, and how many of the setting's own each is. */
const TIMES: Record<string, Record<string, number>> = {
  hz: { hz: 1, khz: 1000, k: 1000 }, semitones: { st: 1, semitone: 1, semitones: 1 }, db: { db: 1 }, level: { db: 1 }, percent: { "%": 1, percent: 1 },
  ms: { ms: 1, s: 1000, sec: 1000, second: 1000, seconds: 1000 }, beats: { beat: 1, beats: 1 }, ratio: { ":1": 1 }, count: {}, pitch: {},
};
const WHOLE = new Set(["count", "pitch", "choice", "switch"]);

/** A number with its unit, or a note. */
function readUnit(unit: string, text: string): number | undefined {
  if (unit === "pitch") return readPitch(text) ?? readNumber(text);
  if (unit === "hz") {
    const pitch = readPitch(text);
    if (pitch !== undefined) { const hz = digits(440 * 2 ** ((pitch - 69) / 12)); return Number.isFinite(hz) ? hz : undefined; }
    text = withoutNote(text);
  }
  const units = TIMES[unit], end = text.search(/[a-z%:]/), [number, after] = end < 0 ? [text, ""] : [text.slice(0, end), text.slice(end)];
  // To a musician "1/16" is a note, which is a quarter of a beat. So it isn't guessed.
  if (!units || (unit === "beats" && !after && number.includes("/"))) return undefined;
  const times = after ? units[after] : 1, x = readNumber(number);
  if (times === undefined || x === undefined) return undefined;
  return WHOLE.has(unit) ? x * times : digits(x * times); // 1.23457 times 1000 isn't quite 1234.57
}

const SUCH_AS: Record<string, string> = { hz: "800 Hz or A2", semitones: "+12 st", db: "−6 dB", level: "−6 dB or off", percent: "35 %", ms: "120 ms or 1.5 s", beats: "2 beats", ratio: "4:1", count: "3", pitch: "C4" };

/** The other way round from `written`: what a typed value stands for, such as "1.6 kHz", "off", "saw" or "A2" in Hz. A plain
 *  number is in the unit itself. What can't be read, or is out of range, says why. `names`: of the notes, to say so. */
export function read(s: Scale, text: string, names: readonly string[] = NOTES): { value: number } | { wrong: string } {
  // dawai writes a space that never breaks before a unit, and whoever copies that has to be understood.
  const tidied = text.replaceAll("\u00a0", " ").replaceAll("\u2212", "-").trim().toLowerCase();
  const choices = s.unit === "switch" ? ["off", "on"] : s.unit === "choice" ? (s.choices ?? []) : undefined;
  if (choices) {
    const at = choices.findIndex((c) => c.toLowerCase() === tidied);
    return at < 0 ? { wrong: s.unit === "switch" ? "Type off or on" : `One of ${choices.join(", ")}` } : { value: at };
  }
  if (s.unit === "sample" || s.unit === "text") return { wrong: "This isn’t a number" };
  const [low, high] = ends(s), value = s.unit === "level" && tidied === "off" ? low : readUnit(s.unit, tidied);
  if (value === undefined) return { wrong: s.unit === "beats" && tidied.includes("/") ? "A fraction needs its unit, such as 1/4 beat" : `Type a value such as ${SUCH_AS[s.unit]}` };
  // As the core, which keeps fewer digits: or 0.1 ms would be below a lowest of 0.1.
  const x = Math.fround(value), inside = x >= Math.fround(low) && x <= Math.fround(high);
  if (inside && (!WHOLE.has(s.unit) || Number.isInteger(x))) return { value };
  const range = `from ${written(s, low, names)} to ${written(s, high, names)}`;
  return { wrong: inside ? `A whole number ${range}` : `From${range.slice(4)}` };
}

/** What `read` takes, and two things a person means by what stands in the field, `stands`, such as "4.2 kHz": a bare number is
 *  in that unit. A pan is in the words it's shown in, "30 % left" or "Centre", and a bare number stays on the side that stands
 *  there. With a sign it's "-" for left and "+" for right. */
export function readStanding(s: Scale & { id?: string }, text: string, stands: string, names: readonly string[] = NOTES): { value: number } | { wrong: string } {
  const tidied = text.replaceAll("\u00a0", " ").replaceAll("\u2212", "-").trim().toLowerCase();
  if (isPan(s)) return readPan(s, tidied, stands);
  const thousands = readNumber(tidied) !== undefined && (s.unit === "hz" ? / khz$/i : s.unit === "ms" ? /\d s$/ : undefined)?.test(stands.replaceAll("\u00a0", " "));
  return read(s, thousands ? tidied + (s.unit === "hz" ? " khz" : " s") : text, names);
}

export const isPan = (s: Scale & { id?: string }) => s.id === "pan" && s.unit === "percent" && s.low === -100 && s.high === 100;

/** A pan in a person's words, by its number: -30 is "30 % left". */
export const panWords = (x: number) => (Math.round(x) ? `${Math.abs(Math.round(x))} % ${x < 0 ? "left" : "right"}` : "Centre");

function readPan(s: Scale, tidied: string, stands: string): { value: number } | { wrong: string } {
  const [, sign = "", number, side] = /^([+-]?)(\d+(?:\.\d*)?|\.\d+)\s*(?:%|percent)?\s*(left|right)?$/.exec(tidied) ?? [];
  const centre = tidied === "centre" || tidied === "center";
  if (!centre && (number === undefined || (sign && side))) return { wrong: "Type a value such as 30 % left or Centre" };
  const left = side ? side === "left" : sign ? sign === "-" : /left$/.test(stands);
  const value = centre ? 0 : digits(Number(number) * (left ? -1 : 1));
  const [low, high] = ends(s);
  return value >= low && value <= high ? { value } : { wrong: `From ${panWords(low)} to ${panWords(high)}` };
}

/** Where a knob points for this, from 0 to 1. */
export function place(s: Scale, x: number) {
  const [low, high] = ends(s).map((e) => toScale(s, e)) as [number, number];
  return high > low ? Math.max(0, Math.min(1, (toScale(s, x) - low) / (high - low))) : 0;
}

/** The value a knob means when it points here. It has no more digits than a person can set: the smallest step a key makes
 *  still changes it. */
export function atPlace(s: Scale, at: number): Value {
  const [low, high] = ends(s);
  if (at <= 0 || high <= low) return asValue(s, low);
  if (at >= 1) return asValue(s, high);
  // A round value is kept exactly, so that a third of a beat stays one.
  const exact = on(roundsOf(s), at);
  if (exact !== undefined) return asValue(s, exact);
  const a = toScale(s, low), wide = toScale(s, high) - a, x = fromScale(s, a + wide * at);
  if (s.moves === "never" || s.unit === "count") return asValue(s, Math.round(s.moves === "never" ? low + (high - low) * at : x));
  const step = 10 ** Math.floor(Math.log10((high - low) / 1000));
  const round = s.moves === "evenly" ? digits(Math.round(x / step) * step) : digits(x, wide > 7.2 ? 3 : 4);
  return Math.max(low, Math.min(high, round));
}

// Round values: what Shift goes to, while dragging and with the arrows. plan/look.md, "Round values".

const SERIES = [1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8];
const BEATS = [1 / 32, 1 / 16, 1 / 8, 1 / 4, 1 / 3, 1 / 2, 2 / 3, 3 / 4, 1, 1.5, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64];

/** The round numbers of a unit from `low` to `high`, both of which are always among them. */
export function roundValues(unit: string, low: number, high: number): number[] {
  const every = (step: number) => Array.from({ length: Math.max(0, Math.floor(high / step) - Math.ceil(low / step) + 1) }, (_, i) => (Math.ceil(low / step) + i) * step);
  /** 100, 120, 150 … 800, 1000. Down to 0.1 where the setting goes to nothing or past it, and the same below zero. */
  const series = () => {
    const far = Math.max(Math.abs(low), Math.abs(high)), first = low > 0 ? Math.floor(Math.log10(low)) : -1;
    const all = [];
    for (let tens = first; 10 ** tens <= far; tens++) all.push(...SERIES.map((x) => x * 10 ** tens));
    return low > 0 ? all : [...all.map((x) => -x), 0, ...all];
  };
  const inner = unit === "semitones" ? every(high - low <= 2 ? 0.1 : 1)
    : unit === "db" || unit === "level" ? every(1)
    : unit === "percent" ? every(high - low > 400 ? 25 : 5)
    : unit === "hz" || unit === "ms" ? series()
    : unit === "beats" ? BEATS
    : unit === "ratio" ? [...every(0.25).filter((x) => x < 2), ...every(0.5).filter((x) => x >= 2 && x <= 10), ...every(1).filter((x) => x > 10)]
    : unit === "bpm" ? every(5) : [];
  return [...new Set([low, ...inner.map((x) => digits(x)).filter((x) => x > low && x < high).sort((a, b) => a - b), high])];
}

/** Round values, each with its place from 0 to 1, lowest first. */
type Rounds = { x: number; at: number }[];
const on = (all: Rounds | undefined, at: number) => all?.find((o) => Math.abs(o.at - at) < 1e-9)?.x;
/** The nearest of these places, or with `way` the next one that way. */
const along = (places: readonly number[]): Round => (at, way) => {
  if (!way) return places.reduce((a, b) => (Math.abs(b - at) < Math.abs(a - at) ? b : a));
  // A song keeps fewer digits than this works with, so what's next is a little way off.
  const past = places.filter((p) => (p - at) * way > 1e-6);
  return (way > 0 ? past[0] : past.at(-1)) ?? at;
};

const settingRounds = new WeakMap<Scale, Rounds | undefined>(), settingRound = new WeakMap<Scale, Round | undefined>();
function roundsOf(s: Scale): Rounds | undefined {
  if (!settingRounds.has(s)) {
    const [low, high] = ends(s), steps = s.moves === "never" || ["count", "pitch", "choice", "switch", "sample", "text"].includes(s.unit);
    settingRounds.set(s, steps || high <= low ? undefined : roundValues(s.unit, low, high).map((x) => ({ x, at: place(s, x) })));
  }
  return settingRounds.get(s);
}
/** A setting's round values, for its control. None for one that only has steps. The same each time, as `reader` is. */
export function roundOf(s: Scale): Round | undefined {
  if (!settingRound.has(s)) { const all = roundsOf(s); settingRound.set(s, all && along(all.map((o) => o.at))); }
  return settingRound.get(s);
}
/** The same for a control that isn't a song's setting: these values, placed by `placeOf`. */
export const roundAlong = (values: readonly number[], placeOf: (x: number) => number): Round => along(values.map(placeOf));
/** And for one that goes evenly from 0, with a round value every `step` of its way. The end is one too. */
export const roundEvery = (step: number): Round => (at, way) => {
  if (!way) { const near = Math.min(1, Math.round(at / step) * step); return 1 - at < Math.abs(near - at) ? 1 : near; }
  const k = way > 0 ? Math.floor(at / step + 1e-3) + 1 : Math.ceil(at / step - 1e-3) - 1;
  return Math.max(0, Math.min(1, k * step));
};

/** A key as the screen writes it, "D♭ major" for "Db major", or "No key". The song keeps b and #. */
export const keyName = (key?: string) => (key ? key.replace(/^([A-G])([b#])/, (_, letter: string, sign: string) => letter + (sign === "b" ? "♭" : "♯")) : "No key");

export const MODES = ["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian"] as const;
export type Mode = (typeof MODES)[number];
/** The five black keys as each mode's key menu names them: the spelling with the fewest sharps or flats (#158). */
const BLACK: Record<Mode, string> = { major: "Db Eb Gb Ab Bb", lydian: "Db Eb Gb Ab Bb", mixolydian: "Db Eb F# Ab Bb", dorian: "C# Eb F# Ab Bb", minor: "C# Eb F# G# Bb", phrygian: "C# D# F# G# Bb", locrian: "C# D# F# G# A#" };

export const readKey = (key?: string) => (key ? { note: key.split(" ")[0]!, mode: key.split(" ")[1] as Mode } : undefined);
/** Which of the twelve keys on a piano a note such as "Db" or "E#" is, from C at 0. */
export const pitchClass = (note: string) => ("C D EF G A B".indexOf(note[0]!) + (note[1] === "#" ? 1 : note[1] === "b" ? -1 : 0) + 12) % 12;
/** The twelve notes of a mode's key menu, as a song keeps them. */
export const keyNotes = (mode: Mode = "major") => { const [a, b, c, d, e] = BLACK[mode].split(" ") as [string, string, string, string, string]; return ["C", a, "D", b, "E", "F", c, "G", d, "A", e, "B"]; };
/** The same, with the song's own spelling in place of the same note. */
export const noteMenu = (key?: string) => { const now = readKey(key), names = keyNotes(now?.mode); if (now) names[pitchClass(now.note)] = now.note; return names; };

// A cable's amount: how far it moves a setting. As `amount_written` and `read_amount` in crates/kit, in a person's words.

/** A setting's unit, how it's moved, and how far a cable may move it. */
export interface AmountScale { unit: SettingInfo["unit"] | "bpm"; moves: SettingInfo["moves"]; low: number; high: number; most?: number } // `most`: typed, it can go further than the slider, up or down
/** How far a macro moves the tempo. It can be as far as from 20 to 400, but a slider that long would be all jumps. */
export const TEMPO_SCALE: AmountScale = { unit: "bpm", moves: "evenly", low: -60, high: 60, most: 380 };
export const FIRST_TEMPO = 10;

/** Where an amount is from 0 to 1. None is in the middle, and what's moved by times is even on both sides of ×1. */
/** The round values of a cable's amount, in the unit it's written in. */
function amountRounds(s: AmountScale): Rounds | undefined {
  const unit = s.moves === "semitones" ? "semitones" : s.moves === "times" ? "ratio" : s.unit;
  if (s.unit === "count" || s.moves === "never") return undefined;
  return roundValues(unit, s.low, s.high).map((x) => ({ x, at: amountPlace(s, x) }));
}
export function amountRound(s: AmountScale): Round | undefined {
  const all = amountRounds(s);
  return all && along(all.map((o) => o.at));
}

export function amountPlace({ moves, low, high }: AmountScale, x: number) {
  const at = moves === "times" ? 0.5 + (0.5 * Math.log(x)) / Math.log(high) : (x - low) / (high - low);
  return Math.max(0, Math.min(1, at));
}

/** The amount there, with no more digits than a person can set. */
export function amountAt(scale: AmountScale, at: number): number {
  const { unit, moves, low, high } = scale, exact = on(amountRounds(scale), at);
  if (exact !== undefined) return exact;
  const step = 10 ** Math.floor(Math.log10((high - low) / 1000));
  const x = moves === "times" ? digits(high ** (2 * at - 1), 3) : unit === "count" ? Math.round(low + (high - low) * at) : digits(Math.round((low + (high - low) * at) / step) * step);
  return Math.max(low, Math.min(high, x));
}

/** How far a new connection goes: a quarter of the way to the highest, or ×2 at most, as round as dragging leaves it. Never
 *  more than 6 dB, so that nothing gets suddenly loud. */
export function firstAmount(scale: AmountScale): number {
  const { unit, moves, high } = scale;
  if (moves === "times") return digits(Math.min(2, high ** 0.25), 3);
  const quarter = high / 4;
  if (unit === "count") return Math.max(1, Math.round(quarter));
  return amountAt(scale, amountPlace(scale, unit === "db" || unit === "level" ? Math.min(6, quarter) : quarter));
}

/** Such as "+12 semitones", "−6 dB", "+20 %", "×2" or "+3". */
export function amountWords(scale: AmountScale, x: number): string {
  return minus(amountKept(scale, x, true));
}
/** The same with all of it, for the typing box. */
export function amountInFull(scale: AmountScale, x: number): string {
  return minus(amountKept(scale, x, false));
}
function amountKept({ unit, moves }: AmountScale, x: number, rounded: boolean): string {
  const as = moves === "times" ? "ratio" : moves === "semitones" ? "semitones" : unit === "bpm" ? undefined : unit;
  const kept = short(x, rounded && as ? PLACES[as] : undefined);
  if (moves === "times") return `×${kept}`;
  const n = signed(kept);
  if (as === "semitones") return `${n} ${Math.abs(kept) === 1 ? "semitone" : "semitones"}`;
  return unit === "db" || unit === "level" ? `${n} dB` : unit === "percent" ? `${n} %` : unit === "bpm" ? `${n} bpm` : n;
}

/** What a typed amount stands for, also as it's shown, after "up to". What can't be read, or is too far, says why. */
export function readAmount(s: AmountScale, text: string): { value: number } | { wrong: string } {
  const tidied = text.replaceAll("\u00a0", " ").replaceAll("\u2212", "-").trim().toLowerCase().replace(/^up to\s*/, "");
  const value = s.moves === "times" ? (tidied.includes("+") ? undefined : readNumber(tidied.replace(/^[x×]/, "")))
    // A plain number may mean Hz, which is what the setting itself is in.
    : s.moves === "semitones" ? (/\p{L}/u.test(tidied) ? readUnit("semitones", tidied) : undefined)
    : s.unit === "bpm" ? readNumber(tidied.replace(/\s*bpm$/, ""))
    : readUnit(s.unit, tidied);
  if (value === undefined) return { wrong: `Type a value such as ${amountWords(s, s.moves === "times" ? 2 : s.moves === "semitones" || s.unit === "semitones" ? 12 : s.unit === "count" ? 3 : s.unit === "bpm" ? -20 : 6)}` };
  const low = s.most === undefined ? s.low : -s.most, high = s.most ?? s.high;
  const x = Math.fround(value), inside = x >= Math.fround(low) && x <= Math.fround(high);
  if (inside && (s.unit !== "count" || Number.isInteger(x))) return { value: digits(value) };
  const range = `${amountWords(s, low)} to ${amountWords(s, high)}`;
  return { wrong: inside ? `A whole number from ${range}` : `From ${range}` };
}
