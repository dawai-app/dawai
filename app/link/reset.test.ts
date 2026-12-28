// Delete and double-click put a setting back where it started, and never make a track suddenly loud: plan/look.md, "Several
// at once". These call what the controls call, through `act.reset`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Act, Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import type { Id } from "./records.ts";
import { NODES, Writing } from "./songs.ts";
import { Pretend } from "./pretend.ts";

/** Where `db` is on a level, which goes from -60, "off", to +6. */
const at = (db: number) => (db + 60) / 66;
const settled = () => new Promise((r) => setTimeout(r));

/** Three tracks with an EQ each, and their levels and EQ gains as given, in dB. */
/** `down`: a key or the mouse is held. */
async function start(levels: number[] = [0, 0, 0], gains: number[] = [0, 0, 0], down?: Promise<undefined>) {
  const w = new Writing();
  w.track("Master", 0, "main");
  const tracks = ["Bass", "Drums", "Voice"].map((name, i) => {
    const t = w.track(name, i + 1), eq = w.node(t.track, "eq", { set: { bass: gains[i] } }), limiter = w.node(t.track, "limiter", { set: { push: gains[i] } });
    w.cable(eq, limiter); w.cable(limiter, t.mute); w.cable(t.track, "main", undefined, { tap: "after" });
    Object.assign(w.song.find((x) => x.id === t.level)!, { set: { level: levels[i] } });
    return { ...t, eq, limiter };
  }) as unknown as [Made, Made, Made];
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => down, elsewhere: () => false, before: () => false });
  dawai.known();
  /** What's asked for, each change as its values. */
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").flatMap((m): unknown[] => (m.is === "edit" ? [m.steps.map((s) => ("set" in s ? s.now : s))] : m.is === "turn" ? [m.all.map((s) => ("now" in s ? s.now : s))] : []));
  const reset = (turns: (act: Act) => void) => act.reset!(() => turns(act));
  return { pretend, dawai, act, tracks, asked, reset, said: () => said.map((m) => m.text) };
}
type Made = { track: Id; level: Id; eq: Id; limiter: Id };

const levelBack = (act: Act, t: Made) => act.level(t.track, at(0));
/** The EQ is the first device on each track, and the limiter the second. */
const eqBack = (act: Act, t: Made) => act.setting(t.track, 0, 0, 0.5);
const pushBack = (act: Act, t: Made) => act.setting(t.track, 1, 0, 1 / 3);

test("one level goes back to 0 dB, unless that would make it more than 6 dB louder or it's off", async () => {
  const one = async (db: number) => {
    const { tracks, reset, asked, said } = await start([db, 0, 0]);
    reset((act) => levelBack(act, tracks[0]));
    return { asked: asked(), said: said() };
  };
  for (const db of [-4, -6, 3]) assert.deepEqual(await one(db), { asked: [[0]], said: [] }, `from ${db} dB`);
  assert.deepEqual(await one(-20), { asked: [], said: ["Not reset: Bass would be 20 dB louder. Type a value instead."] });
  assert.deepEqual(await one(-6.2), { asked: [], said: ["Not reset: Bass would be 7 dB louder. Type a value instead."] });
  assert.deepEqual(await one(-60), { asked: [], said: ["Not reset: Bass is off. Type a value instead."] });
});

test("several levels go back together or not at all", async () => {
  const several = async (levels: number[]) => {
    const { tracks, reset, asked, said } = await start(levels);
    reset((act) => tracks.forEach((t) => levelBack(act, t)));
    return { asked: asked(), said: said() };
  };
  assert.deepEqual(await several([-4, -5, 2]), { asked: [[0, 0, 0]], said: [] });
  assert.deepEqual(await several([-4, -20, -4]), { asked: [], said: ["Not reset: Drums would be 20 dB louder."] });
  assert.deepEqual(await several([-4, -60, -4]), { asked: [], said: ["Not reset: Drums is off."] });
  assert.deepEqual(await several([-10, -20, -30]), { asked: [], said: ["Not reset: 3 tracks would be more than 6 dB louder."] });
  assert.deepEqual(await several([-60, -60, 0]), { asked: [], said: ["Not reset: 2 tracks are off."] });
});

test("with several selected and only one to put back, no other moves along", async () => {
  // Delete is still held down, as under a hand.
  const { tracks: [bass, drums], act, reset, asked, said } = await start([0, -6, 0], undefined, new Promise(() => {}));
  act.selects!(() => [`level:${bass.track}`, `level:${drums.track}`]);
  reset((act) => levelBack(act, drums));
  assert.deepEqual([asked(), said()], [[[0]], []]);
});

test("device knobs in dB: rises on one track count together, and on two tracks each by itself", async () => {
  const run = async (gains: number[], turns: (act: Act, tracks: [Made, Made, Made]) => void) => {
    const { tracks, reset, asked, said } = await start(undefined, gains);
    reset((act) => turns(act, tracks));
    return { asked: asked(), said: said() };
  };
  const onOne = (act: Act, [bass]: [Made, Made, Made]) => { eqBack(act, bass); pushBack(act, bass); };
  assert.deepEqual(await run([-4, 0, 0], onOne), { asked: [], said: ["Not reset: Bass would be 8 dB louder."] });
  assert.deepEqual(await run([-3, 0, 0], onOne), { asked: [[0, 0]], said: [] });
  assert.deepEqual(await run([-4, -4, 0], (act, [bass, drums]) => { eqBack(act, bass); eqBack(act, drums); }), { asked: [[0, 0]], said: [] });
  // What goes down on a track makes no room for what goes up.
  const { tracks, reset, asked, said, pretend } = await start(undefined, [-8, 0, 0]);
  pretend.by("a2", { set: tracks[0].limiter, field: "set.push", now: 12 });
  await settled();
  reset((act) => { eqBack(act, tracks[0]); pushBack(act, tracks[0]); });
  assert.deepEqual([asked(), said()], [[], ["Not reset: Bass would be 8 dB louder."]]);
});

test("it's measured from what's heard: what automation has, and what was asked a moment ago", async () => {
  const moved = await start([0, 0, 0]);
  moved.pretend.place(1, 1, undefined, {}, { [moved.tracks[0].level]: { level: -20 } });
  moved.reset((act) => levelBack(act, moved.tracks[0]));
  assert.deepEqual([moved.asked(), moved.said()], [[], ["Not reset: Bass would be 20 dB louder. Type a value instead."]]);
  // Turned down, and Delete before dawai has answered.
  const quick = await start([0, 0, 0]);
  quick.act.level(quick.tracks[0].track, at(-30));
  quick.reset((act) => levelBack(act, quick.tracks[0]));
  assert.deepEqual([quick.asked(), quick.said()], [[[-30]], ["Not reset: Bass would be 30 dB louder. Type a value instead."]]);
});

test("a send goes back to off, a device's knob tells where it started, and a level starts at 0 dB", async () => {
  const w = new Writing();
  w.track("Master", 0, "main");
  const bass = w.track("Bass", 1), echo = w.track("Echo", 2), eq = w.node(bass.track, "eq", { set: { bass: 3 } }), feed = w.node(bass.track, "feed", { set: { level: -12 } });
  w.cable(eq, bass.mute); w.cable(bass.track, "main", undefined, { tap: "after" }); w.cable(bass.track, feed, "sound", { tap: "after" }); w.cable(feed, echo.track); w.cable(echo.track, "main", undefined, { tap: "after" });
  const dawai = new Dawai(new Pretend(w.song, NODES).connect);
  await settled();
  const track = dawai.known().music!.tracks[0]!;
  assert.deepEqual([track.levelStart, track.goes!.find((g) => g.send)!.send!.level.start, track.nodes.find((n) => n.is === "eq")!.settings[0]!.start], [at(0), 0, 0.5]);
});
