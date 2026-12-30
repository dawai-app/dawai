// Launching by hand: what's asked for, and what's then drawn on each track.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask, Waiting } from "./messages.ts";
import { peopleOf, Shapes, songOf, comingOf } from "./now.ts";
import { launchedAt } from "./plays.ts";
import { Pretend } from "./pretend.ts";
import { NODES, small } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start() {
  const pretend = new Pretend(small().song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").map(({ ask: _, ...a }) => a);
  const tracks = () => {
    const known = dawai.known(), who = peopleOf(known, new Shapes());
    return songOf(known, comingOf(known.waiting, who, known.music!, 0, known.playback.place.running), new Map(), who).tracks;
  };
  const bass = () => tracks().find((t) => t.name === "Bass")!;
  const is = () => tracks().map((t) => [t.name, t.launched, t.waiting && `${t.waiting.slot} ${t.waiting.text} (${t.waiting.who.name})`]);
  return { pretend, dawai, act, asked, said, tracks, bass, is };
}
const plays = (p: Pretend) => { p.playback = { playing: true, turn: 2, place: { at: 8, running: 8 }, unheard: false }; p.say({ is: "playback", playback: p.playback }); };

test("a launch, a stop, a row and the way back are asked for as dawai takes them", async () => {
  const { act, asked, bass, dawai } = await start(), t = bass(), rows = dawai.song.all("row").sort((a, b) => a.order - b.order);
  act.launch(t.id, 1); act.launch(t.id, "stop"); act.launchRow(1); act.launchRow("stop"); act.backToSong();
  act.launch(t.id, 2); // an empty slot
  assert.deepEqual(asked(), [{ is: "launch", clip: t.clips[1]!.id }, { is: "stop", track: t.id }, { is: "launch", row: rows[1]!.id }, { is: "stop", all: true }, { is: "back", all: true }]);
});

test("each track shows what waits for it and then what it plays", async () => {
  const { pretend, act, bass, tracks, is, dawai } = await start(), before = tracks();
  assert.deepEqual(is(), [["Drums", undefined, undefined], ["Bass", undefined, undefined], ["Chords", undefined, undefined]]);
  plays(pretend);
  act.launch(bass().id, 1);
  assert.deepEqual(is()[1], ["Bass", undefined, "1 Next bar (You)"]);
  assert.equal(tracks()[0], before[0], "what hasn't changed is the same object, so it isn't drawn again");
  assert.equal(bass(), bass(), "also a track that waits");
  pretend.land();
  assert.deepEqual(is()[1], ["Bass", 1, undefined]);
  act.launch(bass().id, "stop");
  assert.deepEqual(is()[1], ["Bass", 1, "stop Stops next bar (You)"]);
  pretend.land();
  assert.deepEqual(is()[1], ["Bass", "stopped", undefined]);
  act.backToSong();
  pretend.land();
  assert.deepEqual(is()[1], ["Bass", undefined, undefined]);
  // While nothing plays it's at once, and a launch starts the music.
  pretend.playback = { ...pretend.playback, playing: false }; pretend.say({ is: "playback", playback: pretend.playback });
  act.launch(bass().id, "stop");
  assert.deepEqual([is()[1], dawai.known().playback.playing], [["Bass", "stopped", undefined], false]);
  act.backToSong();
  assert.deepEqual(is()[1], ["Bass", undefined, undefined]);
  // A clip that's no longer on the track leaves it silent.
  act.launch(bass().id, 0);
  assert.deepEqual([is()[1], dawai.known().playback.playing], [["Bass", 0, undefined], true]);
  pretend.say({ is: "plays", plays: pretend.plays.map((p) => ({ ...p, ...("clip" in p && { gone: true as const }) })) });
  assert.deepEqual(is()[1], ["Bass", "stopped", undefined]);
});

test("an agent's waiting launch says who and when, and of two at one moment the person's counts", async () => {
  const { pretend, bass, is } = await start(), clips = bass().clips.map((c) => c!.id as `c${number}`), track = bass().id;
  const cue = (number: number, who: string, running: number, does: Waiting["does"]): Waiting => ({ number, who, title: "a cue", tracks: [], cue: true, asked: "4 bars", lands: { at: running, running }, held: false, needs: [], loading: [], does });
  const waits = (...all: Waiting[]) => pretend.say({ is: "waiting", waiting: all });
  waits(cue(1, "a2", 16, [{ launch: clips[1]! }]));
  assert.equal(is()[1]![2], "1 On Play (Moss)");
  // Play wouldn't get there either.
  const { lands: _, ...late } = { ...cue(1, "a2", 16, [{ launch: clips[1]! }]), after_the_end: true as const };
  waits(late);
  assert.equal(is()[1]![2], "1 After the end marker (Moss)");
  plays(pretend);
  waits(cue(1, "a2", 24, [{ launch: clips[1]! }]));
  assert.equal(is()[1]![2], "1 In 4 bars (Moss)");
  waits(late);
  assert.equal(is()[1]![2], "1 After the end marker (Moss)");
  waits(cue(1, "p1", 16, [{ launch: clips[0]! }]), cue(2, "a2", 16, [{ stop: track as `t${number}` }]), cue(3, "a2", 32, [{ launch: clips[1]! }]));
  assert.match(is()[1]![2] as string, /^0 .*\(You\)$/);
});

test("how far through a launched clip is", async () => {
  const { pretend, act, bass, dawai } = await start(), t = bass(), clip = t.clips[1]!;
  act.launch(t.id, 1); // at 0 played in all
  assert.equal(clip.beats, 8);
  pretend.playback = { playing: false, turn: 9, place: { at: 2, running: 10 }, unheard: false }; pretend.say({ is: "playback", playback: pretend.playback });
  assert.equal(launchedAt(dawai.known().plays, t.id, clip, dawai), 0.25);
});

test("refused, a notice says why", async () => {
  const { pretend, act, bass, said, is } = await start();
  pretend.refusal = { wrong: "It isn't there any more" };
  act.launch(bass().id, 1);
  await settled();
  assert.deepEqual([said.map((m) => m.text), is()[1]], [["“Reply” wasn’t launched. It isn’t there any more."], ["Bass", undefined, undefined]]);
});

test("\"Back to the song\" says when, while every track waits to go back", async () => {
  const { pretend, act, dawai } = await start(), back = () => songOf(dawai.known(), comingOf(dawai.known().waiting, new Map(), dawai.known().music!, 0, 8), new Map(), new Map()).back;
  plays(pretend);
  act.launch(dawai.song.all("track").find((t) => t.name === "Bass")!.id, 1);
  assert.equal(back(), undefined, "a launch that waits is not a way back");
  act.backToSong();
  assert.equal(back(), "Back next bar");
  pretend.land();
  assert.equal(back(), undefined);
});

test("one track is given back by itself, and the button for all of them says nothing of it", async () => {
  const { pretend, act, asked, bass, is, dawai } = await start(), drums = dawai.song.all("track").find((t) => t.name === "Drums")!.id;
  const back = () => songOf(dawai.known(), comingOf(dawai.known().waiting, new Map(), dawai.known().music!, 0, 8), new Map(), new Map()).back;
  plays(pretend);
  act.launch(bass().id, 1); act.launch(drums, "stop");
  pretend.land();
  act.backToSong(drums);
  assert.deepEqual([asked().at(-1), back()], [{ is: "back", track: drums }, undefined]);
  pretend.land();
  assert.deepEqual(is().slice(0, 2), [["Drums", undefined, undefined], ["Bass", 1, undefined]]);
});

test("a launch that waits for a recording says so, also while nothing plays", async () => {
  const { pretend, tracks, bass } = await start(), clip = bass().clips[1]!.id as Waiting["tracks"][number];
  const held = (needs: number[]): Waiting => ({ number: 9, who: "p1", title: "launch", tracks: [], cue: true, asked: "bar", held: true, needs, loading: ["rain.wav"], does: [{ launch: clip }] });
  for (const needs of [[], [8]]) {
    pretend.say({ is: "waiting", waiting: (pretend.waiting = [held(needs)]) });
    assert.equal(tracks().find((t) => t.name === "Bass")!.waiting!.text, "When loaded");
  }
});
