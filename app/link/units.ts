// How a setting's value is written, and where its knob points: the same answers as crates/kit/src/describe/units.rs.
// crates/kit/units.json has examples of every unit, and a test on each side reads it.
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
const MODES: Record<string, number> = { lydian: 1, major: 0, mixolydian: -1, dorian: -2, minor: -3, phrygian: -4, locrian: -5 };
const named = new Map<string, readonly string[]>();

function namesIn(key: string) {
  const [, letter = "", sign = "", mode = ""] = /^([A-G])([#b]?) (\w+)$/.exec(key) ?? [];
  const home = LETTERS[letter], by = MODES[mode], sharp = sign === "#" ? 7 : sign === "b" ? -7 : 0;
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

/** A sentence of dawai's, which writes "Ab1", as the window shows it: "A♭1". */
export const signs = (text: string) => text.replace(/\b([A-G])([b#])(?=-?\d+\b)/g, (_, letter: string, sign: string) => letter + (sign === "b" ? "♭" : "♯"));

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

/** And what a song keeps for that number. */
const asValue = (s: Scale, x: number): Value => (s.unit === "choice" ? s.choices![x]! : s.unit === "switch" ? x > 0 : x);

/** Such as "1.2 kHz", "off" or "Sine". `names`: of the notes. Without them a note is as dawai writes it. */
export function written(s: Scale, x: number, names: readonly string[] = NOTES): string {
  const n = digits(x);
  switch (s.unit) {
    case "level": if (x <= ends(s)[0]) return "off"; // it goes on to dB
    case "db": return `${n} dB`;
    case "hz": return n >= 1000 ? `${digits(n / 1000)} kHz` : `${n} Hz`;
    case "ms": return n >= 1000 ? `${digits(n / 1000)} s` : `${n} ms`;
    case "semitones": return `${signed(x)} st`;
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
  const a = toScale(s, low), wide = toScale(s, high) - a, x = fromScale(s, a + wide * at);
  if (s.moves === "never" || s.unit === "count") return asValue(s, Math.round(s.moves === "never" ? low + (high - low) * at : x));
  const step = 10 ** Math.floor(Math.log10((high - low) / 1000));
  const round = s.moves === "evenly" ? digits(Math.round(x / step) * step) : digits(x, wide > 7.2 ? 3 : 4);
  return Math.max(low, Math.min(high, round));
}
