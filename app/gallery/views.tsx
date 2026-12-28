// The three views with made-up songs, in every state: ?view=Clips&state=full&open=bass&tab=Sound&still
import { allBack, giveBack, offNames, turnedOff } from "./off.ts";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useFrame } from "../look/index.ts";
import { side } from "../link/shown.ts";
import { NOTE_TOOLS } from "../link/songs.ts";
import { TICKS_PER_QUARTER, TimeMap } from "../time/map.ts";
import { barAt, startOf, through } from "../views/bars.ts";
import { bandOf } from "../views/loop.ts";
import type { Person } from "../look/index.ts";
import type { MacroLink, Act, Ahead, Automates, Change, Clip, Event, Keep, Looping, Node, Now, Point, Said, Song, Track, View, Volume } from "../views/model.ts";
import { MACROS, placedAt, sounding } from "../views/model.ts";
import { CouldNotOpen, Opening } from "../views/opening.tsx";
import { Timeline } from "../views/timeline.ts";
import { Window } from "../views/window.tsx";
import { withExamples } from "./examples/index.ts";
import { big, long, mover } from "./big.ts";
import { bass, chords, drums, hats, kick, moss, pico, rowsOf, still, tune, you } from "./song.ts";

const TROUBLE = ["lost", "starting", "stopped"] as const;
const ask = new URLSearchParams(location.search), state = ask.get("state") ?? "usual";
const move = mover(ask.get("move"));
const clip = (name: string, beats: number, notes: Clip["notes"], more: Partial<Clip> = {}): Clip => ({ name, beats, notes, ...more });
const s = (name: string, value: number, text: string, live?: number) => ({ name, value, text, live });
const n = (name: string, ...settings: Node["settings"]): Node => ({ id: name.toLowerCase(), name, settings });

/** A box that listens to a track. `on`: whose it is, so that no two go by the same id. */
const listensTo = (track: string, on: string, node: Node): Node => ({ ...node, id: `${node.id} on ${on}`, hears: { from: [track], tap: "raw", sound: true } });

/** `song`: which clip plays when, as [clip, bar, bars]. */
function track(id: string, name: string, colour: number, clips: Clip[], song: [number, number, number][], nodes: Node[], more: Partial<Track> = {}): Track {
  if (!more.rows) clips = clips.map((c) => ({ ...c, notes: c.notes.map((k) => ({ ...k, pitch: k.pitch + 33 })) })); // the tunes count from the A below the bass stave
  return { id, name, colour, clips, placed: song.map(([c, bar, bars]) => ({ clip: clips[c]!, from: (bar - 1) * 4, beats: bars * 4 })), level: 0.7, levelText: "−4.8 dB", pan: 0.5, panText: "Centre", nodes, controls: [], fills: [], ...more };
}

// How a setting reads when something moves it.
const words: Record<string, (v: number) => string> = {
  Cutoff: (v) => { const f = 100 * 64 ** v; return f > 999 ? (f / 1000).toFixed(1) + " kHz" : Math.round(f) + " Hz"; },
  Amount: (v) => `+${Math.round(v * 13)} dB`,
};
const reads = (name: string, v: number) => (words[name] ?? ((x) => Math.round(x * 100) + " %"))(v);

/** A connection of a made-up macro, `percent` of the way up. */
const made = (id: string, says: string, percent: number, macro?: string): MacroLink => ({ id, says, ...(macro && { macro }), value: 0.5 + percent / 200, text: `up to +${percent} %`, scale: { unit: "percent", moves: "evenly", low: -100, high: 100 } });

/** Moves everything macros move, as the core will: macros first, then the boxes' first settings. */
function moved(song: Song): Song {
  const at = (m: Song["macros"][number]) => m.live ?? m.value;
  const macros = song.macros.map((m) => {
    const by = song.macros.find((o) => o.movesMacros.includes(m.id)), live = by && Math.min(1, m.value + by.value * 0.46);
    return { ...m, live, text: Math.round((live ?? m.value) * 100) + " %" };
  });
  const tracks = song.tracks.map((t) => ({ ...t, nodes: t.nodes.map((node, i) => {
    const by = macros.filter((m) => m.moves.some((v) => v.track === t.id && v.node === i)), first = node.settings[0];
    if (!by.length || !first) return node;
    const live = Math.min(1, first.value + by.reduce((sum, m) => sum + at(m) * 0.4, 0));
    return { ...node, settings: [{ ...first, live, text: reads(first.name, live) }, ...node.settings.slice(1)] };
  }) }));
  return { ...song, macros, tracks };
}

const percent = (v: number) => Math.round(v * 100) + " %";
const point = (at: number, value: number, then: "line" | "hold" = "line"): Point => ({ id: `p${at} ${value}`, at, value, then, text: percent(value) });
const wobble = (seed: number) => Array.from({ length: 17 }, (_, i) => point(i * 16, 0.5 + 0.38 * Math.sin(i * 0.9 + seed)));
const automates = (id: string, name: string, group: string, more: Partial<Automates> = {}): Automates => ({ id, name, group, ...more });
/** Every setting of a track that can be automated: its own, then its boxes'. */
const settingsOf = (t: Track): Automates[] => [
  ...["Level", "Pan", "Mute"].map((name) => automates(`${t.id} ${name}`, name, "Track", name === "Mute" ? { steps: true } : {})),
  ...t.nodes.flatMap((node) => node.settings.map((x) => automates(`${t.id} ${node.name} ${x.name}`, `${node.name}: ${x.name}`, node.name))),
];
const lines = (t: Track, by: Record<string, Partial<Automates>>): Track => ({ ...t, automation: settingsOf(t).map((a) => ({ ...a, ...by[a.name] })) });
const shared: Automates[] = [
  automates("energy value", "Energy", MACROS, { song: [point(0, 0.2, "hold"), point(64, 0.2), point(96, 0.85), point(128, 0.35)] }),
  automates("dirt value", "Dirt", MACROS),
];
const pad = tune("0,8,15.5 0,11,15.5 0,15,15.5 0,18,15.5");
const usual: Track[] = [
  track("kick", "Kick", 0, [clip("Four floor", 4, kick), clip("Broken", 4, drums("x.....x...x.....", "....o.......o...")), clip("Half time", 4, drums("x.......x.......", "........o......."))],
    [[0, 9, 24], [0, 41, 20], [2, 61, 4]], [n("Kick drum", s("Tune", 0.3, "58 Hz"), s("Punch", 0.6, "60 %")), n("Clipper", s("Drive", 0.3, "+3 dB"))], { rows: rowsOf("Kick", "Rim"), level: 0.82, levelText: "−0.5 dB" }),
  track("hats", "Hats", 1, [clip("Offbeat", 4, drums("o.o.o.o.o.o.o.o.", "..x...x...x...x.")), clip("Sixteens", 4, hats), clip("Sparse", 4, drums("....o.......o...", "..............x."))],
    [[2, 5, 12], [1, 17, 16], [1, 41, 16], [2, 57, 6]], [n("Metal noise", s("Tone", 0.75, "3.6 kHz")), n("Filter", s("Cutoff", 0.7, "2.6 kHz", 0.79))], { rows: rowsOf("Closed", "Open"), level: 0.55 }),
  track("perc", "Perc", 2, [clip("Backbeat", 4, drums("....x.......x...", "..........o..o..", "o.oo.ooo.oo.ooo.")), clip("Toms", 4, drums("....x.......x...", "..x..x....x..x.x", "................")), clip("Shaker only", 4, drums("................", "................", "oxooxoxooxooxoxo"))],
    [[0, 13, 20], [1, 37, 4], [0, 41, 18]], [n("Sampler", s("Pitch", 0.5, "0 st")), n("Room", s("Mix", 0.25, "25 %"))], { rows: rowsOf("Clap", "Tom", "Shaker"), level: 0.58, fills: [{ from: 79, beats: 1, rate: 3 }] }),
  track("bass", "Bass", 3, [clip("Answer", 16, bass), clip("Rolling", 16, tune(Array.from({ length: 24 }, (_, i) => `${(i + Math.floor(i / 3) + 1) / 2},${i % 6 === 5 ? 6 : 3},.4`).join(" "))), clip("Long notes", 16, tune("0,3,3.5 4,1,3.5 8,6,3.5 12,8,3.5"))],
    [[2, 9, 8], [0, 17, 16], [1, 41, 16]],
    [n("Saw", s("Shape", 0.6, "60 %"), s("Width", 0.35, "35 %")), n("Filter", s("Cutoff", 0.34, "420 Hz", 0.5), s("Reso", 0.45, "45 %")), n("Drive", s("Amount", 0.3, "+4 dB", 0.44)), n("Phaser", s("Centre", 0.5, "800 Hz"), s("Depth", 0.6, "60 %")), listensTo("kick", "bass", n("Compressor", s("Threshold", 0.4, "−16 dB"), s("Ratio", 0.5, "5.5:1")))],
    { controls: [{ ...n("Envelope", s("Attack", 0.05, "5 ms"), s("Decay", 0.4, "325 ms")), moves: { node: 1, setting: 0 } }, { ...n("LFO", s("Speed", 0.6, "1 bar"), s("Depth", 0.4, "40 %")), moves: { node: 3, setting: 0 } }], fills: [{ from: 78, beats: 2, rate: 1 }, { from: 88, beats: 1, rate: 2 }, { from: 95, beats: 1, rate: 3 }] }),
  track("chords", "Chords", 4, [clip("Four chords", 16, chords), clip("Stabs", 16, tune(".75,8,.3 .75,11,.3 .75,15,.3 3.5,8,.3 3.5,11,.3 4.75,6,.3 4.75,10,.3 4.75,13,.3 8.75,3,.3 8.75,8,.3 8.75,11,.3 11.5,8,.3 12.75,5,.3 12.75,8,.3 12.75,13,.3")), clip("One pad", 16, pad)],
    [[2, 1, 16], [1, 17, 16], [2, 33, 8], [0, 41, 16], [2, 57, 8]], [n("Two oscillators", s("Detune", 0.2, "8 cents")), n("Filter", s("Cutoff", 0.5, "800 Hz")), n("Chorus", s("Mix", 0.4, "40 %")), listensTo("kick", "chords", n("Compressor", s("Ratio", 0.5, "5.5:1")))], { level: 0.6 }),
  track("lead", "Lead", 5, [clip("Bell line", 16, tune("0,20,.5 1.5,18,.5 3,15,1 6,18,.5 7.5,20,1.5 10,23,.5 11.5,20,.5 13,18,2")), clip("Reply", 16, tune("2,15,.5 2.5,18,.5 3,20,.5 10,15,.5 10.5,18,.5 11,23,1.5")), clip("Held", 16, tune("0,20,7.5 8,18,7.5"))],
    [[0, 21, 12], [2, 33, 8], [1, 45, 12]], [n("FM pair", s("Bite", 0.35, "35 %")), n("Echo", s("Mix", 0.3, "30 %"))], { level: 0.5 }),
  track("dust", "Dust", 6, [clip("Rain on tin", 16, tune("0,10,7.8 8,12,7.8")), clip("Tape breath", 16, tune("0,5,3 6,7,3 12,5,3")), clip("Frozen", 16, tune("0,14,15.8"))],
    [[0, 1, 12], [2, 31, 12], [1, 55, 10]], [n("Grains", s("Position", 0.3, "30 %"), s("Size", 0.35, "250 ms")), n("Filter", s("Cutoff", 0.6, "1.5 kHz")), n("Room", s("Mix", 0.5, "50 %"))], { level: 0.45 }),
  track("voice", "Voice", 7, [clip("Chop", 16, tune("1,12,.5 1.75,12,.25 5,12,.5 5.5,14,.5 9,12,.5 9.75,12,.25 13,10,1.5")), clip("Whole phrase", 16, tune("0,12,6 8,12,6")), clip("Breath", 16, tune("3.5,12,.5 7.5,12,.5 11.5,12,.5 15.5,12,.5"))],
    [[2, 15, 2], [0, 25, 8], [2, 39, 2], [0, 49, 8]], [n("Sampler", s("Start", 0.12, "0.9 s")), n("Stutter", s("Slice", 0.3, "1/8")), n("Echo", s("Mix", 0.25, "25 %"))], { level: 0.6 }),
];

/** Where a made-up track goes: to Master, and by a send to each of these, at so much. */
const goesTo = (id: string, sends: Record<string, number> = {}, master = true) => [
  ...(master ? [{ id: `${id} main`, to: "main" }] : []),
  ...Object.entries(sends).map(([to, value]) => ({ id: `${id} ${to}`, to, send: { node: `${id} to ${to}`, level: { name: "Level", value, text: (value * 40 - 34).toFixed(1) + " dB" }, tap: "after" as const, cables: [`${id} into ${to}`] } })),
];
const SENDS: Record<string, Record<string, number>> = { perc: { dust: 0.55 }, chords: { dust: 0.35 }, lead: { dust: 0.6, voice: 0.3 } };
usual.forEach((t, i) => (usual[i] = { ...t, goes: goesTo(t.id, SENDS[t.id]) }));

// Bass has a line in the song and one in a clip, and the others have none.
usual.forEach((t, i) => (usual[i] = lines(t, t.id === "bass" ? {
  "Filter: Cutoff": { song: wobble(3), clips: new Map([["bass 0", [point(0, 0.2), point(4, 0.75), point(8, 0.3, "hold"), point(12, 0.8), point(20, 0.2)]]]) },
  "Filter: Reso": { song: [point(0, 0.3), point(64, 0.3, "hold"), point(68, 0.8, "hold"), point(72, 0.4), point(128, 0.6)] },
} : {})));

const tempos = [{ id: "b1", at: 0, bpm: 122, glides: false }], signatures = [{ id: "g1", at: 0, top: 4, bottom: 4 }];
/** Where the bars and seconds are, for these changes. */
const timed = (s: Pick<Song, "tempos" | "signatures">) => new TimeMap(s.signatures.map((x) => ({ ...x, at: x.at * TICKS_PER_QUARTER })), s.tempos.map((x) => ({ ...x, at: x.at * TICKS_PER_QUARTER })));
/** With "&moved", something moves every track's level, so each draws where it is on every frame. */
function heard(song: Song): Song {
  if (!ask.has("moved")) return song;
  const says = (at: number) => (at * 36 - 30).toFixed(1) + " dB";
  return { ...song, tracks: song.tracks.map((t, i) => ({ ...t, levelBy: "Energy", levelSays: says, levelAt: () => 0.5 + 0.3 * Math.sin(performance.now() / 300 + i) })) };
}

/** As a new song has it: a limiter after its level. */
const MASTER: NonNullable<Song["master"]> = { id: "main", name: "Master", level: 0.85, levelText: "0.0 dB", clips: [], placed: [], fills: [], controls: [], automation: [automates("main level", "Level", "Master"), automates("main pan", "Pan", "Master"), automates("main mute", "Mute", "Master", { steps: true }), automates("limiter push", "Limiter: Push", "Limiter")], late: 0, nodes: [{ ...n("Limiter", s("Push", 1 / 3, "0 dB"), s("Ceiling", 0.9, "−1 dB")), id: "master limiter", is: "limiter" }] };

const base: Song = {
  noteTools: NOTE_TOOLS, shared, master: MASTER, name: "Rain song", bars: 64, time: timed({ tempos, signatures }), tempos, signatures, key: "F minor", tracks: usual,
  sections: [["Intro", 0, 8], ["Build", 8, 8], ["Drop", 16, 16], ["Break", 32, 8], ["Drop 2", 40, 16], ["Outro", 56, 8]].map(([name, bar, bars], i) => ({ id: `s${i}`, name: name as string, at: (bar as number) * 4, bar: bar as number, bars: bars as number })),
  macros: [
    { id: "energy", name: "Energy", value: 0.35, text: "35 %", moves: [{ track: "hats", node: 1 }, { track: "chords", node: 1 }], movesMacros: ["dirt"], links: [made("l1", "Dirt", 12, "dirt"), made("l2", "Hats: Filter cutoff", 45)] },
    { id: "dirt", name: "Dirt", value: 0.2, live: 0.36, text: "36 %", movedBy: "Energy", moves: [{ track: "bass", node: 1 }, { track: "bass", node: 2 }], movesMacros: [], links: [made("l3", "Bass: Drive amount", 30)] },
    { id: "space", name: "Space", value: 0.3, text: "30 %", moves: [{ track: "perc", node: 1 }, { track: "lead", node: 1 }, { track: "dust", node: 2 }], movesMacros: [], links: [] },
  ],
  coming: [{ id: "c1", who: moss, text: "Bass: swap to “Rolling”", track: "bass", bar: 2 }, { id: "c2", who: pico, text: "Hats: open the filter a little", track: "hats", bar: 4 }, { id: "c3", who: moss, text: "Chords: thin out the low notes", track: "chords", bar: 7 }],
  players: [{ id: "p1", who: pico, text: "Hat variations on Hats", when: "every loop", running: true, onClip: true }, { id: "p2", who: moss, text: "Drifting grains on Dust", when: "every loop", running: true }],
  happened: [{ id: "e1", who: you, text: "launched row 1 at bar 18", when: "", edit: false }, { id: "e2", who: moss, text: "made the bass answer the kick", when: "bars 17–32", edit: true }, { id: "e3", who: pico, text: "wrote “Offbeat” for Hats", when: "Clips", edit: true }, { id: "e4", who: you, text: "turned the bass cutoff down", when: "bar 9", edit: true }, { id: "e5", who: moss, text: "built Dust from your rain recording", when: "bar 6", edit: true }],
  people: [{ ...you, is: "working" }, { ...moss, is: "working" }, { ...pico, is: "here" }],
};

const launched: Record<string, Partial<Track>> = {
  kick: { launched: 0 }, perc: { launched: 0 }, bass: { launched: 1, waiting: { slot: 0, who: you, text: "Next bar" } }, lead: { launched: 1, waiting: { slot: "stop", who: moss, text: "Stops next bar" } }, dust: { launched: 0 }, voice: { launched: "stopped" },
};
const change = (list: Track[], by: Record<string, Partial<Track>>) => list.map((t) => ({ ...t, ...by[t.id] }));

/** Ids for the clips, so they can be selected. The first time a clip of the grid is on the timeline it's the same one. */
const told = (song: Song): Song => ({ ...song, tracks: song.tracks.map((t) => {
  const seen = new Set<string>(), clips = t.clips.map((c, i) => c && { ...c, id: `${t.id} ${i}` });
  return { ...t, clips, placed: t.placed.map((p, i) => { const slot = t.clips.indexOf(p.clip), id = `${t.id} ${slot}`, again = slot < 0 || seen.has(id); seen.add(id); return { ...p, clip: again ? { ...p.clip, id: `${id} ${i}` } : clips[slot]! }; }) };
}) });

const later = (id: string, who: Change["who"], text: string, bar: number, more: Partial<Change> = {}): Change => ({ id, who, text, bar, ...more });
const agent = (who: Change["who"], words: string) => ({ who, text: words });
/** Twelve clips on Bass, with names that come again, and two clips on Lead with empty slots between them. */
const many = () => {
  const names = ["Answer", "Rolling", "Long notes", "Late night", "Answer", "Sparse", "Busy", "Late night", "Late night", "Walking", "Held", "Last one"];
  return change(usual, { bass: { clips: names.map((name) => ({ ...usual[3]!.clips[0]!, name })), launched: 8 }, lead: { clips: [usual[5]!.clips[0], undefined, undefined, undefined, usual[5]!.clips[1]] } });
};
/** Live playing: launching and what's waiting. */
const LIVE: Record<string, () => Partial<Song>> = {
  // A person's own, what some wait for, and clips that wait in the grid. Perc alone goes back to the song.
  waiting: () => ({
    tracks: change(usual, { perc: { launched: 1 }, bass: { waiting: { slot: 0, ...agent(moss, ask.has("paused") ? "On Play" : "In 2 bars") } }, hats: { waiting: { slot: 1, ...agent(pico, "When loaded") } }, chords: { waiting: { slot: 1, ...agent(you, ask.has("paused") ? "On Play" : "Next bar") } } }),
    coming: [
      later("r1", you, "Space to 90 %", 0, { long: 3 }),
      later("w1", you, "Launch “Stabs” on Chords", 1, { track: "chords" }),
      later("w2", you, "Launch scene 2", 1),
      later("w3", you, "Jump to Drop 2", 1),
      later("w4", you, "Stop Lead", 1, { track: "lead" }),
      later("w5", you, "Energy to 90 %, over 4 bars", 1, { long: 4 }),
      later("w6", you, "Back to Song", 1),
      later("w7", pico, "Start Hat variations on Hats", 4, { track: "hats" }),
      later("w8", moss, "Drive: listen to Echo", 2, { track: "bass", waits: "“Remove the echo”, by Pico" }),
      later("w9", pico, "Remove the echo", 2, { track: "bass" }),
      later("w10", pico, "Perc: add a rain loop", 3, { track: "perc", waits: "rain.wav to load", loading: true }),
    ],
  }),
  // A Cancel that's refused: one change needs the first, and seven need the second.
  refused: () => ({ coming: [
    later("one", moss, "Drive: add an echo", 2, { track: "bass", refused: "Not cancelled. “Echo on Drive”, by Pico, needs it.", needs: ["n0"] }),
    later("n0", pico, "Echo on Drive", 2, { track: "bass" }),
    later("seven", you, "Perc: a new sampler", 3, { track: "perc", refused: "Not cancelled. 7 later changes need it.", needs: ["n1", "n2", "n3", "n4", "n5", "n6", "n7"] }),
    ...["Tune it down", "Shorter hits", "More room", "A second take", "Quieter claps", "Toms to the left", "Shaker off"].map((what, i) => later(`n${i + 1}`, i % 2 ? moss : pico, what, 4 + i, { track: "perc" })),
  ] }),
  clips12: () => ({ tracks: many() }),
  // Seven tracks to take back.
  away: () => ({ tracks: change(usual, { kick: { launched: 0 }, hats: { launched: 1 }, perc: { launched: "stopped" }, bass: { launched: 1 }, chords: { launched: 0 }, lead: { launched: 1 }, dust: { launched: 0 } }) }),
  // Knobs held and ramping, and every track on the song.
  knobs: () => ({ macros: base.macros.map((m) => (m.id === "energy" ? { ...m, value: 0.7, back: { id: "energy", held: "35 %" } } : m.id === "space" ? { ...m, ramp: { to: 0.9, text: "to 90 %, 6 bars left" } } : m)) }),
  // Twenty on one bar, two of them yours.
  twenty: () => ({ coming: Array.from({ length: 20 }, (_, i) => later(`t${i}`, i === 7 || i === 15 ? you : i % 2 ? pico : moss, i === 7 ? "Stop Lead" : i === 15 ? "Launch scene 2" : `Change number ${i + 1}`, 3)) }),
  // Two long labels of agents' fill both lines of the bar before yours.
  crowd: () => ({ coming: [
    later("a", moss, "Chords: thin out the low notes and hold the top one", 1, { track: "chords" }),
    later("b", pico, "Hats: open the filter a little more every other bar", 1, { track: "hats" }),
    later("mine", you, "Launch “Rolling” on Bass", 2, { track: "bass" }),
  ] }),
};

/** Keep and "Fade to…". What's pressed and typed to get there, as a person would: ["Capture"] presses it, ["To", "140"] types. */
const DOES: Record<string, ([press: string] | [field: string, words: string])[]> = {
  "keep-box": [["Change: "]],
  "keep-elsewhere": [["Change: "], ["From a bar"], ["How many", "16"], ["From bar", "33"]],
  "keep-five": [["Change: "]],
  "keep-jumped": [["Capture"]],
  "keep-whole": [["Change: "], ["How many", "2.5"], ["Capture"]],
  "keep-remembered": [["Change: "], ["How many", "400"], ["Capture"]],
  "keep-moss": [["Change: "], ["Capture"]],
  "keep-moss-elsewhere": [["Change: "], ["Capture"], ["From a bar"]],
  "keep-gone": [["Change: "], ["Capture"]],
  "keep-all": [["Change: "]],
  "keep-newer": [["Change: "]],
  "keep-newest": [["Change: "], ["Use the newest 8 bars"]],
  "keep-newest-after": [["Change: "]],
  "ramp-range": [["To", "140"], ["Start on next bar"]],
  "ramp-there": [["Start on next bar"]],
  "ramp-held": [["Start on next bar"]],
  "ramp-over": [["Over", "2.5"], ["Start on next bar"]],
};
async function does(steps: (typeof DOES)[string]) {
  if (state.startsWith("ramp")) await fades();
  for (const [what, words] of steps) {
    await new Promise((done) => setTimeout(done, 30));
    const within = document.querySelector(".keep-box") ?? document.querySelector(".fade") ?? document.body;
    if (words === undefined) {
      const named = (b: Element) => { const name = b.getAttribute("aria-label") ?? b.textContent!; return what.endsWith(" ") ? name.startsWith(what) : name === what; };
      ([...within.querySelectorAll<HTMLElement>("button")].find(named) ?? [...document.querySelectorAll<HTMLElement>("button")].find(named))!.click();
    } else {
      const field = document.getElementById([...within.querySelectorAll("label")].find((l) => l.textContent === what)!.htmlFor) as HTMLInputElement;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, words); // so React hears it
      field.dispatchEvent(new window.Event("input", { bubbles: true }));
    }
  }
}

/** "Fade to…" in Energy's menu, once its knob is there. */
async function fades() {
  const soon = () => new Promise((done) => setTimeout(done, 30));
  let knob: Element | null = null;
  while (!(knob = document.querySelector('.pinned [role=slider][aria-label="Energy"]'))) await soon();
  const r = knob.getBoundingClientRect();
  knob.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.x + 8, clientY: r.y + 8 }));
  await soon();
  [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find((item) => item.textContent!.startsWith("Fade to…"))!.click();
  while (!document.querySelector(".fade")) await soon();
}

/** Its line in What's happened, which has Change. */
const keptLine = (bars: number, newest = state === "keep-newest-after"): Event => ({ id: "k1", who: you, text: `kept the last ${bars} bars as bars ${23 - bars}–22`, when: "", edit: true, keep: bars, ...(newest && { newest }) });

function make(): Song {
  const song = stated();
  return state.startsWith("keep") || ask.get("said")?.startsWith("kept") ? { ...song, happened: [keptLine(8), ...song.happened] } : song;
}

function stated(): Song {
  // Automation off in every kind of place. With `off-held`, somebody has hold of one of them.
  if (state.startsWith("off")) return turnedOff(base);
  if (state === "empty") return { ...base, name: "New song", tracks: [], sections: [], coming: [], players: [], happened: [], people: [{ ...you, is: "working" }], macros: base.macros.map((m) => ({ ...m, moves: [], links: [], live: undefined, movedBy: undefined })) };
  // Two agents have just changed something, on a playing track, one at rest and one with a long name.
  if (state === "changed") {
    const by = (who: typeof moss, what: string) => ({ changed: { by: who, what: `${who.name}: ${what}, bar 21` } });
    return { ...base, tracks: change(usual, { hats: by(pico, "added 4 notes to Hats"), bass: by(moss, "made the filter darker"), chords: by(moss, "changed Chords Cutoff from 400 Hz to 900 Hz"), lead: { name: "Rain on the kitchen window", ...by(moss, "added Rain") } }) };
  }
  // What rows say of their tracks, and what some of them show when opened: a name with no room for it, several tracks, Master, one
  // that's gone, and one whose clip is on the timeline.
  if (state === "log") {
    const tracks = change(usual, { lead: { name: "Rain on the kitchen window" } }).map((t) => (t.id === "bass" ? { ...t, placed: t.placed.map((p, i) => (i ? p : { ...p, clip: { ...p.clip, id: "answer" } })) } : t));
    const colour = (id: string) => tracks.find((t) => t.id === id)!.colour, of = (id: string) => ({ name: tracks.find((t) => t.id === id)!.name, colour: colour(id) });
    const line = (id: string, who: Person, text: string, more: Partial<Event>): Event => ({ id, who, text, when: "bar 9", edit: true, ...more });
    return { ...base, tracks, coming: [{ id: "c1", who: moss, text: "swap to “Rolling”", on: of("lead"), track: "lead", bar: 2 }], happened: [
      line("e1", moss, "made the bass answer the kick", { on: of("bass"), lines: ["Bass/Answer: 4 notes → 16"], show: { track: "bass", clip: "answer" } }),
      line("e2", pico, "added Rain from your recording", { on: of("lead"), undone: "you", lines: ["added the track Rain on the kitchen window"], show: { track: "lead" } }),
      line("e3", moss, "made the drums quieter", { on: { name: "3 tracks", all: "Kick, Hats, Perc" }, lines: ["Kick level: 0 dB → −3 dB", "Hats level: 0 dB → −3 dB", "Perc level: 0 dB → −3 dB"] }),
      line("e4", you, "turned Master down", { on: { name: "Master" } }),
      line("e5", pico, "removed Vinyl", { on: { name: "Vinyl" }, lines: ["removed the track Vinyl"] }),
    ] };
  }
  if (state === "clips") return { ...base, tracks: change(usual, launched) };
  // Soloed by an agent, by two, and one with a long name, with a launch so there’s "Back to the song" too.
  if (state.startsWith("solo-")) {
    const by: Record<string, typeof moss> = state === "solo-two" ? { kick: pico, bass: moss } : { bass: moss };
    return { ...base, tracks: change(usual, { chords: { launched: 0 } }).map((t) => ({ ...t, ...(by[t.id] ? { soloed: true, soloedBy: by[t.id], ...(state === "solo-long" && { name: "Bass, the second take with the long tail" }) } : { hushed: true }) })) };
  }
  if (state === "trouble") {
    const tracks = change(usual, {
      kick: { soloed: true, launched: 0 }, hats: { muted: true, launched: 1 }, chords: { hushed: true, launched: 0 }, lead: { hushed: true }, bass: { hushed: true },
      perc: { hushed: true, nodes: [{ id: "sampler", name: "Sampler", settings: [], state: "Sample missing" }, usual[2]!.nodes[1]!], lack: { says: "Sample missing", why: "“Snare” is missing", wrong: true, all: true }, clips: [clip("Backbeat", 4, []), ...usual[2]!.clips.slice(1)] },
      dust: { hushed: true, nodes: [{ id: "grains", name: "Grains", settings: [], progress: 0.4 }, ...usual[6]!.nodes.slice(1)], lack: { says: "Loading", why: "“Rain on tin” is loading", all: true }, clips: [clip("Rain on tin", 16, []), ...usual[6]!.clips.slice(1)] },
      voice: { hushed: true, nodes: [usual[7]!.nodes[0]!, { id: "stutter", name: "Stutter", settings: [], state: "Failed, switched off" }, { ...usual[7]!.nodes[2]!, state: "Off", off: true }] },
    });
    // The timeline has the same clips as the grid, so what's missing there is missing here.
    return { ...base, master: { ...base.master!, clipped: true }, tracks: tracks.map((t) => ({ ...t, placed: t.placed.map((p) => ({ ...p, clip: t.clips.find((c) => c?.name === p.clip.name)! })) })) };
  }
  if (state === "live") return { ...base, master: { ...base.master!, levelBy: "Energy" }, tracks: change(usual, { ...launched, chords: { placed: [...usual[4]!.placed.slice(0, 4), { clip: usual[4]!.clips[1]!, from: 224, beats: 32, waiting: true }] } }).map((t) => ({ ...t, ...({ hats: { levelBy: "automation" }, perc: { levelBy: "3 things", pan: 0.3, panText: side(0.3) }, bass: { levelBy: "Energy", panBy: "Space" } } as Record<string, object>)[t.id] })), // hands and ramps on the macros
    macros: base.macros.map((m) => ({ ...m, ...({ energy: { value: 0.7, back: { id: "energy", held: "35 %" } }, dirt: { back: { id: "dirt" } }, space: { ramp: { to: 0.9, text: "to 90 %, 6 bars left" } } } as Record<string, object>)[m.id] })),
    coming: [{ id: "r1", who: you, text: "Space to 90 %", bar: 0, long: 6 }, { id: "c1", who: moss, text: "Bass: swap to “Rolling”", track: "bass", bar: 2 }, { id: "c2", who: pico, text: "Bass: open the filter", track: "bass", bar: 2 }, { id: "r2", who: moss, text: "Hats: Cutoff to 6 kHz", track: "hats", bar: 6, long: 8 }] };
  if (state === "sevens") {
    // Bars 9 to 16 are in 7/8, and from 17 the tempo glides up for four bars. Everything keeps its bars, and the clips in 7/8
    // lose the end of each loop. Voice comes in partway into its loop.
    const changes = { signatures: [...signatures, { id: "g2", at: 32, top: 7, bottom: 8 }, { id: "g3", at: 60, top: 4, bottom: 4 }], tempos: [...tempos, { id: "b2", at: 60, bpm: 122, glides: true }, { id: "b3", at: 76, bpm: 140, glides: false }] };
    const sevens = { ...base, ...changes, time: timed(changes) };
    const short = (c: Clip): Clip => ({ ...c, beats: (c.beats * 7) / 8, notes: c.notes.filter((k) => k.at < (c.beats * 7) / 8), bar: { length: 3.5, beat: 0.5 } });
    return { ...sevens, tracks: usual.map((t) => ({ ...t, placed: t.placed.flatMap((p) => {
      const first = p.from / 4 + 1, end = first + p.beats / 4, cuts = [first, 9, 17, end].filter((b, i, all) => b >= first && b <= end && all.indexOf(b) === i);
      return cuts.slice(1).map((to, i) => { const from = startOf(sevens, cuts[i]!); return { clip: cuts[i]! >= 9 && cuts[i]! < 17 ? short(p.clip) : p.clip, from, beats: startOf(sevens, to) - from, into: t.id === "voice" && cuts[i]! > 16 ? 5 : 0 }; });
    }) })) };
  }
  if (state === "full") {
    const names = ["Kick", "Kick top", "Hats", "Hats, the second take", "Clap", "Toms", "Shaker", "Sub", "Bass", "Bass answer", "Chords", "Stabs", "Pad", "Lead", "Lead octave", "Bells", "Arp", "Dust", "Rain", "Vinyl", "Voice", "Voice chop", "Choir", "Breath", "Riser", "Impact", "Drone", "Guitar", "Piano", "Strings"];
    const tracks = names.map((name, i): Track => { const t = usual[i % 8]!; return { ...t, id: "t" + i, name, colour: i, goes: goesTo("t" + i, i === 2 || i === 9 ? { t17: 0.5, t20: 0.4 } : {}, i !== 4), nodes: i === 8 || i === 10 ? [...t.nodes, listensTo("t0", "full", n("Compressor", s("Ratio", 0.5, "5.5:1")))] : t.nodes.map((x) => (x.hears ? { ...x, hears: { ...x.hears, from: ["t0"] } } : x)), ...(i === 29 && { level: 0.5, levelText: "−12.0 dB", levelBy: "automation" }), launched: i === 5 ? 1 : undefined, clips: [...t.clips, ...t.clips, i % 3 ? undefined : t.clips[0], undefined] }; });
    return { ...base, tracks, macros: base.macros.map((m, i) => ({ ...m, moves: [{ track: "t" + (i * 2 + 2), node: 1 }, { track: "t" + (i + 9), node: 1 }] })),
      coming: Array.from({ length: 9 }, (_, i) => ({ id: "c" + i, who: i % 2 ? pico : moss, text: `${names[i * 3]}: a change with quite a long description`, track: "t" + i * 3, bar: 1 + Math.floor(i / 2) })),
      happened: Array.from({ length: 40 }, (_, i) => ({ id: "e" + i, who: [you, moss, pico][i % 3]!, text: `changed ${names[i % 30]}, and moved its second half later`, when: `bar ${60 - i}`, edit: i % 5 !== 0 })),
      people: [...base.people, ...["Fern", "Otter", "Juniper"].map((name, i) => ({ name, shape: i + 3, is: "here" as const }))] };
  }
  if (state === "lanes") {
    // Very full for a lane: a track with 40 boxes, one with a long name, and a line that hasn't landed.
    const long = "Filter with the long name someone gave it: Cutoff";
    const many = Array.from({ length: 40 }, (_, i) => n(`Box ${i + 1}`, s("Amount", 0.5, "50 %")));
    return { ...base, tracks: change(usual, { bass: lines({ ...usual[3]!, nodes: many }, { "Box 1: Amount": { song: wobble(1) }, "Level": { song: [point(0, 0.5), { ...point(80, 0.9), waiting: true }] } }), kick: {} })
      .map((t) => (t.id === "bass" ? { ...t, automation: [...t.automation!, automates("long", long, "Long", { song: wobble(2) })] } : t)) };
  }
  if (state === "notes") {
    // What the note editor can meet: a note past its loop's end and one before it, many rows with long names, hits on no row, and nothing at all.
    const names = ["Crash", "Ride", "Open hat", "Closed hat", "Clap", "Snare, brushed", "Rim", "Low tom", "Kick"], loop = clip("Two bars", 8, tune("0,35,1.5 2,38,1 3.5,42,.5 5,30,1 7,35,4"));
    const kit = clip("Whole kit", 4, drums("x...............", "..o...o...o...o.", "......x.......x.", "x.x.x.x.x.x.x.x.", "....x.......x...", "....x.......x..x", "..o.......o.....", ".............o..", "x...x...x...x..."));
    const empty = clip("Empty", 16, []), more = { ...kit, name: "More" };
    return { ...base, coming: [], tracks: [
      { ...usual[3]!, clips: [loop], placed: [{ clip: loop, from: 66, beats: 26, into: 3 }], fills: [] },
      { ...usual[0]!, rows: rowsOf(...names), clips: [kit], placed: [{ clip: kit, from: 64, beats: 32 }] },
      { ...usual[2]!, clips: [clip("Strays", 4, [...usual[2]!.clips[0]!.notes, { at: 1, long: 0.25, pitch: 7, loud: 1 }, { at: 2.5, long: 0.25, pitch: 40, loud: 0.6 }])], placed: [] },
      { ...usual[4]!, clips: [empty], placed: [{ clip: empty, from: 112, beats: 16 }] },
      { ...usual[5]!, clips: [], placed: [] },
      { ...usual[7]!, noNotes: true },
      { ...usual[1]!, rows: rowsOf(...names, "High tom", "Percussion", "Hand clap, big room"), clips: [kit], placed: [{ clip: kit, from: 64, beats: 8 }, { clip: more, from: 104, beats: 32 }] },
    ] };
  }
  if (state === "rows") { // more boxes than fit beside a level: eight on a muted track, and ones that hide a failed box, a missing recording and both
    const more = (t: Track, names: string[], states: Record<string, string> = {}) => [...t.nodes, ...names.map((name) => ({ ...n(name, s("Amount", 0.5, "50 %")), ...(states[name] && { state: states[name] }) }))];
    const [hats, perc, chords, lead] = [usual[1]!, usual[2]!, usual[4]!, usual[5]!];
    return { ...base, tracks: change(usual, {
      hats: { nodes: more(hats, ["Saturator", "Chorus", "Auto filter", "Stereo width", "Compressor", "Limiter"]), muted: true },
      perc: { nodes: more(perc, ["Compressor", "Delay", "Bit crusher", "Reverb wash", "Limiter", "Tape"], { Tape: "Sample missing" }) },
      chords: { nodes: [chords.nodes[0]!, ...more({ ...chords, nodes: [] }, ["Ensemble", "Tape wobble", "Ring mod", "Stereo width"], { "Ring mod": "Failed, switched off", "Stereo width": "Sample missing" }), ...chords.nodes.slice(1)] },
      lead: { nodes: more(lead, ["Chorus", "Phaser", "Delay", "Reverb wash", "Limiter", "Stutter", "Tremolo"], { Stutter: "Failed, switched off" }) },
    }), macros: base.macros.map((m) => (m.id === "space" ? { ...m, moves: [...m.moves, { track: "perc", node: 7 }] } : m)) };
  }
  // Bass goes back: &state=back once, back-two twice into the Delay, back-off with the Delay switched off.
  if (state.startsWith("back")) {
    const bass = usual[3]!, delay = { ...n("Delay", s("Time", 0.4, "1/8"), s("Feedback", 0.4, "40 %")), ...(state === "back-off" && { state: "Off", off: true }) };
    const nodes = [bass.nodes[0]!, delay, bass.nodes[1]!, bass.nodes[2]!];
    const from = (i: number, id: string) => ({ id, from: nodes[i]!.id, to: delay.id, delays: [delay.id] });
    return { ...base, tracks: change(usual, { bass: { nodes, controls: [], goesBack: [from(2, "back1"), ...(state === "back-two" ? [from(3, "back2")] : [])] } }), macros: base.macros.map((m) => ({ ...m, moves: m.moves.filter((v) => v.track !== "bass") })) };
  }
  if (state === "boxes") { // three Notes boxes on one track. Something failed in one, and something is off in another
    const box = (name: string): Node => ({ ...n(name), holds: true, ...(name !== "Clap" && { apart: true }) }), inside = (name: string, x: Node, state?: string): Node => ({ ...x, id: `${name}-${x.id}`, inside: name.toLowerCase(), ...(state && { state, off: state === "Off" }) }), sampler = n("Sampler", s("Pitch", 0.5, "0 st")), filter = n("Filter", s("Cutoff", 0.7, "2.6 kHz"));
    return { ...base, tracks: change(usual, { perc: { nodes: [box("Clap"), inside("Clap", sampler, "Sample missing"), inside("Clap", filter), box("Tom"), inside("Tom", sampler), inside("Tom", filter, "Off"), box("Shaker"), inside("Shaker", sampler), usual[2]!.nodes[1]!], controls: [{ ...n("Envelope", s("Decay", 0.4, "325 ms")), moves: { node: 2, setting: 0 } }] } }),
      macros: base.macros.map((m) => (m.id === "space" ? { ...m, moves: [{ track: "perc", node: 4 }, { track: "perc", node: 5 }, { track: "perc", node: 8 }] } : m)) };
  }
  if (state === "ramp-there") return { ...base, macros: base.macros.map((m) => (m.id === "energy" ? { ...m, value: 0.9, text: "90 %" } : m)) };
  if (Object.hasOwn(LIVE, state)) return { ...base, ...LIVE[state]!() };
  if (state === "big") return { ...base, ...big() };
  if (state === "long") return { ...base, tracks: long(), macros: [], coming: [] };
  return base;
}

/** What moves a box by its place in the row still finds it when boxes come and go. */
function changeBox(song: Song, id: string, box: string, does: Parameters<Act["box"]>[2]): Song {
  const at = song.tracks.find((t) => t.id === id)!.nodes.findIndex((x) => x.id === box), gone = does === "remove", by = gone ? -1 : does === "duplicate" ? 1 : 0;
  const still = <T extends { node: number }>(m: T) => ({ ...m, node: m.node > at ? m.node + by : m.node }), here = (m: { node: number }) => !(gone && m.node === at);
  const nodes = (list: Node[]) => list.flatMap((x, i) => (i !== at ? [x] : gone ? [] : does === "duplicate" ? [x, { ...x, id: `${x.id} ${list.length}` }] : does === "switch" ? [{ ...x, state: x.off ? undefined : "Off", off: !x.off }] : does === "restart" ? [{ ...x, state: undefined, off: false }] : [x]));
  return { ...song, macros: song.macros.map((m) => ({ ...m, moves: m.moves.filter((v) => v.track !== id || here(v)).map((v) => (v.track === id ? still(v) : v)) })),
    tracks: song.tracks.map((t) => (t.id !== id ? t : { ...t, nodes: nodes(t.nodes), controls: t.controls.filter((c) => !c.moves || here(c.moves)).map((c) => (c.moves ? { ...c, moves: still(c.moves) } : c)) })) };
}

/** &state=tempo-you, tempo-agent, tempo-macro, tempo-ramp or tempo-changes: the tempo is moved away from the song's own.
 *  With &soloed=bass, a track is soloed too. */
const MOVED: Record<string, Song["tempoMoved"]> = {
  "tempo-you": { who: you }, "tempo-agent": { who: moss }, "tempo-macro": { macro: "Energy" }, "tempo-ramp": { who: moss, ramp: { to: 96, over: () => false } }, "tempo-changes": { who: moss },
};
function tempoMoved(song: Song): Song {
  // `&launched`: a clip goes on instead of Song, so there's "Back to Song" too.
  const by = ask.get("soloed"), soloed = by ? song.tracks.map((t) => (t.id === by ? { ...t, soloed: true, soloedBy: moss } : { ...t, hushed: true })) : song.tracks;
  const tracks = ask.has("launched") ? soloed.map((t, i) => (i ? t : { ...t, launched: 0 })) : soloed;
  if (!MOVED[state]) return { ...song, tracks };
  const tempos = state === "tempo-changes" ? [...song.tempos, { id: "b2", at: 128, bpm: 140, glides: false }] : song.tempos;
  return { ...song, tracks, tempos, time: timed({ tempos, signatures: song.signatures }), tempoMoved: MOVED[state] };
}

/** &loop=on, off, one (a single bar), waiting (while bars 17 to 20 go round) or far (in the empty bars). An agent set the last two. */
function looping(song: Song): Song {
  const which = ask.get("loop"), band = (a: number, b: number) => bandOf(song, a, b), four = band(17, 20);
  const loop = ({ on: { now: { ...four, on: true } }, off: { now: { ...four, on: false } }, one: { now: { ...band(18, 18), on: true } },
    waiting: { now: { ...four, on: true }, waiting: { ...band(33, 40), id: "l1", by: moss } }, far: { now: { ...band(75, 78), on: false, by: moss } } } as Record<string, Looping>)[which ?? ""];
  return { ...song, loop, ...(which === "waiting" && { coming: [{ id: "l1", who: moss, text: "loop bars 33–40", bar: 3 }, { id: "l2", who: pico, text: "Lead: another tune", track: "lead", bar: 0, when: "bar 57, not while looping" }] }) };
}
/** As dawai would tell them: round and round, or from bar 20 to the loop that waits. */
function roundAhead(song: Song, beat: number): ReturnType<NonNullable<Now["ahead"]>> {
  const { now, waiting } = song.loop!, [first, last] = [barAt(song, now!.from), barAt(song, now!.to) - 1], bars: Ahead[] = [];
  let bar = barAt(song, beat), [a, z] = [first, last];
  for (let i = 0; i < 8; i++) {
    const goes = bar === z, waits = goes && !!waiting;
    if (waits) [a, z] = [barAt(song, waiting.from), barAt(song, waiting.to) - 1];
    bar = goes ? a : bar + 1;
    bars.push({ bar, ...(goes && { goes }), ...(waits && { waits }) });
  }
  return { into: through(song, beat), bars };
}

const UNDO = { name: "Undo", onPress() {} };
const kept = (bars: number, more = ""): Said => ({ id: "kept", kept: "k1", text: `Captured the last ${bars} bars as bars ${23 - bars}–22.${more}`, actions: [UNDO] });
const PLAYER = "Restless on Bass", SETTINGS = "3 settings stay where they are, with their new automation off: Bass: Cutoff, Energy and Hats: Level.";
const SAID: Record<string, Said | Said[]> = {
  kept: kept(8),
  "kept-replaced": kept(8, " They replaced 3 clips. You’re still hearing Clips."),
  "kept-all": kept(8, ` They replaced 3 clips. ${PLAYER} was taken out, and its notes stay. ${SETTINGS} You’re still hearing Clips.`),
  "kept-five": { id: "kept", kept: "k1", text: "Captured the 5 bars played so far, as bars 1–5.", actions: [UNDO] },
  "keep-nothing": { id: "kept", text: "Nothing to keep yet. Play at least one full bar." },
  "keep-written": { id: "kept", text: "That was the song as written, so there’s nothing new to keep." },
  late: { id: "late", stays: true, text: "Too late to cancel “Swap to Rolling”. It landed at bar 23.", actions: [UNDO] },
  failed: { id: "failed", stays: true, text: "“Rain song” couldn’t be exported. The disk is full." },
  // Several at once: two that may fold, one about something that failed, and the newest.
  several: [
    { id: "ringing", stays: true, folds: true, text: "Chords is still ringing.", actions: [{ name: "Silence it", onPress: () => {} }] },
    { id: "stopped", stays: true, folds: true, text: "Moss stopped the music. If an agent starts it again, you’ll hear it.", actions: [{ name: "Stay quiet", onPress: () => {} }] },
    { id: "failed", stays: true, text: "“Rain song” couldn’t be exported. The disk is full." },
    { id: "added sound", text: "Vox now plays Chant.", actions: [UNDO] },
  ],
};

/** What the song would answer about a Keep. */
const whole = (n: number) => Number.isInteger(n) && n >= 1;
function wouldKeep({ bars, from, newest }: Keep) {
  const jumped = state === "keep-jumped" && bars > 4;
  if (!whole(bars) || bars > 305 || (from !== undefined && !whole(from))) return {};
  if (state === "keep-five" && bars > 5 && from === undefined) return { says: "Bars 1–5. Only 5 bars were played." };
  const at = from ?? Math.max(1, 23 - bars), there = at >= 33 ? "No clips are replaced." : "Replaces 3 clips on Bass, Hats and Perc.";
  const more = state === "keep-all" ? ` ${PLAYER} is taken out, and its notes stay. ${SETTINGS}` : state.startsWith("keep-moss") && from !== undefined ? " Bars 15–22 stay as Moss left them." : "";
  if (state.startsWith("keep-new")) {
    // A long clip name, cut as the window cuts it.
    const clip = state === "keep-newest" ? "“Reply to the reply that came back from…”" : "“Reply”";
    // The song jumped inside the newest bars, so they have no place of their own, also once a bar is given.
    if (newest && state === "keep-newer-jumps") return { says: from === undefined ? "" : `Bars ${from}–${from + bars - 1}. ${there}`, jumped: true };
    const its = { starts: `where ${clip} does`, middle: `${clip} starts in the middle of its loop.` };
    // Opened on the newest, it also says what they're called.
    if (newest) return { says: `Bars ${at}–${at + bars - 1}. ${its.middle} ${there}`, jumped, ...(newest === true && { newest: its }) };
    return { says: `Bars ${at - 3}–${at + bars - 4}. ${there} Starts where ${clip} does, so the newest 3 bars are left out.`, jumped, newest: its };
  }
  return { says: `Bars ${at}–${at + bars - 1}. ${there}${more}`, jumped };
}
/** Why it wouldn't keep, if it wouldn't. */
function notKept({ bars, from }: Keep) {
  if (!whole(bars)) return { refused: "Use whole bars, 1 or more.", field: "bars" as const };
  if (bars > 305) return { refused: "Only 305 of those bars are still remembered.", field: "bars" as const };
  if (from !== undefined && !whole(from)) return { refused: "Use whole bars, 1 or more.", field: "from" as const };
  if (state === "keep-gone") return { refused: "None of those bars are remembered any more, so they can’t be kept again." };
  if (state.startsWith("keep-moss") && from === undefined) return { refused: "Not changed. Moss has edited those bars since. You can keep them somewhere else." };
}

/** Volume, with `&volume=`. */
const VOLUMES: Record<string, Volume> = { moved: { db: -10, moved: true }, full: { db: 0, moved: true }, off: { db: "off", moved: true }, muted: { db: -24, muted: true }, none: { db: -24, noSound: true } };

export function Views() {
  const [song, set] = useState(() => heard(tempoMoved(looping(moved(told(make())))))), [playing, play] = useState(!ask.has("paused")), [said, setSaid] = useState<Said[]>(() => [SAID[ask.get("said") ?? ""] ?? []].flat());
  const unsay = useCallback((id: string) => setSaid((all) => all.filter((m) => m.id !== id)), []), say = useCallback((m: Said) => setSaid((all) => [...all.filter((o) => o.id !== m.id), m]), []);
  // With &move, Song is zoomed and scrolled from here.
  const [line] = useState(() => {
    if (!move) return undefined;
    const made = new Timeline(song);
    made.following = false;
    move(made);
    return made;
  });
  useFrame(() => line && move?.(line));
  // Where it was when it last started, stopped or was sent somewhere.
  const place = useRef({ beat: state === "sevens" ? 43.2 : ask.has("loop") ? (still ? 70.3 : 69) : still ? 81.3 : 80, since: performance.now(), moving: !still });
  // It goes by the song's own tempo, and on past its end.
  const time = useRef(song.time);
  time.current = song.time;
  const loop = useRef(song.loop);
  loop.current = song.loop;
  const beat = useCallback(() => {
    const p = place.current;
    const at = p.moving ? time.current.ticksAtSeconds(time.current.seconds(p.beat * TICKS_PER_QUARTER) + (performance.now() - p.since) / 1000) / TICKS_PER_QUARTER : p.beat, round = loop.current?.now;
    return round?.on && p.beat < round.to && at >= round.to ? round.from + ((at - round.from) % (round.to - round.from)) : at;
  }, []);
  // What's heard of a moved tempo. It's only said: the made-up song goes by its own.
  const tempo = useRef(MOVED[state] ? (state === "tempo-ramp" ? 104 : 96) : undefined);
  const now = useMemo<Now>(() => {
    const clipAt: Now["clipAt"] = (t, c) => { const p = t.launched === undefined ? placedAt(t, beat()) : undefined; return ((beat() - (p?.from ?? 0) + (p?.into ?? 0)) % c.beats) / c.beats; };
    return {
      playing, beat, clipAt, tempo: () => tempo.current, peaks: (id) => (state === "trouble" && id === "kick" ? "peaks at +2.1 dB" : undefined), ...(song.loop?.now?.on && { ahead: () => roundAhead(song, beat()) }),
      meter: (id) => () => {
        const t = song.tracks.find((x) => x.id === id), c = t && sounding(t, beat());
        if (!t || !c || t.lack?.all) return 0;
        const at = clipAt(t, c) * c.beats;
        return t.level * Math.max(0, ...c.notes.map((k) => { const d = at - k.at; return d < 0 ? 0 : d < k.long ? 0.6 + 0.4 * k.loud - (t.rows ? d : 0) : Math.max(0, 0.6 - (d - k.long) * 2.4); }));
      },
    };
  }, [song, playing, beat]);
  useEffect(() => { place.current = { beat: beat(), since: performance.now(), moving: playing && !still }; }, [playing, beat]);
  const reached = useRef(0), songNow = useRef(song), did = useRef(false);
  songNow.current = song;
  useEffect(() => {
    if (did.current || !DOES[state]) return;
    did.current = true;
    void does(DOES[state]);
  }, []);
  const [volume, setVolume] = useState<Volume>(() => VOLUMES[ask.get("volume") ?? ""] ?? { db: -24 });
  const act = useMemo<Act>(() => {
    const track = (id: string, f: (t: Track) => Partial<Track>) => set((o) => ({ ...o, tracks: o.tracks.map((t) => (t.id === id ? { ...t, ...f(t) } : t)) }));
    const trackMoved: typeof track = (id, f) => set((o) => moved({ ...o, tracks: o.tracks.map((t) => (t.id === id ? { ...t, ...f(t) } : t)) }));
    const retimed = (f: (o: Song) => Partial<Song>) => set((o) => { const next = { ...o, ...f(o) }; return { ...next, time: timed(next) }; });
    /** Its sections, changed, and then in order, each as long as to the next. */
    const resect = (f: (all: Pick<Song["sections"][number], "id" | "name" | "at">[]) => Pick<Song["sections"][number], "id" | "name" | "at">[]) => set((o) => {
      const all = f(o.sections).map((s) => ({ ...s, bar: barAt(o, s.at) - 1 })).sort((a, b) => a.at - b.at);
      return { ...o, sections: all.map((s, i) => ({ ...s, bars: Math.max(0, (all[i + 1]?.bar ?? o.bars) - s.bar) })) };
    });
    const back = (made: { song: Song; notice?: string }) => { set(moved(made.song)); if (made.notice) say({ id: "back", text: made.notice }); };
    const all = (f: (t: Track) => Partial<Track>) => set((o) => ({ ...o, tracks: o.tracks.map((t) => ({ ...t, ...f(t) })) }));
    return {
      play: () => play((p) => !p), stayQuiet() {}, silence() {},
      loop: (from, to) => set((o) => ({ ...o, loop: { now: { from, to, on: true } } })), switchLoop: (on) => set((o) => ({ ...o, loop: o.loop?.now && { now: { ...o.loop.now, on, by: undefined } } })), removeLoop: () => set((o) => ({ ...o, loop: undefined })),
       startSound() {}, seek: (to) => { place.current = { ...place.current, beat: to, since: performance.now() }; }, keep: (what) => {
        const no = what && notKept(what);
        if (no) return no;
        const bars = what?.bars ?? 8;
        set((o) => ({ ...o, happened: [keptLine(bars, !!what?.newest), ...o.happened.filter((e) => e.id !== "k1")] }));
        say(kept(bars));
      }, wouldKeep, addTrack() {}, putPoints: async () => {}, takePoints() {}, pastePoints: async () => {}, movePoints: async () => {}, removePoints: async () => {}, putFill: () => Promise.resolve(), changeFill: () => Promise.resolve(), cutFill: () => Promise.resolve(), removeFill: () => Promise.resolve(), setThen: async () => {}, pointValue: () => undefined, readValue: () => ({ wrong: "" }), typeValue: async () => {}, drawLine: async () => {}, heightAt: (_, value) => ({ value, text: percent(value) }), renameTrack() {}, duplicateTrack() {}, moveTrack() {}, removeTrack() {}, removeTracks: (ids) => set((o) => ({ ...o, tracks: o.tracks.filter((t) => !ids.includes(t.id)) })), lostTrack() {}, lostMacro() {}, setAmount() {}, unlink() {}, removeMacro() {}, addMacro() {}, addKnob() {}, connectMacro() {}, findSound() {}, addSound() {},
      listen: (box, from, tap) => set((o) => ({ ...o, tracks: o.tracks.map((t) => ({ ...t, nodes: t.nodes.map((x) => (x.id === box && x.hears ? { ...x, hears: { sound: x.hears.sound, from: from === undefined ? [] : [from], ...(o.tracks.some((y) => y.id === from) && { tap: tap ?? x.hears.tap ?? "raw" }) } } : x)) })) })),
      renameBox: (id, box, name) => track(id, (t) => ({ nodes: t.nodes.map((x) => (x.id === box ? { ...x, name } : x)) })),
      box: (id, box, does) => {
        let before: Song | undefined;
        set((o) => { before ??= o; return changeBox(o, id, box, does); });
        if (does === "remove") say({ id: `removed ${box}`, text: "Removed it", actions: [{ name: "Undo", onPress: () => { if (before) set(before); unsay(`removed ${box}`); } }] });
      },
      sample() {}, sampleRound() {},
      addSection: (at, name) => resect((all) => [...all, { id: `s${at}+${name}`, name, at }]),
      renameSection: (id, name) => resect((all) => all.map((x) => (x.id === id ? { ...x, name } : x))),
      moveSection: (id, at) => resect((all) => all.flatMap((x) => (x.id === id ? [{ ...x, at }] : x.at === at ? [] : [x]))),
      removeSection: (id) => resect((all) => all.filter((x) => x.id !== id)),
      rampOf: (at) => { const m = "box" in at ? songNow.current.macros.find((x) => x.id === at.box) : undefined; return m && { id: m.id, name: m.name, text: m.text, percent: true }; },
      ramp: (id, typed, over) => {
        const m = songNow.current.macros.find((x) => x.id === id)!, to = Number(typed), bars = Number(over);
        if (!(to >= 0 && to <= 100)) return { field: "to", refused: "Use 0 to 100." };
        if (!whole(bars)) return { field: "over", refused: "Use whole bars, 1 or more." };
        if (state === "ramp-held") return { field: "to", refused: `Ana has hold of ${m.name}. Try again when they let go.` };
        if (Math.round(m.value * 100) === to) return { field: "to", refused: `${m.name} is already at ${to} %.` };
        set((o) => ({ ...o, coming: [...o.coming.filter((c) => c.id !== "ramp"), { id: "ramp", who: you, text: `${m.name} to ${to} %`, bar: 1, long: bars }] }));
      },
      renameMacro: (id, name) => set((o) => ({ ...o, macros: o.macros.map((m) => (m.id === id ? { ...m, name } : m)) })),
      // The made-up song takes what's asked, with no notice about clips: that's the real window's (`&pretend`).
      setTempo: (id, to) => retimed((o) => ({ tempos: o.tempos.map((x) => (x.id === id ? { ...x, ...to } : x)) })),
      addTempo: (at, bpm, glides) => retimed((o) => ({ tempos: [...o.tempos, { id: `b${at}`, at, bpm, glides }].sort((a, b) => a.at - b.at) })),
      setSignature: (id, to) => retimed((o) => ({ signatures: o.signatures.map((x) => (x.id === id ? { ...x, ...to } : x)) })),
      addSignature: (at, top, bottom) => retimed((o) => ({ signatures: [...o.signatures, { id: `g${at}`, at, top, bottom }].sort((a, b) => a.at - b.at) })),
      removeMark: (id) => retimed((o) => ({ tempos: o.tempos.filter((x) => x.id !== id), signatures: o.signatures.filter((x) => x.id !== id) })),
      moveMarks: (ids, at) => {
        if (at <= 0) return;
        const moved = <T extends { id: string; at: number }>(all: T[]) => (all.some((x) => ids.includes(x.id)) ? all.flatMap((x) => (ids.includes(x.id) ? [{ ...x, at }] : x.at === at ? [] : [x])).sort((a, b) => a.at - b.at) : all);
        retimed((o) => ({ tempos: moved(o.tempos), signatures: moved(o.signatures) }));
      },
      removeMarks: (ids) => retimed((o) => ({ tempos: o.tempos.filter((x) => !ids.includes(x.id)), signatures: o.signatures.filter((x) => !ids.includes(x.id)) })),
      setKey: (key) => set((o) => ({ ...o, key })),
      setAim: (aim) => set((o) => ({ ...o, aim })),
      volume: (db) => setVolume((v) => ({ ...v, db, moved: true })),
      turnTempo: (bpm) => { tempo.current = bpm; set((o) => ({ ...o, tempoMoved: { who: you } })); },
      letGoTempo() {},
      giveTempoBack: () => { tempo.current = undefined; set((o) => ({ ...o, tempoMoved: undefined })); },
      giveBack: (id) => back(giveBack(songNow.current, id)),
      record: (on) => set((o) => ({ ...o, recording: on || undefined })),
      allBack: () => {
        back(allBack(songNow.current, state === "off-held" ? { id: "energy", who: "Ana", name: "Energy" } : undefined));
        set((o) => ({ ...o, happened: [{ id: "back", who: you, text: "turned automation back on", when: "", edit: false }, ...o.happened.filter((e) => e.id !== "back")] }));
      },
      launch: (id, slot) => track(id, () => ({ waiting: { slot, who: you, text: slot === "stop" ? "Stops next bar" : "Next bar" } })),
      launchRow: (slot) => all((t) => (slot === "stop" || t.clips[slot] ? { waiting: { slot, who: you, text: slot === "stop" ? "Stops next bar" : "Next bar" } } : {})),
      backToSong: (id) => { const back = () => ({ launched: undefined, waiting: undefined }); if (id) track(id, back); else all(back); },
      level: (id, level) => { const made = { level, levelText: (level * 36 - 30).toFixed(1) + " dB" }; if (id === "main") set((o) => ({ ...o, master: { ...o.master!, ...made } })); else track(id, () => made); },
      pan: (id, pan) => track(id, () => ({ pan, panText: side(pan) })),
      mute: (id) => track(id, (t) => ({ muted: !t.muted })), solo: (id) => set((o) => { const tracks = o.tracks.map((t) => (t.id === id ? { ...t, soloed: !t.soloed } : t)), any = tracks.some((t) => t.soloed); return { ...o, tracks: tracks.map((t) => ({ ...t, hushed: any && !t.soloed })) }; }), clearSolo: () => all(() => ({ soloed: false, hushed: false })), muteTracks: (ids, muted) => ids.forEach((id) => track(id, () => ({ muted }))), soloTracks: (ids, soloed) => set((o) => { const tracks = o.tracks.map((t) => (ids.includes(t.id) ? { ...t, soloed } : t)), any = tracks.some((t) => t.soloed); return { ...o, tracks: tracks.map((t) => ({ ...t, hushed: any && !t.soloed })) }; }), clearClipped: () => set((o) => ({ ...o, master: { ...o.master!, clipped: false } })),
      unsent: () => ({ value: 0, text: "off" }),
      sendNew: () => {},
      sendLevel: (node, value) => set((o) => ({ ...o, tracks: o.tracks.map((t) => ({ ...t, goes: t.goes?.map((g) => (g.send?.node === node ? { ...g, send: { ...g.send, level: { ...g.send.level, value, text: (value * 40 - 34).toFixed(1) + " dB" } } } : g)) })) })),
      sendTap: (cables, tap) => set((o) => ({ ...o, tracks: o.tracks.map((t) => ({ ...t, goes: t.goes?.map((g) => (g.send?.cables[0] === cables[0] ? { ...g, send: { ...g.send!, tap } } : g)) })) })),
      stopSending: (cable) => set((o) => ({ ...o, tracks: o.tracks.map((t) => ({ ...t, goes: t.goes?.filter((g) => g.id !== cable), goesBack: t.goesBack?.filter((g) => g.id !== cable) })) })),
      moveOn: async (id, to) => {
        const made = to === "new" ? `new${reached.current++}` : to;
        set((o) => ({ ...o, tracks: [...o.tracks, ...(to === "new" ? [{ ...o.tracks[0]!, id: made, name: "Track 1", clips: [], placed: [], nodes: [], controls: [], automation: [], goes: [{ id: `${made} main`, to: "main" }] }] : [])].map((t) => (t.id === id ? { ...t, goes: [...(t.goes ?? []).filter((g) => g.to !== "main" && g.to !== made), { id: `${id} ${made}`, to: made }] } : t)) }));
        return { to: made };
      },
      sendOn: async (id, to, level) => {
        const made = to === "new" ? `new${reached.current++}` : to, goes = { id: `${id} ${made}`, to: made, ...(level !== undefined && { send: { node: `${id} ${made} feed`, level: { name: "level", value: (level + 34) / 40, text: `${level.toFixed(1)} dB` }, tap: "after" as const, cables: [] } }) };
        set((o) => ({ ...o, tracks: [...o.tracks, ...(to === "new" ? [{ ...o.tracks[0]!, id: made, name: "Track 1", clips: [], placed: [], nodes: [], controls: [], automation: [], goes: [{ id: `${made} main`, to: "main" }] }] : [])].map((t) => (t.id === id ? { ...t, goes: [...(t.goes ?? []), goes] } : t)) }));
        return { to: made };
      },
      whoRemoved: () => undefined,
      macro: (id, value) => (reached.current++, set)((o) => moved({ ...o, macros: o.macros.map((m) => (m.id === id ? { ...m, value } : m)) })),
      setting: (id, i, k, value, control) => trackMoved(id, (t) => { const key = control ? "controls" : "nodes"; return { [key]: t[key].map((x, a) => (a === i ? { ...x, settings: x.settings.map((v, b) => (b === k ? { ...v, value, live: undefined, text: reads(v.name, value) } : v)) } : x)) }; }),
      cancel: (id) => set((o) => ({ ...o, ...(o.loop?.waiting?.id === id && { loop: { now: o.loop.now } }), coming: o.coming.filter((c) => c.id !== id) })),
      closeRefusal: (id) => set((o) => ({ ...o, coming: o.coming.map((c) => (c.id === id ? { ...c, refused: undefined, needs: undefined } : c)) })),
      undo: (id) => set((o) => ({ ...o, happened: o.happened.map((e) => (e.id === id ? { ...e, undone: e.undone ? undefined : "you" } : e)) })),
      player: (id) => set((o) => ({ ...o, players: o.players.map((p) => (p.id === id ? { ...p, running: !p.running } : p)) })),
      startPlayer: (id) => set((o) => ({ ...o, players: o.players.map((p) => (p.id === id ? { ...p, running: true, still: undefined } : p)) })),
      addPlayer() {},
      keepNotes: (id) => set((o) => ({ ...o, players: o.players.map((p) => (p.id === id ? { ...p, running: false, when: "Stopped", onClip: undefined } : p)) })),
      removePlayer: (id) => set((o) => ({ ...o, players: o.players.filter((p) => p.id !== id) })),
      moveClips() {}, copyClips() {}, removeClips() {}, newClip() {}, copyBars() {}, clearBars() {}, insertBars() {}, removeBars() {}, takeClips() {}, pasteClips() {}, trimClips() {}, splitClips() {}, renameClip() {}, lostClip() {}, loopClip() {}, doubleLoop() {}, putInSong() {}, putRowInSong() {}, changePut() {}, copyToClips() {}, addClip() {}, slotClip() {}, duplicateSlot() {}, removeSlot() {}, pasteSlot() {}, slotClips() {}, removeSlots() {}, addRow() {}, duplicateRow() {}, moveRow() {}, removeRow() {}, renameRow() {}, putNotes() {}, changeNotes() {}, removeNotes() {}, shape() {}, shaping: () => ({ letGo: async () => ({ is: "done" as const }), back() {}, close() {} }), loudNotes() {},
      stopAgents: () => set((o) => ({ ...o, coming: [], players: o.players.map((p) => ({ ...p, running: false })) })),
    };
  }, []);
  const [trouble, setTrouble] = useState(TROUBLE.find((t) => t === state));
  const shown = useMemo(() => ({ ...song, off: offNames(song) }), [song]);
  // For the tests: lose the sound partway through something, see what still reaches the song, and be an agent.
  Object.assign(window, { cutSound: (to?: (typeof TROUBLE)[number]) => setTrouble(to), reached: () => reached.current, say, unsay, seek: act.seek, agent: (f: (song: Song) => Partial<Song>) => set((o) => ({ ...o, ...f(o) })) });
  if (ask.has("connect")) act.connect = async () => ({ address: "http://127.0.0.1:7373/mcp/a-key", key: "a-key", instructions: "# Making music in dawai" });
  if (ask.has("connect")) act.newKey = async () => ({ address: "http://127.0.0.1:7373/mcp/another-key", key: "another-key", made: Date.now(), instructions: "# Making music in dawai" });
  if (ask.has("songs")) act.songs = async () => [];
  act.startSound = () => { setTrouble("starting"); if (!still) setTimeout(() => setTrouble(undefined), 1500); };
  if (state === "opening") return <Opening name="Rain song" done={0.6} text="12 of 20" />;
  if (state === "newer") return <CouldNotOpen name="Rain song" why="It was made with a newer dawai than this one. Update dawai to open it. The song hasn’t been changed." actions={[{ name: "Open another song", onPress() {} }, { name: "Show it in Finder", onPress() {} }]} />;
  return <Window unheard={ask.has("unheard")} slots={ask.has("examples") ? withExamples : undefined} onDrop={(e) => say({ id: "dropped", text: `Dropped on the window: ${[...e.dataTransfer!.files].map((f) => f.name).join(", ")}` })} trouble={trouble} saved={ask.get("unsaved") === "failing" ? { failing: "dawai couldn’t write to the disk." } : ask.has("unsaved") ? "never" : "yes"} said={said} onSaid={unsay} song={shown} now={now} act={act} volume={volume} first={{ view: (ask.get("view") as View) ?? "Song", selected: ask.get("selected") ?? (song.tracks.some((t) => t.id === "bass") ? "bass" : song.tracks[8]?.id), open: ask.get("open") ?? undefined, line, tab: ask.get("tab")?.toLowerCase() }} />;
}
