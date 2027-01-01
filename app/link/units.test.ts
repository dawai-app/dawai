// A setting's value in words, and where its knob points: the same as crates/kit says.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { TEMPO_SCALE, amountAt, amountPlace, amountWords, firstAmount, readAmount, amountRound, roundOf, roundEvery, roundValues, type AmountScale,  asNumber, asValue, atPlace, inFull, amountInFull, noteNames, place, read, readStanding, signs, written, MODES, keyName, keyNotes, noteMenu, pitchClass } from "./units.ts";
import type { SettingInfo } from "./messages.ts";

type Scale = Pick<SettingInfo, "unit" | "moves" | "low" | "high" | "choices">;
const file = new URL("../../crates/kit/units.json", import.meta.url);

test("each value reads as it does in the core, and its knob points the same way", () => {
  const all = JSON.parse(readFileSync(file, "utf8")) as (Scale & { values: { value: number; written: string; place: number }[] })[];
  assert.equal(all.length, 12, "every unit but a recording and words, which have no number");
  for (const { values, ...s } of all) for (const v of values) {
    const shown = inFull(s, v.value);
    assert.equal(shown.replaceAll("−", "-"), v.written, `${s.unit} ${v.value}`); // the same, but for the minus a person reads
    if (s.unit !== "choice") assert.ok(!/-\d/.test(shown), `${shown} has a hyphen for a minus`);
    // And back: what's written reads as a value that's written the same.
    const back = read(s, v.written);
    assert.ok("value" in back && inFull(s, back.value) === shown, `${s.unit} “${v.written}” reads as ${JSON.stringify(back)}`);
    assert.ok(Math.abs(place(s, v.value) - v.place) < 2e-5, `${s.unit} ${v.value} is at ${place(s, v.value)}, not ${v.place}`);
  }
});

const HZ: Scale = { unit: "hz", moves: "semitones", low: 20, high: 20000 }, LEVEL: Scale = { unit: "level", moves: "evenly", low: -60, high: 6 };
const KIND: Scale = { unit: "choice", moves: "never", choices: ["Low", "Band", "High"] }, ALL: Scale[] = [HZ, LEVEL, { unit: "ms", moves: "times", low: 0.1, high: 10000 }, { unit: "ratio", moves: "times", low: 1, high: 20 }, { unit: "percent", moves: "evenly", low: 0, high: 100 }, { unit: "semitones", moves: "evenly", low: -48, high: 48 }];

test("a screen writes three figures of Hz and ms, and what's typed is taken whole", () => {
  const ms: Scale = { unit: "ms", moves: "times", low: 0.1, high: 20000 };
  assert.deepEqual([3.82226, 82, 999.6, 1234.567].map((x) => written(ms, x)), ["3.82 ms", "82 ms", "1 s", "1.23 s"]);
  assert.deepEqual([33.3333, 999.999, 12345.67].map((x) => written(HZ, x)), ["33.3 Hz", "1 kHz", "12.3 kHz"]);
  assert.deepEqual([read(ms, "3.82226 ms"), read(HZ, "1.23457 kHz")], [{ value: 3.82226 }, { value: 1234.57 }]);
});

test("a person reads few decimals, and a typing box has them all", () => {
  const say = (unit: SettingInfo["unit"], x: number) => written({ unit, moves: "evenly", low: -60, high: 100 }, x);
  assert.deepEqual([say("level", -19.41), say("db", -6), say("db", -0.04), say("semitones", 0.004), say("semitones", -7.123), say("percent", 33.333), say("percent", -0.04), say("ratio", 1.25), say("ratio", 5.4999), say("beats", 0.125), say("beats", 1 / 3), say("beats", 1.0001)],
    ["−19.4 dB", "−6 dB", "0 dB", "0 st", "−7.12 st", "33.3 %", "0 %", "1.25:1", "5.5:1", "0.125 beats", "0.333 beats", "1 beat"]);
  assert.equal(inFull(LEVEL, -19.41), "−19.41 dB");
  const db: AmountScale = { unit: "db", moves: "evenly", low: -24, high: 24 }, times: AmountScale = { unit: "hz", moves: "times", low: 0.1, high: 10 };
  assert.deepEqual([amountWords(db, 6.25), amountInFull(db, 6.25), amountWords(db, -0.04), amountWords(times, 1.189207)], ["+6.3 dB", "+6.25 dB", "0 dB", "×1.19"]);
});

test("a knob gives values short enough to read, exact at its ends, and a small step always moves it", () => {
  assert.deepEqual([atPlace(HZ, 0), atPlace(HZ, 1), atPlace(HZ, 0.5)], [20, 20000, 632]);
  assert.deepEqual([atPlace(LEVEL, 0), atPlace(LEVEL, 1), atPlace(LEVEL, 0.8001)], [-60, 6, -7.19]);
  for (const s of ALL) for (const way of [1, -1]) for (let at = 0.5, i = 0; i < 480; i++) {
    const next = place(s, atPlace(s, at + 0.001 * way) as number);
    assert.ok(way * (next - at) > 0, `${s.unit} stays at ${atPlace(s, at)}`);
    at = next;
    if (at <= 0 || at >= 1) break;
  }
});

test("choices, switches and values of another sort", () => {
  assert.deepEqual([0, 0.4, 0.8, 1].map((at) => atPlace(KIND, at)), ["Low", "Band", "High", "High"]);
  assert.deepEqual([asNumber(KIND, "High"), asNumber(KIND, "Gone")], [2, undefined]);
  const on: Scale = { unit: "switch", moves: "never" };
  assert.deepEqual([atPlace(on, 0.2), atPlace(on, 0.9), asNumber(on, true), written(on, 1)], [false, true, 1, "on"]);
  assert.deepEqual([asNumber({ unit: "beats", moves: "times" }, { ticks: 320 }), asNumber(HZ, { whole: 3 }), asNumber(HZ, { id: "a4" })], [1 / 3, 3, undefined]);
});

test("notes are named by the song's key, with ♭ and ♯, as dawai spells them for agents", () => {
  const blacks = (key: string) => [61, 63, 66, 68, 70].map((pitch) => written({ unit: "pitch" } as Scale, pitch, noteNames(key))).join(" ");
  const sharps = "C♯4 D♯4 F♯4 G♯4 A♯4", flats = "D♭4 E♭4 G♭4 A♭4 B♭4";
  for (const [key, says] of [["F minor", flats], ["E minor", sharps], ["D minor", "C♯4 E♭4 G♭4 A♭4 B♭4"], ["A minor", sharps], ["Bb lydian", flats], ["F# major", sharps], ["No key", sharps]] as const) assert.equal(blacks(key), says, key);
  assert.equal(signs("Bass/Answer: Ab1 to G#-1, not Ab, C4 or Cab1"), "Bass/Answer: A♭1 to G♯−1, not Ab, C4 or Cab1");
  assert.equal(signs("Set Threshold to -18 dB (was -6.5 dB) on Take-2"), "Set Threshold to −18 dB (was −6.5 dB) on Take-2");
});

test("a key is written with ♭ and ♯, and each mode's menu has its own names", () => {
  assert.deepEqual(["Db major", "F# minor", "D dorian", "Bb major", undefined].map(keyName), ["D♭ major", "F♯ minor", "D dorian", "B♭ major", "No key"]);
  const black = (mode: (typeof MODES)[number]) => keyNotes(mode).filter((n) => n.length > 1).join(" ");
  assert.deepEqual(MODES.map((m) => `${m}: ${black(m)}`), [
    "major: Db Eb Gb Ab Bb", "minor: C# Eb F# G# Bb", "dorian: C# Eb F# Ab Bb", "phrygian: C# D# F# G# Bb", "lydian: Db Eb Gb Ab Bb", "mixolydian: Db Eb F# Ab Bb", "locrian: C# D# F# G# A#",
  ]);
  // The same key on the piano, by the new mode's name: G♭ major to minor is F♯ minor.
  assert.equal(keyNotes("minor")[pitchClass("Gb")], "F#");
  // However the song spells it, that's what the menu has in that note's place.
  assert.deepEqual([noteMenu("C# major")[1], noteMenu("Cb major")[11], noteMenu("E# minor")[5]], ["C#", "Cb", "E#"]);
  assert.deepEqual(noteMenu(undefined), keyNotes("major"));
});

// The texts in units.json's `read` lists, which the core's reader is held to as well.
test("a typed value reads as it does in the core, and what the core refuses is refused", () => {
  const all = JSON.parse(readFileSync(file, "utf8")) as (Scale & { read: { text: string; value: number | null }[] })[];
  for (const line of all) {
    // The range is the check's, not the reader's: wide open, but a level's lowest is what "off" reads as.
    const s: Scale = line.choices ? line : { ...line, low: line.unit === "level" ? line.low : -1e9, high: 1e9 };
    assert.ok(line.read.length, `${line.unit} has nothing to read`);
    for (const { text, value } of line.read) {
      const got = read(s, text);
      if (value === null) assert.ok("wrong" in got, `${line.unit} takes “${text}”`);
      else assert.deepEqual(got, { value }, `${line.unit} “${text}”`);
    }
  }
  // Not in the list: a half of a count, words for a recording.
  for (const [s, text] of [[{ unit: "count", moves: "evenly", low: 1, high: 64 }, "2.5"], [{ unit: "sample", moves: "never" }, "1"], [{ unit: "text", moves: "never" }, "1"]] as [Scale, string][]) assert.ok("wrong" in read(s, text), `${s.unit} takes “${text}”`);
});

test("what's read goes into the song as it was typed", () => {
  const scales: Scale[] = [...ALL, KIND, { unit: "switch", moves: "never" }, { unit: "pitch", moves: "never", low: 0, high: 127 }, { unit: "beats", moves: "times", low: 0, high: 64 }, { unit: "count", moves: "evenly", low: 0, high: 64 }];
  for (const s of scales) { const x = s.unit === "hz" ? 1600 : 1; assert.equal(asNumber(s, asValue(s, x)), x, s.unit); }
  assert.deepEqual([asValue(HZ, 1600), asValue(KIND, 2), asValue({ unit: "switch", moves: "never" }, 1)], [1600, "High", true]);
});

test("what can't be taken says why", () => {
  const says = (s: Scale, text: string) => (read(s, text) as { wrong?: string }).wrong;
  assert.deepEqual([says(HZ, ""), says(HZ, "3 dB"), says(HZ, "1 Hz"), says(LEVEL, "7"), says(KIND, "Saw"), says({ unit: "count", moves: "evenly", low: 1, high: 8 }, "2.5"), says({ unit: "beats", moves: "times", low: 0, high: 4 }, "1/4")], [
    "Type a value such as 800 Hz or A2", "Type a value such as 800 Hz or A2", "From 20 Hz to 20 kHz", "From off to 6 dB", "One of Low, Band, High", "A whole number from 1 to 8", "A fraction needs its unit, such as 1/4 beat",
  ]);
});

test("an amount reads in its setting's unit and back again, and typing past the end says how far it goes", () => {
  const all: [AmountScale, number, string][] = [
    [{ unit: "hz", moves: "semitones", low: -119.6, high: 119.6 }, 12, "+12 semitones"],
    [{ unit: "semitones", moves: "evenly", low: -96, high: 96 }, -1, "−1 semitone"],
    [{ unit: "db", moves: "evenly", low: -66, high: 66 }, 6, "+6 dB"],
    [{ unit: "percent", moves: "evenly", low: -100, high: 100 }, 20, "+20 %"],
    [{ unit: "ms", moves: "times", low: 0.0001, high: 10000 }, 2, "×2"],
    [{ unit: "count", moves: "evenly", low: -63, high: 63 }, 3, "+3"],
  ];
  for (const [scale, x, words] of all) {
    assert.equal(amountWords(scale, x), words);
    assert.deepEqual([readAmount(scale, words), readAmount(scale, `up to ${words}`)], [{ value: x }, { value: x }], words);
    assert.ok(Math.abs(amountAt(scale, amountPlace(scale, x)) - x) <= Math.abs(x) / 50, words);
    assert.equal(amountAt(scale, 0.5), scale.moves === "times" ? 1 : 0, words);
  }
  const [hz, , db, , times, count] = all.map(([s]) => s);
  assert.deepEqual(readAmount(hz!, "300"), { wrong: "Type a value such as +12 semitones" }); // it may mean Hz
  assert.deepEqual(readAmount(times!, "+2"), { wrong: "Type a value such as ×2" }); // +0.5 would be half as long
  assert.deepEqual(readAmount(count!, "1.5"), { wrong: "A whole number from −63 to +63" });
  assert.deepEqual(readAmount(db!, "+90 dB"), { wrong: "From −66 dB to +66 dB" });
});

test("a new connection goes a quarter of the way, and never more than 6 dB or ×2", () => {
  const first = (unit: AmountScale["unit"], moves: AmountScale["moves"], high: number) => firstAmount({ unit, moves, low: moves === "times" ? 1 / high : -high, high });
  assert.equal(first("level", "evenly", 66), 6, "a level");
  assert.equal(first("db", "evenly", 48), 6, "anything in dB");
  assert.equal(first("db", "evenly", 12), 3);
  assert.equal(first("hz", "semitones", 96), 24);
  assert.equal(first("hz", "semitones", 119.59), 29.9, "as round as dragging leaves it");
  assert.equal(first("percent", "evenly", 100), 25);
  assert.equal(first("count", "evenly", 2), 1, "a whole number, and never none");
  assert.equal(first("beats", "times", 64), 2);
  assert.equal(first("beats", "times", 4), 1.41);
});

test("how far a macro moves the tempo: the slider goes to 60 either way, and what's typed to 380", () => {
  assert.deepEqual([amountPlace(TEMPO_SCALE, 0), amountPlace(TEMPO_SCALE, -100), amountAt(TEMPO_SCALE, 0.75)], [0.5, 0, 30]);
  assert.deepEqual(["-20", "up to +7.5 bpm", "-380 bpm"].map((x) => readAmount(TEMPO_SCALE, x)), [{ value: -20 }, { value: 7.5 }, { value: -380 }]);
  assert.deepEqual(["400", "fast"].map((x) => readAmount(TEMPO_SCALE, x)), [{ wrong: "From −380 bpm to +380 bpm" }, { wrong: "Type a value such as −20 bpm" }]);
});

test("what's typed on a control: a bare number is in the unit that stands there, and a pan stays on its side", () => {
  const ms: Scale = { unit: "ms", moves: "times", low: 0.1, high: 20000 }, pan = { id: "pan", unit: "percent", moves: "evenly", low: -100, high: 100 } as const;
  const is = (s: Scale & { id?: string }, text: string, stands: string) => { const r = readStanding(s, text, stands); return "value" in r ? r.value : r.wrong; };
  assert.deepEqual([is(HZ, "800", "420 Hz"), is(HZ, "8", "1.2 kHz"), is(HZ, "800 Hz", "1.2 kHz"), is(HZ, "A2", "1.2 kHz")], [800, 8000, 800, 110]);
  assert.deepEqual([is(ms, "2", "1.5 s"), is(ms, "2", "82 ms"), is(ms, "2", "82\u00a0ms")], [2000, 2, 2]);
  assert.deepEqual([is(LEVEL, "−6", "off"), is(LEVEL, "-6", "−12 dB")], [-6, -6]);
  assert.deepEqual(["40", "-40", "+40", "40 % right", "40 left"].map((t) => is(pan, t, "30 % left")), [-40, -40, 40, 40, -40]);
  assert.deepEqual(["40", "Center", "-40"].map((t) => is(pan, t, "Centre")), [40, 0, -40]);
  assert.deepEqual([is(pan, "140", "Centre"), is(pan, "-30 left", "Centre"), is(pan, "loud", "Centre")], ["From 100 % left to 100 % right", "Type a value such as 30 % left or Centre", "Type a value such as 30 % left or Centre"]);
});

test("the round values of each unit, with both ends always among them", () => {
  const some = (unit: string, low: number, high: number, from = low, to = high) => roundValues(unit, low, high).filter((x) => x >= from && x <= to);
  assert.deepEqual(some("semitones", -48, 48, -2, 2), [-2, -1, 0, 1, 2]);
  assert.deepEqual(some("semitones", -1, 1, -0.2, 0.2), [-0.2, -0.1, 0, 0.1, 0.2]);
  assert.deepEqual(some("level", -70, 6, -70, -68), [-70, -69, -68]);
  assert.deepEqual(some("percent", 0, 100, 0, 15), [0, 5, 10, 15]);
  assert.deepEqual(some("percent", 0, 720, 0, 75), [0, 25, 50, 75]);
  assert.deepEqual(some("hz", 20, 20000, 20, 40), [20, 25, 30, 40]);
  assert.deepEqual(some("hz", 20, 20000, 800, 1500), [800, 1000, 1200, 1500]);
  assert.deepEqual(some("ms", 0, 500, 0, 0.2), [0, 0.1, 0.12, 0.15, 0.2]);
  assert.deepEqual(some("ratio", 1, 20, 1, 2.5), [1, 1.25, 1.5, 1.75, 2, 2.5]);
  assert.deepEqual(some("ratio", 1, 20, 9.5, 12), [9.5, 10, 11, 12]);
  assert.deepEqual(some("beats", 0.0625, 8, 0.25, 1), [0.25, 0.333333, 0.5, 0.666667, 0.75, 1]);
  assert.deepEqual(some("hz", 33, 90), [33, 40, 50, 60, 80, 90]);
});

test("a knob at a round place means exactly that value, and one that only has steps has none", () => {
  const scales: Scale[] = [...ALL, { unit: "beats", moves: "times", low: 0.03125, high: 64 }, { unit: "hz", moves: "semitones", low: 0.01, high: 40 }];
  for (const s of scales) {
    const round = roundOf(s)!;
    for (const x of roundValues(s.unit, s.low!, s.high!)) {
      assert.equal(atPlace(s, round(place(s, x))), x, `${s.unit} ${x}`);
    }
  }
  const tune: Scale = { unit: "semitones", moves: "evenly", low: -48, high: 48 }, round = roundOf(tune)!;
  assert.equal(atPlace(tune, round(place(tune, 0.3))), 0);
  // From between two, and from a round one, the arrows go to the next that way, and stop at the end.
  assert.deepEqual([0.3, 0, 48].map((x) => atPlace(tune, round(place(tune, x), 1))), [1, 1, 48]);
  assert.deepEqual([0.3, 0, -48].map((x) => atPlace(tune, round(place(tune, x), -1))), [0, -1, -48]);
  assert.equal(roundOf(KIND), undefined);
  assert.equal(roundOf({ unit: "count", moves: "evenly", low: 1, high: 8 }), undefined);
});

test("a cable's amount goes to the round values of its unit, and a place in a recording every step of the way", () => {
  const times: AmountScale = { unit: "hz", moves: "times", low: 0.25, high: 4 }, semis: AmountScale = { unit: "hz", moves: "semitones", low: -48, high: 48 };
  assert.equal(amountAt(times, amountRound(times)!(amountPlace(times, 2.1))), 2);
  assert.equal(amountAt(semis, amountRound(semis)!(amountPlace(semis, 11.6))), 12);
  assert.equal(amountAt(TEMPO_SCALE, amountRound(TEMPO_SCALE)!(amountPlace(TEMPO_SCALE, 18))), 20);
  const every = roundEvery(0.3), near = (x: number) => Math.round(x * 100) / 100;
  assert.deepEqual([0.1, 0.4, 0.9, 0.97].map((x) => near(every(x))), [0, 0.3, 0.9, 1]);
  assert.deepEqual([near(every(0.3, 1)), near(every(0.3, -1)), near(every(1, -1)), near(every(0.95, 1))], [0.6, 0, 0.9, 1]);
});
