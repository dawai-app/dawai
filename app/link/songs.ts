// Songs made of records, for the tests and the gallery. They're here to be read and drawn, not to be heard.
import type { NodeInfo, NoteTool, SettingInfo, SoundInfo } from "./messages.ts";
import type { Id, Thing } from "./records.ts";

const setting = (id: string, unit: SettingInfo["unit"], moves: SettingInfo["moves"], more: Partial<SettingInfo> = {}): SettingInfo => ({ id, name: id[0]!.toUpperCase() + id.slice(1), help: "", unit, moves, fast: false, automates: true, ...more, ...(moves !== "never" && { amount: farthest(moves, more.low ?? 0, more.high ?? 0) }) });
/** As dawai works it out: from one end of the range to the other. */
function farthest(moves: SettingInfo["moves"], low: number, high: number) {
  const most = moves === "times" ? high / low : Number((moves === "semitones" ? 12 * Math.log2(high / low) : high - low).toPrecision(6));
  return { low: moves === "times" ? 1 / most : -most, high: most };
}
const node = (id: string, settings: SettingInfo[], more: Partial<NodeInfo> = {}): NodeInfo => ({ id, name: id === "notes" ? "Notes box" : id === "lfo" ? "LFO" : id === "eq" ? "EQ" : id[0]!.toUpperCase() + id.slice(1), about: "", inputs: ["sound"], notes: false, gives: "sound", once: false, holds: false, settings, ...more });
export const NODES: NodeInfo[] = [
  node("in", []), node("out", []), node("mute", [setting("mute", "switch", "never", { start: false })]),
  node("level", [setting("level", "level", "evenly", { low: -60, high: 6, start: 0 }), setting("pan", "percent", "evenly", { low: -100, high: 100, start: 0 })]),
  node("eq", [setting("bass", "db", "evenly", { low: -18, high: 18, start: 0 })]),
  node("limiter", [setting("push", "db", "evenly", { low: -12, high: 24, start: 0 }), setting("ceiling", "db", "evenly", { low: -24, high: 0, start: -1 })], { add: "Holds a ceiling" }),
  node("feed", [setting("level", "level", "evenly", { low: -60, high: 6, start: 0 })]),
  node("stutter", [setting("hold", "switch", "never", { start: false }), setting("slice", "beats", "evenly", { low: 0.03125, high: 4, start: 0.25 })]),
  node("filter", [setting("kind", "choice", "never", { choices: ["Low", "Band", "High"], start: "Low" }), setting("cutoff", "hz", "semitones", { low: 20, high: 20000, start: 1000, fast: true })], { add: "Darker or thinner" }),
  node("compressor", [setting("threshold", "db", "evenly", { low: -60, high: 0, start: -18 })], { inputs: ["sound", "trigger"], add: "Evens loudness" }),
  node("sampler", [setting("tune", "semitones", "evenly", { low: -48, high: 48, start: 0 })], { inputs: [], notes: true, add: "Plays a sample", list: { id: "samples", help: "", each: [
    setting("sample", "sample", "never", { automates: false }),
    setting("lowest", "pitch", "never", { low: 0, high: 127, start: 0 }), setting("highest", "pitch", "never", { low: 0, high: 127, start: 127 }), setting("follow", "switch", "never", { start: true }),
    setting("trim", "db", "evenly", { low: -24, high: 24, start: 0 }), setting("tune", "semitones", "evenly", { low: -48, high: 48, start: 0 }),
    setting("start", "percent", "evenly", { low: 0, high: 100, start: 0 }), setting("end", "percent", "evenly", { low: 0, high: 100, start: 100 }),
    setting("looping", "choice", "never", { choices: ["As recorded", "Off", "On"], start: "As recorded" }), setting("loop_from", "percent", "evenly", { name: "Loop from", low: 0, high: 100, start: 0 }),
    setting("backwards", "switch", "never", { start: false }), setting("pan", "percent", "evenly", { low: -100, high: 100, start: 0 }),
  ] } }),
  // The words are only here: no real node has any yet.
  node("grains", [setting("sample", "sample", "never", { automates: false }), setting("size", "ms", "times", { low: 1, high: 1000, start: 80 }), setting("remark", "text", "never", { start: "", automates: false })], { inputs: [], notes: true, add: "A cloud of tiny pieces" }),
  // All it really has, as it makes the largest box in the Sound tab.
  node("notes", [
    setting("voices", "count", "evenly", { low: 1, high: 64, start: 16 }), setting("play", "choice", "never", { choices: ["Poly", "Mono", "Legato"], start: "Poly" }), setting("glide", "ms", "times", { low: 0.1, high: 5000, start: 0.1 }),
    setting("lowest", "pitch", "evenly", { low: 0, high: 127, start: 0 }), setting("highest", "pitch", "evenly", { low: 0, high: 127, start: 127 }), setting("until", "choice", "never", { choices: ["Let go", "The end"], start: "Let go" }),
    setting("velocity", "percent", "evenly", { low: 0, high: 100, start: 100 }), setting("attack", "ms", "times", { low: 0.1, high: 10000, start: 1 }), setting("decay", "ms", "times", { low: 1, high: 20000, start: 300 }),
    setting("sustain", "percent", "evenly", { low: 0, high: 100, start: 100 }), setting("release", "ms", "times", { low: 1, high: 20000, start: 20 }),
  ], { notes: true, holds: true, once: true, add: "An empty one, for a layer", list: { id: "rows", help: "", each: [] } }),
  node("lfo", [setting("depth", "percent", "evenly", { low: 0, high: 100, start: 100 })], { gives: "control", inputs: [], add: "Back and forth, in time" }),
  node("follow", [setting("release", "ms", "times", { low: 5, high: 5000, start: 150 })], { gives: "control", inputs: ["trigger"] }),
  node("random", [setting("when", "choice", "never", { choices: ["Beat", "Pace", "Note", "Hit"], start: "Beat" })], { gives: "control", inputs: ["trigger"] }),
  node("macro", [setting("value", "percent", "evenly", { low: 0, high: 100, start: 0 })], { gives: "control", inputs: [], once: true }),
  node("saw", [], { inputs: [], notes: true, add: "Bright and buzzing" }), node("noise", [], { inputs: [], add: "Hiss hit" }),
  node("echo", [], { once: true, add: "Repeats in time" }),
  node("envelope", [], { gives: "control", inputs: [], notes: true, add: "Rises and falls with each note" }),
];

const toolSetting = (id: string, unit: SettingInfo["unit"], more: Partial<SettingInfo>) => setting(id, unit, "never", { automates: false, ...more });
const tool = (id: string, settings: SettingInfo[], more: Partial<NoteTool> = {}): NoteTool => ({ id, name: id[0]!.toUpperCase() + id.slice(1), about: "", pitch: false, settings, ...more });
/** One of each sort. The app only knows the tools from dawai's list, so what's here is for tests and the gallery alone. */
export const NOTE_TOOLS: NoteTool[] = [
  tool("snap", [toolSetting("grid", "choice", { choices: ["1/8", "1/16", "1/8 T"], start: "1/16" })], { name: "Quantize", main: "grid", grid: "grid" }),
  tool("swing", [toolSetting("percent", "percent", { name: "Amount", low: 50, high: 70, start: 50 }), toolSetting("notes", "choice", { name: "Which notes", choices: ["1/8", "1/16"], start: "1/16" })], { main: "percent" }),
  tool("humanise", [toolSetting("timing", "percent", { low: 0, high: 100, start: 0 }), toolSetting("velocity", "percent", { low: 0, high: 100, start: 0 }), toolSetting("seed", "count", { low: 0, high: 999_999, start: 1 })], { main: "timing" }),
  tool("transpose", [toolSetting("semitones", "semitones", { low: -48, high: 48, start: 0 })], { pitch: true, main: "semitones" }),
  tool("octave_up", [], { name: "Octave up", pitch: true }),
  tool("octave_down", [], { name: "Octave down", pitch: true }),
  tool("reverse", []),
];

/** As dawai lists them, for tests and the gallery. */
export const SOUNDS: SoundInfo[] = ([["saw", "Saw", "Bright and buzzing"], ["tone", "Tone", "Plain and smooth"], ["fm", "FM pair", "Bells to metal"], ["pluck", "Pluck", "A plucked string"], ["kick", "Kick", "Drum"], ["metal_noise", "Metal noise", "Hi-hat"], ["noise", "Noise", "Hiss hit"]] as const)
  .map(([id, name, about], i): SoundInfo => ({ id, name, about, sort: i < 4 ? "instrument" : "drum" }))
  .concat(([["filter", "Filter", "Darker or thinner"], ["echo", "Echo", "Repeats in time"], ["room", "Room", "Reverb, small to huge"], ["drive", "Drive", "Warm to broken"], ["compressor", "Compressor", "Evens loudness"], ["chorus", "Chorus", "Thicker and wider"], ["phaser", "Phaser", "Sweeping swirl"], ["eq", "EQ", "Bass and treble"], ["width", "Width", "Narrower or wider"], ["gate", "Gate", "Cuts what’s quiet"], ["stutter", "Stutter", "Repeats while on"], ["limiter", "Limiter", "Holds a ceiling"]] as const)
    .map(([id, name, about]): SoundInfo => ({ id, name, about, sort: "effect" })))
  .concat({ id: "clap", name: "Clap", about: "Three hands, one room", sort: "drum" });

/** Makes records, with ids that go up. */
export class Writing {
  readonly song: Thing[] = [{ id: "song", kind: "song", name: "Rain song", key: "F minor" }, { id: "b1", kind: "tempo", at: 0, bpm: 120, then: "hold" }, { id: "g1", kind: "signature", at: 0, top: 4, bottom: 4 }];
  #n = 100;
  add<K extends Thing["kind"]>(kind: K, letter: string, fields: object): Id {
    const id = `${letter}${this.#n++}` as Id;
    this.song.push({ id, kind, ...fields } as Thing);
    return id;
  }
  node(inside: Id, is: string, more: object = {}) { return this.add("node", "n", { in: inside, is, name: is[0]!.toUpperCase() + is.slice(1), on: true, ...more }); }
  cable(from: Id, to: Id, into = "sound", more: object = {}) { return this.add("cable", "w", { from, to, into, ...more }); }
  /** A track with its own four, joined up. `level` is what comes before its mute. */
  track(name: string, order: number, id?: Id) {
    const track = id ?? this.add("track", "t", { name, colour: 1 + (order % 12), order });
    if (id) this.song.push({ id, kind: "track", name, colour: 1, order });
    const [inside, mute, level, out] = ["in", "mute", "level", "out"].map((is) => this.node(track, is, { own: true })) as [Id, Id, Id, Id];
    this.cable(inside, mute); this.cable(mute, level); this.cable(level, out);
    return { track, inside, mute, level, out };
  }
  clip(track: Id, name: string, fields: object, notes: [at: number, pitch: number][] = []) {
    const clip = this.add("clip", "c", { in: track, name, loop: 16, from: 0, ...fields });
    return { clip, notes: notes.map(([at, pitch]) => this.add("note", "x", { in: clip, at, pitch, len: 0.5, vel: 127 })) };
  }
}

/** 30 tracks and 6,000 notes, with 8 boxes and a curve on each track. */
export function large() {
  const w = new Writing();
  w.track("Master", 0, "main");
  const row = Array.from({ length: 8 }, (_, i) => w.add("row", "r", { name: `Row ${i + 1}`, order: i }));
  const first = { note: "x0" as Id, level: "n0" as Id, clip: "c0" as Id };
  for (let t = 0; t < 30; t++) {
    const { track, mute, level } = w.track(`Track ${t + 1}`, t + 1);
    let last: Id | undefined, filter: Id | undefined;
    for (let k = 0; k < 8; k++) {
      const n = w.node(track, k ? "filter" : "sampler", k ? { set: { cutoff: 800 + k } } : {});
      if (last) w.cable(last, n);
      last = n;
      filter = n;
    }
    w.cable(last!, mute);
    w.cable(track, "main", undefined, { tap: "after" });
    for (let c = 0; c < 10; c++) {
      const { clip, notes } = w.clip(track, `Part ${c + 1}`, c < 5 ? { row: row[c] } : { at: (c - 5) * 32, for: 32 }, Array.from({ length: 20 }, (_, i) => [i * 0.75, 40 + ((i * 7) % 24)]));
      if (!t && c === 5) Object.assign(first, { note: notes[3], level, clip });
    }
    const curve = w.add("curve", "v", { node: filter, setting: "cutoff" });
    for (let p = 0; p < 20; p++) w.add("point", "p", { in: curve, at: p * 8, value: 400 + p * 31, then: "line" });
  }
  return { song: w.song, first };
}

/** Sounds inside Notes boxes, named only where someone would: a bass in one, and drums in three. For the gallery. */
export function boxed() {
  const w = new Writing(), plain = (inside: Id, is: string, more: object = {}) => w.node(inside, is, { name: is, ...more }), main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const drums = w.track("Drums", 1), bass = w.track("Bass", 3), energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } });
  const bus = plain(drums.track, "compressor");
  for (const [i, name] of ["Kick", "Hats", "Clap"].entries()) {
    const box = plain(drums.track, "notes", { name }), sampler = plain(box, "sampler"), filter = plain(box, "filter", { set: { cutoff: 4000 }, ...(i === 2 && { on: false }) });
    w.cable(sampler, filter); w.cable(filter, box, "out"); w.cable(box, bus);
    if (i === 1) { w.cable(energy, filter, "cutoff", { amount: 24 }); w.cable(energy, sampler, "tune", { amount: 2 }); w.cable(energy, box, "decay", { amount: 1 }); }
  }
  w.cable(bus, drums.mute); main(drums.track);
  const notes = plain(bass.track, "notes"), saw = plain(notes, "sampler"), filter = plain(notes, "filter", { set: { cutoff: 420 } }), lfo = plain(notes, "lfo", { set: { depth: 40 } }), duck = plain(bass.track, "compressor");
  w.cable(saw, filter); w.cable(lfo, filter, "cutoff", { amount: 12 }); w.cable(filter, notes, "out"); w.cable(notes, duck); w.cable(drums.track, duck, "trigger", { tap: "raw" }); w.cable(duck, bass.mute); w.cable(energy, filter, "cutoff", { amount: 12 }); main(bass.track);
  w.clip(drums.track, "Four floor", { at: 0, for: 64, loop: 4 }, [0, 1, 2, 3].map((at) => [at, 36])); w.clip(bass.track, "Answer", { at: 0, for: 64, loop: 4 }, [[0.5, 33], [1.5, 33], [2.75, 36]]);
  return { song: w.song, bass: bass.track, drums: drums.track, saw, filter, lfo, duck };
}

/** For the gallery: Chord has more boxes than fit in a narrow window, and Bass has some that nobody has joined up: `added`, one that's off
 *  as well, and one inside its Notes box. */
export function unjoined() {
  const w = new Writing(), main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const kick = w.track("Kick", 1), chord = w.track("Chord", 3), bass = w.track("Bass", 5), energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } });
  const drum = w.node(kick.track, "notes", { name: "Kick drum" }), sound = w.node(drum, "sampler"); w.cable(sound, drum, "out"); w.cable(drum, kick.mute); main(kick.track);
  const synth = w.node(chord.track, "notes", { name: "Chord synth" }), saws = ["Left saw", "Right saw"].map((name) => w.node(synth, "sampler", { name })), sides = ["Left", "Right"].map((name) => w.node(synth, "level", { name })), soft = w.node(synth, "filter"), dip = w.node(chord.track, "compressor", { name: "Duck" });
  saws.forEach((saw, i) => { w.cable(saw, sides[i]!); w.cable(sides[i]!, soft); });
  w.cable(soft, synth, "out"); w.cable(synth, dip); w.cable(dip, chord.mute); w.cable(kick.track, dip, "trigger", { tap: "raw" }); w.cable(energy, soft, "cutoff", { amount: 12 }); main(chord.track);
  const notes = w.node(bass.track, "notes", { name: "Bass synth" }), saw = w.node(notes, "sampler", { name: "Saw" }), filter = w.node(notes, "filter"), duck = w.node(bass.track, "compressor", { name: "Duck" });
  const inside = w.node(notes, "filter", { name: "Inner filter" }), added = w.node(bass.track, "filter", { name: "New filter" }), off = w.node(bass.track, "compressor", { name: "Squash", on: false });
  w.cable(saw, filter); w.cable(filter, notes, "out"); w.cable(notes, duck); const last = w.cable(duck, bass.mute); w.cable(energy, filter, "cutoff", { amount: 12 }); w.cable(energy, added, "cutoff", { amount: 12 }); main(bass.track);
  w.clip(kick.track, "Four floor", { at: 0, for: 64, loop: 4 }, [0, 1, 2, 3].map((at) => [at, 36])); w.clip(chord.track, "Off the beat", { at: 0, for: 64, loop: 4 }, [[1.5, 57], [1.5, 60], [1.5, 64]]); w.clip(bass.track, "Answer", { at: 0, for: 64, loop: 4 }, [[0.5, 33], [1.5, 33], [2.75, 36]]);
  return { song: w.song, bass: bass.track, mute: bass.mute, notes, saw, filter, duck, inside, added, off, last };
}

/** One track with three that play recordings: one has a recording and some words, one has neither yet, and one has a recording
 *  with a long name. */
export function recordings() {
  const w = new Writing();
  w.track("Master", 0, "main");
  const vox = w.track("Vox", 7), sample = w.add("sample", "a", { name: "Break 1", file: "1f3a.wav", rate: 44100, frames: 88200, channels: 2 });
  const long = w.add("sample", "a", { name: "Amen break, resampled at 174 and cut", file: "77b0.wav", rate: 48000, frames: 96000, channels: 2 }), slice = w.add("entry", "i", { in: long, list: "slices", set: { at: 0 } });
  const full = w.node(vox.track, "grains", { name: "Cloud", set: { sample: { id: sample }, remark: "Slow and wide" } }), empty = w.node(vox.track, "grains", { name: "Dust" }), cut = w.node(vox.track, "grains", { name: "Shards", set: { sample: { id: long } } });
  w.cable(full, vox.mute); w.cable(empty, vox.mute); w.cable(cut, vox.mute); w.cable(vox.track, "main", undefined, { tap: "after" });
  return { song: w.song, vox: vox.track, sample, slice, full, empty, cut };
}

/** A kit of three samples and a track that plays one, each with a clip in the grid and on the timeline: for what's shown of a
 *  sample that can't be heard. */
export function sampled() {
  const w = new Writing();
  w.track("Master", 0, "main");
  const row = w.add("row", "r", { name: "Verse", order: 0 });
  const sample = (name: string) => w.add("sample", "a", { name, file: `${name}.wav`, rate: 48000, frames: 48000, channels: 1 });
  const [kick, snare, hat, voice] = ["Kick.wav", "Snare.wav", "Hat.wav", "Voice.wav"].map(sample) as [Id, Id, Id, Id];
  const track = (name: string, order: number, samples: Id[]) => {
    const t = w.track(name, order), box = w.node(t.track, "sampler");
    w.cable(box, t.mute); w.cable(t.track, "main", undefined, { tap: "after" });
    samples.forEach((s, i) => w.add("entry", "i", { in: box, list: "samples", order: i, set: { sample: { id: s }, low: 36 + i, high: 36 + i } }));
    const notes: [number, number][] = Array.from({ length: 16 }, (_, i) => [i, 36 + (i % samples.length)]);
    w.clip(t.track, `${name} beat`, { row }, notes);
    w.clip(t.track, `${name} beat`, { at: 0, for: 32 }, notes);
    return { track: t.track, box };
  };
  const drums = track("Drums", 1, [kick, snare, hat]), vox = track("Vox", 2, [voice]);
  return { song: w.song, drums, vox, kick, snare, hat, voice };
}

/** Tracks with sends: Bass to Master and, before its level, to Room. Perc only by sends, to Room and Echo, with a macro on the
 *  first and a line on the second. Hats goes nowhere. */
export function sending() {
  const w = new Writing(), main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const bass = w.track("Bass", 1).track, perc = w.track("Perc", 2).track, hats = w.track("Hats", 3).track, room = w.track("Room", 4), echo = w.track("Echo", 5);
  const send = (from: Id, to: Id, level: number, tap = "after") => {
    const feed = w.node(from, "feed", { name: "Feed", set: { level } });
    return { feed, in: w.cable(from, feed, "sound", { tap }), out: w.cable(feed, to) };
  };
  main(bass); main(room.track); main(echo.track);
  const low = send(bass, room.track, -20, "before"), first = send(perc, room.track, -12), second = send(perc, echo.track, -6);
  const energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } }), curve = w.add("curve", "v", { node: second.feed, setting: "level" });
  w.cable(energy, first.feed, "level", { amount: 6 });
  for (const [at, value] of [[0, -6], [64, -18]] as const) w.add("point", "p", { in: curve, at, value, then: "line" });
  return { song: w.song, bass, perc, hats, room: room.track, echo: echo.track, low, first, second };
}

/** A mixer's worth, for the gallery: three drum tracks on a Drum bus, a Bass whose compressor follows the Kick, Keys, and four
 *  tracks that are sent to. Big hall is sent on to Dub echo, so Dub echo can't send back. */
export function mixing() {
  const w = new Writing(), rows = [1, 2, 3].map((order) => w.add("row", "r", { name: `Row ${order}`, order }));
  w.track("Master", 0, "main");
  const track = (name: string, order: number, to: Id | "main", clips: number) => {
    const t = w.track(name, order);
    w.cable(t.track, to, undefined, { tap: "after" });
    for (let i = 0; i < clips; i++) w.clip(t.track, `${name} ${i + 1}`, { row: rows[i] }, [[0, 36], [2, 36]]);
    return t;
  };
  const bus = track("Drum bus", 4, "main", 0).track, kick = track("Kick", 1, bus, 3).track, snare = track("Snare", 2, bus, 2).track, hats = track("Closed hats", 3, bus, 3).track;
  const bass = track("Bass", 5, "main", 2), keys = track("Keys", 6, "main", 1).track;
  const [hall, dub, room, crush] = ["Big hall", "Dub echo", "Small room", "Crushed"].map((name, i) => track(name, 7 + i, "main", 0).track) as [Id, Id, Id, Id];
  const duck = w.node(bass.track, "compressor", { name: "Compressor" });
  w.cable(duck, bass.mute); w.cable(kick, duck, "trigger", { tap: "raw" });
  for (const [from, to, level] of [[snare, hall, -12], [snare, room, -20], [hats, room, -16], [bass.track, dub, -18], [keys, hall, -9], [keys, dub, -24], [keys, crush, -30], [hall, dub, -18]] as const) {
    const feed = w.node(from, "feed", { name: "Feed", set: { level } });
    w.cable(from, feed, "sound", { tap: "after" }); w.cable(feed, to);
  }
  return { song: w.song, kick, snare, hats, bass: bass.track, keys, bus, hall, dub, room, crush };
}

/** A small song: drums, a bass with a macro and an LFO, and chords. For the gallery. */
export function small() {
  const w = new Writing(), eight = [0, 1, 2, 3, 4, 5, 6, 7], main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const rows = [1, 2, 3].map((order) => w.add("row", "r", { name: `Row ${order}`, order }));
  w.add("section", "s", { at: 0, name: "Intro" }); w.add("section", "s", { at: 32, name: "Drop" }); w.add("section", "s", { at: 96, name: "Break" });
  const drums = w.track("Drums", 1), box = w.node(drums.track, "notes", { name: "Kit" });
  for (const [i, [name, note]] of ([["Hat", 42], ["Snare", 38], ["Kick", 36]] as const).entries()) w.add("entry", "i", { in: box, list: "rows", order: i, set: { name, note } });
  w.cable(box, drums.mute); main(drums.track);
  const beat = [...eight.map((i): [number, number] => [i, 36]), ...eight.map((i): [number, number] => [i + 0.5, 42]), [1, 38], [3, 38], [5, 38], [7, 38]] as [number, number][];
  w.clip(drums.track, "Four floor", { row: rows[0], loop: 8 }, beat); w.clip(drums.track, "Four floor", { at: 0, for: 96, loop: 8 }, beat);
  const bass = w.track("Bass", 3), sampler = w.node(bass.track, "sampler", { name: "Saw" }), filter = w.node(bass.track, "filter", { name: "Filter", set: { cutoff: 420 } }), lfo = w.node(bass.track, "lfo", { name: "LFO", set: { depth: 40 } });
  w.cable(sampler, filter); w.cable(filter, bass.mute); w.cable(lfo, filter, "cutoff", { amount: 7 }); main(bass.track);
  const low = [0.5, 1.5, 2.75, 4.5, 5.5, 7.25, 8.5, 9.5, 10.75, 12.5, 13.5, 15.25].map((at, i): [number, number] => [at, 36 + [0, 0, 3, 0, 0, -2, 0, 0, 5, 3, 0, -2][i]!]);
  w.clip(bass.track, "Answer", { row: rows[0] }, low); w.clip(bass.track, "Reply", { row: rows[1], loop: 8 }, low.filter(([at]) => at < 8)); w.clip(bass.track, "Answer", { at: 32, for: 64 }, low);
  const chords = w.track("Chords", 5), pad = w.node(chords.track, "sampler", { name: "Pad" }), four = [0, 4, 8, 12].flatMap((at) => [48, 51, 55].map((p): [number, number] => [at, p + (at % 8 ? -2 : 0)]));
  w.cable(pad, chords.mute); main(chords.track);
  w.clip(chords.track, "Four chords", { row: rows[1] }, four); w.clip(chords.track, "Four chords", { at: 32, for: 96 }, four);
  const energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } });
  w.cable(energy, filter, "cutoff", { amount: 24 });
  return { song: w.song, bass: bass.track, filter };
}

/** For racks: Bass has Saw and Filter, then the rack "Growl" with an EQ and an Echo, then a Compressor. "Dirt" is one of the
 *  rack's knobs and moves the EQ, and "Space" moves nothing yet. Drums has the rack "Kit glue" round its box and compressor. */
export function racked() {
  const w = new Writing(), main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const drums = w.track("Drums", 1), bass = w.track("Bass", 3);
  const glue = w.add("rack", "k", { in: drums.track, name: "Kit glue" }), box = w.node(drums.track, "notes", { name: "Kit", rack: glue }), hit = w.node(box, "sampler", { name: "Kick" }), press = w.node(drums.track, "compressor", { name: "Press", rack: glue });
  w.cable(hit, box, "out"); w.cable(box, press); w.cable(press, drums.mute); main(drums.track);
  const saw = w.node(bass.track, "sampler", { name: "Saw" }), filter = w.node(bass.track, "filter", { name: "Filter", set: { cutoff: 420 } });
  const growl = w.add("rack", "k", { in: bass.track, name: "Growl" }), eq = w.node(bass.track, "eq", { name: "EQ", rack: growl }), echo = w.node(bass.track, "echo", { name: "Echo", rack: growl });
  const duck = w.node(bass.track, "compressor", { name: "Duck" });
  [saw, filter, eq, echo, duck, bass.mute].reduce((from, to) => (w.cable(from, to), to));
  main(bass.track);
  const dirt = w.node(bass.track, "macro", { name: "Dirt", rack: growl, x: 0, set: { value: 52 } }), space = w.node(bass.track, "macro", { name: "Space", rack: growl, x: 1, set: { value: 35 } });
  w.cable(dirt, eq, "bass", { amount: 6 });
  const energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } });
  w.cable(energy, filter, "cutoff", { amount: 24 });
  w.clip(bass.track, "Answer", { at: 0, for: 64, loop: 4 }, [[0.5, 33], [1.5, 33], [2.75, 36]]);
  return { song: w.song, bass: bass.track, drums: drums.track, saw, filter, eq, echo, duck, box, press, dirt, space, growl, glue };
}

/** A nearly empty song with one rack. */
export function oneRack() {
  const w = new Writing(), main = (track: Id) => w.cable(track, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  const kick = w.track("Kick", 1), saw = w.node(kick.track, "sampler", { name: "Saw" }), rack = w.add("rack", "k", { in: kick.track, name: "Rack" }), eq = w.node(kick.track, "eq", { name: "EQ", rack });
  w.cable(saw, eq); w.cable(eq, kick.mute); main(kick.track);
  return { song: w.song, kick: kick.track };
}

/** The small song, with an EQ on Master and the limiter a new song has after its level. */
export function mastered<S extends { song: Thing[] } = ReturnType<typeof small>>(s = small() as unknown as S) {
  const own = (is: string) => s.song.find((x) => x.kind === "node" && x.in === "main" && x.is === is)!.id as Id;
  const [inside, mute, level, out] = ["in", "mute", "level", "out"].map(own), eq: Id = "n900", limiter: Id = "n901";
  const song: Thing[] = [
    ...s.song.filter((x) => x.kind !== "cable" || !((x.from === inside && x.to === mute) || (x.from === level && x.to === out))),
    ...([[eq, "eq", "EQ"], [limiter, "limiter", "Limiter"]] as const).map(([id, is, name]): Thing => ({ id, kind: "node", in: "main", is, name, on: true, x: 0, y: 0 })),
    ...([[inside, eq], [eq, mute], [level, limiter], [limiter, out]] as const).map(([from, to], i): Thing => ({ id: `w${900 + i}`, kind: "cable", from: from!, to: to!, into: "sound" })),
  ];
  return { ...s, song, eq, limiter };
}
