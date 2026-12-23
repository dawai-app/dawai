// Bars, beats and seconds, turned into each other for any time signatures and tempo changes. The same maths as
// crates/time, in TypeScript: crates/time/examples.json holds both to the same answers.
//
// A position is in ticks from the start of the song, a whole number unless it says otherwise. A place before the start,
// such as a count-in, works too: the first signature and tempo carry on backwards, through bars 0, -1 and so on.
//
// Build a TimeMap when the signatures or tempos change. After that, asking it where something is, every frame, reserves
// nothing: only `bars` makes a list, so keep that until the map or the stretch shown changes.

/** How finely time is divided. */
export const TICKS_PER_QUARTER = 960;

/** From `at` on, a bar has `top` beats, each one a `bottom`th of a whole note. It always starts a new bar. */
export interface SignatureChange {
  at: number;
  top: number; // 1 to 32
  bottom: number; // 1, 2, 4, 8, 16 or 32
}

/** From `at` on, `bpm` quarter notes a minute. One that glides moves in a straight line, against ticks, to the next. */
export interface TempoChange {
  at: number;
  bpm: number; // 20 to 400
  glides: boolean;
}

/** The lines a change can land on. A number is every so many bars, counted from the last signature change. */
export type Line = "beat" | "bar" | number;

/** One bar. `at`, `length` and `beat` are in quarter notes, unlike the rest of this file: it's what the window draws in. */
export interface BarStart {
  bar: number;
  at: number; // where it starts
  length: number; // shorter than its signature says when a change cuts it
  beat: number; // how long one of its beats is: 1 in 4/4, 0.5 in 7/8
  since: number; // bars since the last signature change, so 0 on the change itself
}

/** What was wrong and what's allowed, in words for a person. */
export class TimeError extends Error {}

interface Signature extends SignatureChange {
  bar: number; // the bar it starts
  beatLength: number; // ticks
  barLength: number; // ticks
}

interface Tempo {
  at: number;
  seconds: number;
  bpm: number;
  slope: number; // how much the tempo rises with each tick, 0 when it holds
}

/** How many ticks go by in a second at 1 quarter note a minute. */
const TICKS_A_SECOND = TICKS_PER_QUARTER / 60;

/** The nearest whole number, halves away from zero, as Rust rounds. */
const round = (n: number) => Math.sign(n) * Math.round(Math.abs(n));

/** The remainder that is never negative. */
const remainder = (n: number, by: number) => ((n % by) + by) % by;

// While the tempo glides, each tick takes 1 / (tempo * TICKS_A_SECOND) seconds. Added up, that's
//   seconds = ln(1 + slope * ticks / bpm) / (slope * TICKS_A_SECOND)
// Below it's written as the time at a steady tempo, times how far the glide bends it, which stays exact for even the
// slightest glide.

function secondsAfter({ bpm, slope }: Tempo, ticks: number) {
  const steady = ticks / (bpm * TICKS_A_SECOND), rise = (slope * ticks) / bpm;
  return rise === 0 ? steady : steady * (Math.log1p(rise) / rise);
}

function ticksAfter({ bpm, slope }: Tempo, seconds: number) {
  const steady = seconds * bpm * TICKS_A_SECOND, rise = slope * seconds * TICKS_A_SECOND;
  return rise === 0 ? steady : steady * (Math.expm1(rise) / rise);
}

/** Which of the parts, in order, a place is in: the last one that starts at or before it, or else the first. */
function part<K extends string>(parts: readonly Record<K, number>[], key: K, place: number) {
  let low = 0, high = parts.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (parts[middle]![key] <= place) low = middle + 1;
    else high = middle;
  }
  return Math.max(low, 1) - 1;
}

/** Puts changes in order. Refuses them unless one is at the start and no two are at the same place. */
function inOrder<T extends { at: number }>(kind: string, changes: readonly T[]): T[] {
  const sorted = [...changes].sort((a, b) => a.at - b.at), first = sorted[0]?.at;
  if (first !== 0) {
    throw new TimeError(first !== undefined && first < 0
      ? `There is a ${kind} change at tick ${first}, before the song. The first one has to be at tick 0, the start.`
      : `The song has no ${kind} at its start. The first one has to be at tick 0.`);
  }
  const twice = sorted.find((c, i) => c.at === sorted[i + 1]?.at);
  if (twice) throw new TimeError(`There are two ${kind} changes at tick ${twice.at}. There can be only one at each place.`);
  return sorted;
}

function readSignatures(changes: readonly SignatureChange[]) {
  const signatures: Signature[] = [];
  for (const { at, top, bottom } of inOrder("signature", changes)) {
    const refuse = (allowed: string) => new TimeError(`The signature ${top}/${bottom} at tick ${at} isn't allowed. ${allowed}.`);
    if (!Number.isInteger(top) || top < 1 || top > 32) throw refuse("The top number can be 1 to 32");
    if (![1, 2, 4, 8, 16, 32].includes(bottom)) throw refuse("The bottom number can be 1, 2, 4, 8, 16 or 32");
    const last = signatures.at(-1);
    // A bar the change cuts short still counts.
    const bar = last ? last.bar + Math.ceil((at - last.at) / last.barLength) : 1;
    const beatLength = (4 * TICKS_PER_QUARTER) / bottom;
    signatures.push({ at, top, bottom, bar, beatLength, barLength: top * beatLength });
  }
  return signatures;
}

function readTempos(changes: readonly TempoChange[]) {
  const sorted = inOrder("tempo", changes), tempos: Tempo[] = [];
  for (const [i, { at, bpm, glides }] of sorted.entries()) {
    if (!(bpm >= 20 && bpm <= 400)) {
      throw new TimeError(`The tempo ${bpm} at tick ${at} isn't allowed. It can be 20 to 400 quarter notes a minute.`);
    }
    const last = tempos.at(-1), next = sorted[i + 1];
    const seconds = last ? last.seconds + secondsAfter(last, at - last.at) : 0;
    tempos.push({ at, seconds, bpm, slope: glides && next ? (next.bpm - bpm) / (next.at - at) : 0 });
  }
  return tempos;
}

/** A song's signatures and tempo changes, ready to be asked about any position. */
export class TimeMap {
  // Both are in order, and never empty: the first of each is at tick 0.
  readonly #signatures: Signature[];
  readonly #tempos: Tempo[];

  /** Each list can be in any order. Each needs one at the start of the song, and no two at the same place. */
  constructor(signatures: readonly SignatureChange[], tempos: readonly TempoChange[]) {
    this.#signatures = readSignatures(signatures);
    this.#tempos = readTempos(tempos);
  }

  /** When a position is. It may be between two ticks. */
  seconds(ticks: number): number {
    const i = part(this.#tempos, "at", ticks), tempo = this.#tempos[i]!, next = this.#tempos[i + 1];
    if (ticks < tempo.at) return ticks / (tempo.bpm * TICKS_A_SECOND);
    const seconds = tempo.seconds + secondsAfter(tempo, ticks - tempo.at);
    // Rounding must never put a place after one that comes later.
    return next ? Math.min(seconds, next.seconds) : seconds;
  }

  /** The position at a time, usually between two ticks. */
  ticksAtSeconds(seconds: number): number {
    const i = part(this.#tempos, "seconds", seconds), tempo = this.#tempos[i]!, next = this.#tempos[i + 1];
    if (seconds < tempo.seconds) return seconds * tempo.bpm * TICKS_A_SECOND;
    const ticks = tempo.at + ticksAfter(tempo, seconds - tempo.seconds);
    return next ? Math.min(ticks, next.at) : ticks;
  }

  /** The bar a position is in, counting from 1. */
  barAt(ticks: number): number {
    const s = this.#signatures[part(this.#signatures, "at", ticks)]!;
    return s.bar + Math.floor((ticks - s.at) / s.barLength);
  }

  /** How far into its bar a position is, as musicians say it: from 1, and halfway from beat 3 to 4 is 3.5. */
  beatAt(ticks: number): number {
    const s = this.#signatures[part(this.#signatures, "at", ticks)]!;
    return 1 + remainder(ticks - s.at, s.barLength) / s.beatLength;
  }

  /** The nearest tick to a bar and beat. Refuses a place the song doesn't have. */
  ticksAtBarBeat(bar: number, beat: number): number {
    if (!Number.isInteger(bar) || bar < 1) throw new TimeError(`There is no bar ${bar}. Bars count from 1.`);
    const i = part(this.#signatures, "bar", bar), s = this.#signatures[i]!, next = this.#signatures[i + 1];
    if (!(beat >= 1 && beat < s.top + 1)) {
      throw new TimeError(`There is no beat ${beat} in bar ${bar}. That bar is in ${s.top}/${s.bottom}, so its beats are 1 to ${s.top}, and places between them such as 1.5.`);
    }
    const start = s.at + (bar - s.bar) * s.barLength;
    if (!Number.isSafeInteger(start)) throw new TimeError(`Bar ${bar} is too far away to count in ticks.`);
    const ticks = (beat - 1) * s.beatLength;
    if (next && ticks >= next.at - start) {
      const end = round((1 + (next.at - start) / s.beatLength) * 1000) / 1000;
      throw new TimeError(`There is no beat ${beat} in bar ${bar}. A signature change cuts that bar short, just before beat ${end}.`);
    }
    return start + round(ticks);
  }

  /** The next line from a position. A position exactly on a line is its own answer. */
  next(line: Line, ticks: number): number {
    if (typeof line === "number" && !(Number.isInteger(line) && line >= 1)) throw new TimeError(`There is no line every ${line} bars. It has to be a whole number of bars, 1 or more.`);
    const i = part(this.#signatures, "at", ticks), s = this.#signatures[i]!, next = this.#signatures[i + 1];
    const apart = line === "beat" ? s.beatLength : line === "bar" ? s.barLength : line * s.barLength;
    const past = remainder(ticks - s.at, apart);
    const found = past === 0 ? ticks : ticks + (apart - past);
    // A signature change starts a new bar, and the counting again, so it's a line of each kind.
    return next ? Math.min(found, next.at) : found;
  }

  /** Every bar that has any of itself between `from` and `to`, in ticks, in order. */
  bars(from: number, to: number): BarStart[] {
    const bars: BarStart[] = [];
    let i = part(this.#signatures, "at", from);
    let s = this.#signatures[i]!;
    let since = Math.floor((from - s.at) / s.barLength);
    let at = s.at + since * s.barLength;
    while (at < to) {
      const next = this.#signatures[i + 1];
      const end = next ? Math.min(at + s.barLength, next.at) : at + s.barLength;
      bars.push({
        bar: s.bar + since,
        at: at / TICKS_PER_QUARTER,
        length: (end - at) / TICKS_PER_QUARTER,
        beat: s.beatLength / TICKS_PER_QUARTER,
        since,
      });
      at = end;
      since++;
      if (next && at === next.at) {
        s = next;
        i++;
        since = 0;
      }
    }
    return bars;
  }
}

/**
 * The first whole tick that isn't before a place that may be between two: ask `next` from here for the line after
 * somewhere that's playing. Seconds can't hold every tick exactly, so less than a ten-thousandth past a tick is on it.
 */
export const nextWhole = (ticks: number) => Math.ceil(ticks - 0.0001) + 0; // + 0 turns -0 into 0
