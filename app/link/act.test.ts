// What a person does, as requests, and what's said when one didn't happen.
import assert from "node:assert/strict";
import { test } from "node:test";
import { landsWithout, startOf } from "../views/bars.ts";
import { barAfter } from "../views/loop.ts";
import type { Now, Said } from "../views/model.ts";
import { acting, noticing, telling } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { NODES, Writing } from "./songs.ts";
import type { Ask, Waiting } from "./messages.ts";
import { clipsIn } from "./changed.ts";
import { aheadOf, comingOf, happenedOf, loopOf, peopleOf, placeOf, Shapes, songOf } from "./now.ts";
import { INSTRUCTIONS, Pretend } from "./pretend.ts";
import { rampsOf } from "./ramps.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start(takes?: string[]) {
  const w = new Writing(), bass = w.track("Bass", 1), sampler = w.node(bass.track, "sampler"), filter = w.node(bass.track, "filter"), lfo = w.node(bass.track, "lfo"), macro = w.node("song", "macro", { name: "Energy" });
  w.cable(sampler, filter); w.cable(filter, bass.mute); w.cable(lfo, filter, "cutoff", { amount: 7 });
  const pretend = Object.assign(new Pretend(w.song, NODES), takes && { takes }), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [], unsaid: string[] = [], refused = new Map<string, string | undefined>(), here = { gesture: 1, elsewhere: false, down: undefined as Promise<"back" | undefined> | undefined };
  const act = acting(dawai, { say: (m) => said.push(m), unsay: (id) => unsaid.push(id), refuse: (row, why) => refused.set(row, why), gesture: () => here.gesture, letGo: () => here.down, elsewhere: () => here.elsewhere, before: () => false });
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").map(({ ask: _, ...a }) => a);
  const track = () => dawai.known().music!.tracks[0]!;
  return { pretend, dawai, act, asked, said, unsaid, refused, here, track, ids: { ...bass, sampler, filter, lfo, macro } };
}

test("levels, mute, knobs and macros become edits, in real units", async () => {
  const { act, asked, ids, here, track } = await start(), edit = (set: string, field: string, now: unknown, group?: string) => ({ is: "edit", steps: [{ set, field, now }], ...(group && { group }) });
  act.level(ids.track, 0.5); act.mute(ids.track);
  here.gesture = 2;
  act.setting(ids.track, 1, 1, 0.5); act.setting(ids.track, 1, 0, 1); act.setting(ids.track, 0, 0, 0.25, true); act.macro(ids.macro, 0.35);
  assert.deepEqual(asked(), [
    edit(ids.level, "set.level", -27, `turn 1 ${ids.level} level`), edit(ids.mute, "set.mute", true),
    edit(ids.filter, "set.cutoff", 632, `turn 2 ${ids.filter} cutoff`), edit(ids.filter, "set.kind", "High", `turn 2 ${ids.filter} kind`), edit(ids.lfo, "set.depth", 25, `turn 2 ${ids.lfo} depth`), edit(ids.macro, "set.value", 35, `turn 2 ${ids.macro} value`),
  ]);
  assert.deepEqual([track().levelText, track().muted, track().nodes[1]!.settings.map((s) => s.text)], ["−27 dB", true, ["High", "632 Hz"]]);
  act.mute(ids.track);
  assert.equal(track().muted, false);
  act.box(ids.track, ids.filter, "switch");
  assert.deepEqual([asked().at(-1), track().nodes[1]!.state], [edit(ids.filter, "on", false), "Off"]);
});

test("while a hand is on a knob its moves are no edits, and one that was refused is told once", async () => {
  const { act, asked, ids, here, said, pretend, track } = await start(), of = (set: string, now: number) => ({ group: `turn 1 ${set} value`, all: [{ set, field: "set.value", now }] });
  let off!: () => void;
  here.down = new Promise((r) => { off = () => r(undefined); });
  act.macro(ids.macro, 0.2); act.macro(ids.macro, 0.35);
  act.mute(ids.track); // it's on or off, so that's an edit as ever
  pretend.refusal = { wrong: "No" };
  off();
  await settled();
  assert.deepEqual(asked(), [{ is: "turn", ...of(ids.macro, 20) }, { is: "turn", ...of(ids.macro, 35) }, { is: "edit", steps: [{ set: ids.mute, field: "set.mute", now: true }] }, { is: "let_go", ...of(ids.macro, 35) }]);
  assert.deepEqual([said.map((m) => m.text), track().muted], [["“Energy” wasn’t changed. No."], true]);
});

test("after a fault, a stop that never got there says that the sound may go on, but not once dawai has been quit", async () => {
  const gone = async (quits: boolean) => {
    const { pretend, act, said, dawai } = await start();
    pretend.say({ is: "fault", wrong: "A fault", fix: "Quit" }, ...(quits ? [{ is: "stopping" } as const] : []));
    pretend.cut(true);
    act.stopSound();
    await settled();
    dawai.close();
    return said.map((m) => m.text);
  };
  assert.deepEqual([await gone(false), await gone(true)], [["The sound may go on, because the connection to dawai broke. Quit dawai to stop it."], []]);
});

test("a knob inside a Notes box turns that one, and goes by its proper name", async () => {
  const w = new Writing(), bass = w.track("Bass", 1), name = (is: string) => ({ name: is }), drive = w.node(bass.track, "filter", name("filter")), notes = w.node(bass.track, "notes", name("notes")), saw = w.node(notes, "sampler", name("sampler")), filter = w.node(notes, "filter", name("filter")), lfo = w.node(notes, "lfo", name("lfo"));
  w.cable(saw, filter); w.cable(filter, notes, "out"); w.cable(notes, drive); w.cable(drive, bass.mute); w.cable(lfo, filter, "cutoff");
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const set = () => pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).map((s) => "set" in s && [s.set, s.field]), track = dawai.known().music!.tracks[0]!;
  track.nodes.forEach((n, i) => n.settings.length && act.setting(track.id, i, n.settings.length - 1, 0.5));
  act.setting(track.id, 0, 0, 0.5, true);
  assert.deepEqual(set(), [[notes, "set.release"], [saw, "set.tune"], [filter, "set.cutoff"], [drive, "set.cutoff"], [lfo, "set.depth"]]);
  await settled();
  pretend.refusal = { wrong: "Moss is changing it" };
  act.setting(track.id, 2, 1, 0.7);
  await settled();
  pretend.refusal = { wrong: "Moss is changing it" };
  act.box(track.id, filter, "switch");
  await settled();
  assert.deepEqual(said.map((m) => m.text), ["“Filter Cutoff” wasn’t changed. Moss is changing it.", "“Filter” wasn’t switched off. Moss is changing it."]);
});

test("play and pause, the ruler, cancel and undo", async () => {
  const { act, asked, pretend, dawai } = await start();
  act.play(); act.play(); act.seek(12.34567);
  pretend.by("a2", { set: "song", field: "name", now: "New" });
  act.undo("501"); act.cancel("412"); act.back!("undo");
  await settled();
  assert.deepEqual(asked(), [{ is: "play" }, { is: "pause" }, { is: "play_marker", at: 12.346 }, { is: "jump", at: 12.346 }, { is: "undo", number: 501 }, { is: "cancel", number: 412 }]);
  // The same button on an undone change does it again: it undoes the undo.
  pretend.say({ is: "change", change: { edit: 600, after: 501, who: "p1", date: 0, bar: 1, title: "undid it", lines: [], undoes: [501], did: [] } });
  assert.deepEqual(dawai.known().happened.map((h) => h.undone), [{ by: 600, who: "p1" }]);
  act.undo("501");
  assert.deepEqual(asked().at(-1), { is: "undo", number: 600 });
  pretend.say({ is: "change", change: { edit: 601, after: 600, who: "p1", date: 0, bar: 1, title: "redid it", lines: [], undoes: [600], did: [] } });
  assert.deepEqual(dawai.known().happened.map((h) => h.undone), [undefined]);
  act.undo("501");
  assert.deepEqual(asked().at(-1), { is: "undo", number: 601 }, "and undoing it again undoes that");
});

test("a place gone to by hand moves the play marker too, a click in a track only the marker, and Play begins there unless it goes on", async () => {
  const { act, asked, pretend, dawai } = await start();
  act.setMarker!(8);
  await settled();
  assert.deepEqual(asked(), [{ is: "play_marker", at: 8 }]);
  assert.equal(dawai.known().playMarker?.at, 8);
  act.seek(16);
  act.setMarker!(4);
  await settled();
  act.play();
  await settled();
  assert.equal(pretend.playback.place.at, 4, "Play begins at the marker");
  act.play();
  await settled();
  pretend.playback.place = { at: 21, running: 21 };
  act.goOn!();
  await settled();
  assert.deepEqual(asked().at(-1), { is: "play", going_on: true });
  assert.equal(pretend.playback.place.at, 21, "from where it stopped");
  act.goOn!();
  await settled();
  assert.deepEqual(asked().at(-1), { is: "pause" }, "while it plays, it stops it");
});

test("while an agent's music plays, the button pauses it, and what's said of it goes at once", async () => {
  const { act, asked, pretend, said, unsaid } = await start(["play", "pause"]), plays = () => asked().map((a) => a.is);
  pretend.playback = { ...pretend.playback, playing: true, by: "a2" };
  pretend.say({ is: "playback", playback: pretend.playback });
  act.stopAgents();
  assert.equal(said.at(-1)!.text, "dawai can’t stop agents yet. To stop the music, press Stop.");
  act.play();
  assert.deepEqual(unsaid, ["music"]);
  act.play();
  assert.deepEqual(plays(), ["pause", "play"]);
});

test("Play pressed again before dawai answers goes by what was last asked, and by dawai's answer once it's refused", async () => {
  const { act, asked, pretend, dawai } = await start(), plays = () => asked().map((a) => a.is);
  pretend.holding = true;
  act.play(); act.play(); act.play();
  assert.deepEqual(plays(), ["play", "pause", "play"]);
  pretend.answer(); await settled();
  assert.equal(dawai.known().playback.playing, true);
  act.play();
  assert.equal(plays().at(-1), "pause");
  pretend.answer(); await settled();
  pretend.refusal = { wrong: "There's no sound" };
  act.play();
  pretend.answer(); await settled();
  act.play();
  assert.deepEqual(plays().slice(-2), ["play", "play"]);
});

test("a refused edit says what didn't happen and why, and stays", async () => {
  const { act, pretend, said, ids } = await start();
  pretend.refusal = { wrong: "Filter is being changed by an agent", fix: "Wait for it" };
  act.setting(ids.track, 1, 1, 0.5);
  await settled();
  assert.deepEqual(said, [{ id: "refused changed Filter Cutoff", stays: true, text: "“Filter Cutoff” wasn’t changed. Filter is being changed by an agent. Wait for it." }]);
  pretend.refusal = { wrong: "Again." };
  act.setting(ids.track, 1, 1, 0.6);
  await settled();
  assert.equal(said[1]!.id, said[0]!.id, "the same thing refused again takes the place of its own message");
  pretend.refusal = { wrong: "There's no sound" };
  act.play();
  await settled();
  assert.equal(said.at(-1)!.text, "It didn’t play. There’s no sound.");
});

test("a refused row says so under it, until it's tried again or closed", async () => {
  const { act, pretend, refused, said } = await start();
  pretend.refusal = { wrong: "It has landed", fix: "Undo it instead" };
  act.cancel("412");
  await settled();
  assert.deepEqual([[...refused], said], [[["cancel 412", "It has landed. Undo it instead."]], []]);
  act.closeRefusal!("412");
  assert.equal(refused.get("cancel 412"), undefined);
});

test("a refused name: in its field, or a notice when the person has gone on", async () => {
  const { act, pretend, said, here, ids, track } = await start(), long = "x".repeat(300);
  assert.equal(await act.renameBox(ids.track, ids.filter, "Dirt"), undefined);
  assert.equal(track().nodes[1]!.name, "Dirt");
  pretend.refusal = { wrong: "It's too long" };
  assert.equal(await act.renameBox(ids.track, ids.filter, long), "It’s too long.");
  assert.deepEqual([said, track().nodes[1]!.name], [[], "Dirt"]);
  here.elsewhere = true;
  pretend.refusal = { wrong: "It's too long" };
  assert.equal(await act.renameMacro(ids.macro, long), undefined);
  assert.equal(said[0]!.text, "“Energy” wasn’t renamed. It’s too long.");
});

test("what dawai doesn't take is off, and so is what nobody can do yet", async () => {
  const all = (await start()).act.cannot!, few = (await start(["play", "pause"])).act.cannot!;
  for (const does of ["startSound"]) assert.ok(all.has(does), does);
  for (const does of ["player", "ramp", "stopRamp", "launch", "launchRow", "backToSong", "solo", "clearSolo", "stopAgents", "record"]) assert.deepEqual([all.has(does), few.has(does)], [false, true], does);
  for (const does of ["restart", "undo", "back", "cancel", "seek", "play", "keep", "sample"]) assert.deepEqual([all.has(does), few.has(does)], [false, does !== "play"], does);
});

test("Stop agents says what dawai ended, and waits to be closed only if something still comes", async () => {
  const { act, asked, pretend, said } = await start();
  act.stopAgents();
  await settled();
  assert.deepEqual([asked(), said], [[{ is: "stop_agents" }], [{ id: "stopped agents", text: "Agents had nothing running." }]]);
  pretend.stopping = { cancelled: 2, ramps: 0, players: 0, stays: [] };
  act.stopAgents();
  await settled();
  assert.deepEqual(said.at(-1), { id: "stopped agents", text: "Cancelled 2 changes." });
  pretend.waiting = [{ number: 412, who: "a2", title: "add Rain", tracks: [], cue: false, asked: "bar", held: true, needs: [], loading: [] }];
  pretend.say({ is: "waiting", waiting: pretend.waiting });
  pretend.stopping = { ...pretend.stopping, stays: [412] };
  act.stopAgents();
  await settled();
  assert.deepEqual(said.at(-1), { id: "stopped agents", stays: true, text: "Cancelled 2 changes. 1 change stays, because something of yours needs it: “add Rain” any moment." });
  pretend.refusal = { wrong: "It can't" };
  act.stopAgents();
  await settled();
  assert.deepEqual(said.at(-1), { id: "stopped agents", stays: true, text: "Agents weren’t stopped. It can’t." });
});

test("a break that ends several requests is one notice", async () => {
  const say = async (...all: ["unknown" | "not made", string][]) => {
    const said: Said[] = [], tell = telling((m) => said.push(m));
    for (const [is, name] of all) tell({ is }, { name, done: "changed", doing: "changing" });
    await settled();
    return said.map((m) => m.text);
  };
  assert.deepEqual(await say(["unknown", "Answer"]), ["The connection broke while you were changing “Answer”. Check whether it happened."]);
  assert.deepEqual(await say(["not made", "Answer"]), ["“Answer” wasn’t changed. The connection to dawai broke."]);
  assert.deepEqual(await say(["unknown", "A"], ["not made", "A"], ["not made", "A"]), ["The connection broke while you were changing “A”. Check whether it happened."], "a whole drag");
  assert.deepEqual(await say(["not made", "A"], ["unknown", "B"], ["not made", "C"], ["unknown", "D"], ["unknown", "E"]), ["2 of your changes weren’t made. The connection to dawai broke.", "The connection broke while you were making 3 changes. Check whether they’re there."]);
});

test("later changes to something that's refused are in the same notice", async () => {
  const said: Said[] = [], tell = telling((m) => said.push(m)), why = { is: "refused", ask: 1, wrong: "There's a clip there" } as const;
  tell({ is: "refused", along: 3, why }, { name: "Answer", done: "added", doing: "adding" });
  tell({ is: "refused", along: 1, why }, { name: "Reply", done: "added", doing: "adding" });
  tell({ is: "went along" }, { name: "x", done: "", doing: "" });
  assert.deepEqual(said.map((m) => m.text), ["“Answer” wasn’t added, nor the 3 changes you made to it. There’s a clip there.", "“Reply” wasn’t added, nor the change you made to it. There’s a clip there."]);
});

test("who's here, what's waiting and what has happened, for the views", async () => {
  const { dawai } = await start(), { music } = dawai.known(), who = peopleOf({ you: "p1", people: [{ id: "a2", name: "Moss", person: false }, { id: "p1", name: "Anna", person: true }, { id: "a3", name: "Pico", person: false }] }, new Shapes());
  assert.deepEqual([...who.values()], [{ name: "Moss", shape: 1 }, { name: "You", shape: 0 }, { name: "Pico", shape: 2 }]);
  const waiting: Waiting = { number: 7, who: "a2", title: "added 3 notes", tracks: ["t100"], cue: false, asked: "4 bars", lands: { at: 0, running: 116 }, held: false, needs: [], loading: [] };
  // It's at beat 9, in bar 3, and has played 101 in all: 15 beats on is beat 24, the start of bar 7.
  const coming = comingOf([waiting, { ...waiting, number: 8, held: true, loading: ["a.wav"] }, { ...waiting, number: 9, lands: undefined, needs: [8], tracks: ["t1", "t2"] }], who, music!, 9, 101);
  // 8 only waits for its recording, so it's at the next bar line until that's loaded.
  assert.deepEqual(coming.map((c) => [c.id, c.track, c.bar, c.when, c.loading, c.waits]), [
    ["8", "t100", 1, undefined, true, "a.wav to load"],
    ["7", "t100", 4, undefined, undefined, undefined],
    ["9", undefined, 0, "after what it needs", undefined, "“added 3 notes”, by Moss"],
  ]);
  const more = comingOf([waiting, { ...waiting, number: 8, title: "b" }, { ...waiting, number: 9, title: "c", needs: [7, 8], loading: ["9f.wav", "a.wav", "b.wav"] }, { ...waiting, number: 10, lands: undefined, held: true }], who, music!, 9, 101, [], (file) => (file === "9f.wav" ? "rain.wav" : file));
  assert.deepEqual([more.map((c) => c.id), more.at(-1)!.waits], [["10", "7", "8", "9"], "“added 3 notes”, by Moss and “b”, by Moss, and rain.wav and 2 more to load"], "any moment is the soonest");
  // A row that's launched, or everything stopped, names no track. A launch on one track names it.
  const cued = (tracks: string[]) => comingOf([{ ...waiting, cue: true, tracks: tracks as never }], who, music!, 9, 101)[0]!.about;
  assert.deepEqual([cued(["t1", "t2"]), cued(["t1"])], [undefined, ["t1"]]);
  const change = { edit: 5, after: 4, who: "a3", date: 0, bar: 12, title: "added a clip", called: "a reply for the bass", lines: [], undoes: [], did: [] };
  assert.deepEqual(happenedOf([{ change, undone: { by: 6, who: "p1" } }], who, new Map([["undo 5", "No."], ["cancel 5", "Not this one."]])), [{ lines: ["added a clip"], id: "5", who: who.get("a3"), text: "a reply for the bass", when: "bar 12", edit: true, date: 0, undone: "you", refused: "No." }]);
  const [whole, other] = happenedOf([{ change, together: "changed Level from 0 to −6 dB" }, { change, undone: { by: 6, who: "a2" } }], who, new Map());
  assert.deepEqual([whole!.text, other!.undone], ["changed Level from 0 to −6 dB", "Moss"], "a drag in the words for all of it");
});

test("someone else who worked on the song has a name, and isn't here", async () => {
  const { dawai } = await start(), known = { ...dawai.known(), you: "p5e", people: [{ id: "p7a", name: "Anna", person: true }, { id: "p5e", name: "You", person: true }, { id: "a2", name: "Moss", person: false, is: "here" as const }] };
  const who = peopleOf(known, new Shapes());
  assert.deepEqual([...who.values()].map((p) => p.name), ["Anna", "You", "Moss"]);
  assert.deepEqual(songOf(known, [], new Map(), who).people.map((p) => p.name), ["You", "Moss"]);
});

test("while bars go round: what's waiting counts them as they're heard, and what the song doesn't get to comes last", async () => {
  const { music } = (await start()).dawai.known(), who = peopleOf({ you: "p1", people: [{ id: "p1", name: "Anna", person: true }, { id: "a2", name: "Moss", person: false }] }, new Shapes());
  // Bars 3 and 4 go round. It's at beat 9, in bar 3, and has played 101 in all.
  const bars = [4, 3, 4, 3, 4, 3, 4, 3].map((bar, i) => ({ bar, long: 4, running: 104 + i * 4, ...(bar === 3 && { goes: true as const }) }));
  const waiting = (number: number, more: Partial<Waiting>): Waiting => ({ number, who: "a2", title: "x", tracks: [], cue: false, asked: "bar", held: false, needs: [], loading: [], ...more }), at = (running: number) => ({ lands: { at: 8, running } });
  const all = [waiting(1, { asked: "bar 33", not_while_looping: true }), waiting(2, at(104)), waiting(3, at(108)), waiting(4, at(132)), waiting(5, at(140))];
  assert.deepEqual(comingOf(all, who, music!, 9, 101, bars).map((c) => [c.id, c.bar, c.when]), [["2", 1, undefined], ["3", 2, undefined], ["4", 8, undefined], ["5", 10, undefined], ["1", 0, "bar 33, not while looping"]]);
  assert.deepEqual(comingOf(all, who, music!, 14, 106, bars).slice(0, 3).map((c) => c.bar), [0, 1, 7], "one bar on, before dawai has told the next ones");
  // Nor to what's after its end. It has no bar to be drawn at, and comes last too.
  const ends = comingOf([waiting(1, { asked: "bar 70", after_the_end: true }), waiting(2, at(104)), waiting(3, {})], who, music!, 9, 101, bars);
  assert.deepEqual(ends.map((c) => [c.id, c.bar, c.when]), [["2", 1, undefined], ["3", 0, "when it can"], ["1", 0, "bar 70, after the end marker"]]);
  const ahead = aheadOf(bars, music!, 9, 101)!;
  assert.deepEqual([ahead.into, ahead.bars.slice(0, 3).map((b) => [b.bar, !!b.goes])], [0.25, [[4, false], [3, true], [4, false]]]);
  assert.deepEqual([aheadOf(bars, music!, 14, 106)!.into, aheadOf(bars, music!, 14, 106)!.bars[0]!.bar, aheadOf(undefined, music!, 14, 106)], [0.5, 3, undefined]);
  assert.deepEqual(aheadOf([], music!, 14, 106), { into: 0.5, bars: [] }, "the song's last bar: nothing comes after it");
  // Its line on the track is in the bar it's heard in, also further on than dawai has told.
  const round = { time: music!.time, loop: { now: { from: 8, to: 16, on: true } } }, plays: Now = { playing: true, beat: () => 9, clipAt: () => 0, ahead: () => ahead };
  assert.deepEqual([0, 1, 2, 8, 9, 10, 11].map((many) => barAfter(round, plays, many)), [3, 4, 3, 3, 4, 3, 4]);
  assert.deepEqual([1, 9].map((many) => barAfter({ time: music!.time }, { ...plays, ahead: undefined }, many)), [4, 12]);
  // Somebody else's says whose it is, but not once it's off.
  const now = { from: 8, to: 16, on: true, by: "p1", switched_by: "a2" }, takes = new Set(["loop"]);
  assert.deepEqual([loopOf({ loop: { now }, takes }, who)!.now!.by?.name, loopOf({ loop: { now: { ...now, on: false } }, takes }, who)!.now!.by, loopOf({ loop: { now: { ...now, switched_by: "p1" } }, takes }, who)!.now!.by, loopOf({ loop: { now }, takes: new Set() }, who)], ["Moss", undefined, undefined, undefined]);
});

test("an agent's loop is a line in what has happened, where it belongs, and yours isn't", async () => {
  const { music } = (await start()).dawai.known(), who = peopleOf({ you: "p1", people: [{ id: "p1", name: "Anna", person: true }, { id: "a2", name: "Moss", person: false }] }, new Shapes());
  const change = (edit: number) => ({ change: { edit, after: edit - 1, who: "p1", date: 0, bar: 1, title: `change ${edit}`, lines: [], undoes: [], did: [] } }), band = { from: 8, to: 16 };
  const looped = [{ id: 4, who: "a2", on: false, after: 7, ...band }, { id: 3, who: "p1", on: true, after: 5, ...band }, { id: 2, who: "a2", on: true, after: 5, ...band, to: 12 }, { id: 1, who: "a2", on: true, after: 0, ...band }];
  assert.deepEqual(happenedOf([change(7), change(6), change(5)], who, new Map(), looped, music).map((e) => [e.text, e.edit]), [["stopped looping bars 3–4", false], ["change 7", true], ["change 6", true], ["looped bar 3", false], ["change 5", true], ["looped bars 3–4", false]]);
});

test("an agent keeps its shape, whatever order they come in and whoever is new", () => {
  const shapes = new Shapes(), one = (id: string, name: string) => ({ id, name, person: false }), you = { id: "p1", name: "You", person: true };
  const seen = (...people: typeof you[]) => Object.fromEntries([...peopleOf({ you: "p1", people }, shapes).values()].map((p) => [p.name, p.shape]));
  assert.deepEqual(seen(you, one("a1", "Juniper"), one("a2", "Marlow")), { You: 0, Juniper: 1, Marlow: 2 });
  assert.deepEqual(seen(you, one("a2", "Marlow"), one("a1", "Juniper")), { You: 0, Marlow: 2, Juniper: 1 }, "the other way round");
  assert.deepEqual(seen(one("a3", "Fern"), you, one("a2", "Marlow"), one("a1", "Juniper")), { Fern: 3, You: 0, Marlow: 2, Juniper: 1 }, "someone new in front");
  assert.deepEqual(seen(you, one("a9", "Marlow")), { You: 0, Marlow: 2 }, "the same one with a new id");
  assert.deepEqual(seen(you, one("a3", "Fern"), one("a1", "Juniper")), { You: 0, Fern: 3, Juniper: 1 }, "back again");
  assert.deepEqual([...peopleOf({ you: "p1", people: [one("a8", "Fern"), one("a3", "Fern")] }, shapes).values()].map((p) => p.shape), [4, 3], "two with one name");
});

test("the address for agents: asked for only when it's wanted, and only if dawai can say it", async () => {
  const { act, asked, pretend, said } = await start();
  assert.deepEqual(asked(), []);
  assert.deepEqual(await act.connect!(), { address: `http://127.0.0.1:7373/mcp/${pretend.key}`, key: pretend.key, instructions: INSTRUCTIONS });
  assert.deepEqual(asked(), [{ is: "address" }]);
  pretend.refusal = { wrong: "Something else is using dawai's address", fix: "Close it" };
  assert.deepEqual(await act.connect!(), { wrong: "Something else is using dawai’s address. Close it." });
  assert.deepEqual(said, [], "its panel says so");
  pretend.key = "";
  assert.equal(await act.connect!(), undefined, "without the key nobody could tell what to hide in it");
  assert.equal((await start(["edit", "play"])).act.connect, undefined);
});

test("a new key: its address, or why there's none and the old one goes on", async () => {
  const { act, asked, pretend, said } = await start(), old = pretend.key;
  pretend.refusal = { wrong: "dawai couldn't save a new one. The old one still works" };
  assert.deepEqual(await act.newKey!(), { wrong: "dawai couldn’t save a new one. The old one still works." });
  const is = await act.newKey!() as Awaited<ReturnType<NonNullable<typeof act.connect>>> & { key: string; made?: number };
  assert.ok(is.key === pretend.key && is.key !== old && is.made === pretend.made && is.made !== undefined);
  assert.deepEqual(await act.connect!(), is, "it's the one there is from now on");
  assert.deepEqual(asked(), [{ is: "new_key" }, { is: "new_key" }, { is: "address" }]);
  assert.deepEqual(said, [], "its panel says so");
  assert.equal((await start(["edit", "address"])).act.newKey, undefined);
});

test("what's asked in one song never reaches the next, also not from a key that's held since then", async () => {
  const { pretend, dawai, act, ids, said } = await start(), { track, macro } = ids;
  let held = false;
  pretend.started = pretend.run;
  pretend.breaks = 1; // dawai says that it's another song, and the connection breaks before the song is here
  pretend.restart([...pretend.song.values()]);
  const edits = () => pretend.heard.filter((m) => m.is !== "hello").length, all = (a: typeof act) => { a.mute(track); a.macro(macro, 0.5); a.play(); a.seek(4); a.back!("undo"); };
  while (!pretend.heard.some((m, i) => i && m.is === "hello")) await settled();
  all(act); // dawai has said so, and the last song is still shown
  while (!dawai.known().songs) await settled();
  all(act);
  const next = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 2, letGo: () => undefined, elsewhere: () => false, before: () => held });
  held = true;
  all(next);
  await settled();
  assert.deepEqual([edits(), said, dawai.known().songs], [0, [], 1]);
  held = false;
  next.mute(track);
  assert.equal(edits(), 1);
});

test("a hand on a level that a curve decides says nothing, and the level then says its automation is off", async () => {
  const { act, said, pretend, ids, track } = await start();
  const all = [...pretend.song.values()];
  pretend.restart([...all, { id: "v1", kind: "curve", node: ids.level, setting: "level" } as (typeof all)[number]]);
  while (track().levelBy !== "automation") await settled();
  act.level(ids.track, 0.5); act.mute(ids.track);
  for (let i = 0; i < 5; i++) await settled();
  assert.deepEqual(said, []);
  const taken = (on: boolean) => pretend.say({ is: "taken", taken: (pretend.taken = [{ set: ids.level, field: "set.level", by: "p1", back: "curve", does: "hand", on }]) });
  taken(true);
  assert.deepEqual([track().levelBy, track().levelBack], [undefined, undefined], "your hand is on it: the line has stopped, and there's no way back yet");
  taken(false);
  // What's there is what's heard, so nothing else moves it, and there's a way back.
  assert.deepEqual([track().levelBy, track().levelBack], [undefined, { id: `${ids.level} level` }]);
  pretend.say({ is: "taken", taken: (pretend.taken = []) });
  assert.deepEqual([track().levelBy, track().levelBack], ["automation", undefined]);
});

test("looping is asked for in dawai's own words, and a refusal says why", async () => {
  const { act, asked, pretend, said } = await start();
  act.loop(8, 16); act.switchLoop(false); act.switchLoop(true); act.removeLoop();
  assert.deepEqual(asked(), [{ is: "loop", from: 8, to: 16 }, { is: "loop", set: "off" }, { is: "loop", set: "on" }, { is: "loop", set: "remove" }]);
  pretend.refusal = { wrong: "Those bars are past the longest a song can be", fix: "Choose earlier ones" };
  act.loop(8, 16);
  await settled();
  assert.deepEqual(said.map((m) => m.text), ["Those bars don’t loop. Those bars are past the longest a song can be. Choose earlier ones."]);
  assert.deepEqual([act.cannot!.has("loop"), (await start(["edit"])).act.cannot!.has("loop")], [false, true]);
});

test("a Cancel that's refused names what needs it, and one that's too late says where it landed", async () => {
  const { asked, pretend, said, dawai, here } = await start(), rows = new Map<string, [string?, string[]?]>();
  const acts = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: (row, why, more) => rows.set(row, [why, more?.needs]), gesture: () => here.gesture, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const waiting = (number: number, title: string): Waiting => ({ number, who: "a2", title, tracks: [], cue: false, asked: "bar", held: false, needs: [], loading: [], lands: { at: 8, running: 0 } });
  const list = async (...all: Waiting[]) => { pretend.say({ is: "waiting", waiting: (pretend.waiting = all) }); await settled(); };
  pretend.say({ is: "people", people: [...pretend.people, { id: "a2", name: "Moss", person: false }] });
  await list(waiting(1, "added Rain"), waiting(2, "Echo on Rain"), waiting(3, "Rain to −6 dB"));
  const refuse = (causes: number[], all = causes.length) => { pretend.refusal = { wrong: "no", why: "added_to_since", causes: causes.map((number) => ({ number })), causes_in_all: all }; };
  refuse([2]);
  acts.cancel("1");
  await settled();
  assert.deepEqual(rows.get("cancel 1"), ["Not cancelled. “Echo on Rain”, by Moss, needs it.", ["2"]]);
  refuse([2, 2], 16); // one change with many things in the way is still one
  acts.cancel("1");
  await settled();
  assert.deepEqual(rows.get("cancel 1"), ["Not cancelled. “Echo on Rain”, by Moss, needs it.", ["2"]]);
  refuse([2, 3, 3], 3);
  acts.cancel("1");
  await settled();
  assert.deepEqual(rows.get("cancel 1"), ["Not cancelled. 2 later changes need it.", ["2", "3"]]);
  // It lands before dawai reads the Cancel.
  pretend.refusal = { wrong: "#1 isn't waiting any more" };
  pretend.holding = true;
  acts.cancel("1");
  await list(waiting(2, "Echo on Rain"));
  pretend.answer();
  await settled();
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.actions!.map((a) => a.name)], ["Too late to cancel “added Rain”. It landed at bar 3.", ["Undo"]]);
  pretend.holding = false;
  said.at(-1)!.actions![0]!.onPress();
  assert.deepEqual(asked().at(-1), { is: "undo", number: 1 });
});

test("a mark of the ruler: what it lands on takes its place and the notice says so, and the start is never replaced", async () => {
  const { act, asked, said, pretend, dawai } = await start(), is = (of: "signature" | "tempo", at: number) => dawai.known().music![`${of}s`].find((x) => x.at === at)!.id;
  pretend.by("a2", { make: { id: "?s", kind: "signature", at: 16, top: 7, bottom: 8 } }, { make: { id: "?t", kind: "tempo", at: 16, bpm: 140, then: "hold" } }, { make: { id: "?u", kind: "tempo", at: 32, bpm: 90, then: "hold" } });
  await settled();
  const seven = is("signature", 16), fast = is("tempo", 16), slow = is("tempo", 32);
  // It moves the lines after it, so it lands on those there'd be without it.
  assert.deepEqual([startOf(dawai.known().music!, 7), startOf(landsWithout(dawai.known().music!, seven), 7)], [23, 24]);
  await act.moveMarks([seven, fast], 0);
  await act.moveMarks([fast], 0);
  assert.deepEqual([asked(), said.map((m) => m.text)], [[], ["The signature at the start can’t be replaced. Change it in the panel instead.", "The tempo at the start can’t be replaced. Change it in the panel instead."]]);
  // dawai does the move: here the test says what comes of it.
  const move = async (ids: string[], at: number, gone: string[]) => {
    pretend.acts = { did: [...gone.map((id) => ({ gone: pretend.song.get(id as never)! })), ...ids.map((id) => ({ set: id as never, field: "at", was: 0, now: at }))] };
    await act.moveMarks(ids, at);
    await settled();
    return said.at(-1)!.text;
  };
  assert.equal(await move([slow], 16, [fast]), "90 bpm took the place of 140 bpm at bar 5.");
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "move_marks", moves: [{ id: slow, at: 16 }] }] });
  // Both at once, onto both. Bar 3 of 4/4 is beat 8.
  pretend.by("a2", { make: { id: "?s", kind: "signature", at: 8, top: 3, bottom: 4 } }, { make: { id: "?t", kind: "tempo", at: 8, bpm: 70, then: "hold" } });
  await settled();
  assert.equal(await move([seven, slow], 8, [is("signature", 8), is("tempo", 8)]), "7/8 and 90 bpm took the place of 3/4 and 70 bpm at bar 3.");
  assert.equal(said.at(-1)!.actions?.[0]?.name, "Undo");
});

test("what dawai says is taken gets a way back and a name, and the press says whose ramp it ended", async () => {
  const { pretend, act, asked, ids, said, track, dawai } = await start(), song = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes()));
  pretend.say({ is: "people", people: [{ id: "p1", name: "You", person: true }, { id: "a2", name: "Moss", person: false }] });
  // Moss's ramp on the filter is still on its way, your hand has let go of the level, Moss holds Energy, and a ramp of Moss's on
  // a setting without automation has arrived.
  const taken = (hand: boolean) => pretend.say({ is: "taken", taken: (pretend.taken = [
    { set: ids.filter, field: "set.cutoff", by: "a2", back: "curve", does: "ramp", ends: 64 },
    { set: ids.level, field: "set.level", by: "p1", back: "curve", does: "hand", on: hand },
    { set: ids.macro, field: "set.value", by: "a2", back: "curve", does: "hand", on: true },
    { set: ids.lfo, field: "set.depth", by: "a2", back: "song", does: "ramp", ends: -1 },
  ]) });
  taken(true);
  assert.equal(track().levelBack, undefined, "nothing while your own hand is on it");
  taken(false);
  assert.deepEqual(song().off, ["Bass cutoff", "Bass level", "Energy"]);
  assert.deepEqual([track().levelBack, track().nodes[1]!.settings[1]!.back, song().macros[0]!.back, track().controls[0]!.settings[0]!.back],
    [{ id: `${ids.level} level` }, { id: `${ids.filter} cutoff`, since: "Moss’s fade" }, { id: `${ids.macro} value` }, { id: `${ids.lfo} depth`, held: track().controls[0]!.settings[0]!.text }]);
  pretend.say({ is: "taken", taken: pretend.taken.map((t) => (t.set === ids.macro ? { ...t, does: "hand" as const, on: false } : t)) });
  assert.deepEqual(song().macros[0]!.back, { id: `${ids.macro} value`, since: "Moss turned it" }, "once Moss has let go");
  taken(false);
  act.allBack();
  await settled();
  assert.deepEqual(asked().at(-1), { is: "give_back", all: true });
  assert.equal(said.at(-1)?.text, "Automation is back on. Moss’s fade on Bass cutoff ended. Moss has hold of Energy, so its automation is still off.");
  assert.deepEqual([song().off, track().levelBack, track().controls[0]!.settings[0]!.back?.id], [["Energy"], undefined, `${ids.lfo} depth`]);
  // One setting: a ramp that had arrived isn't ended by it, so there's nothing to say.
  const before = said.length;
  act.giveBack!(`${ids.lfo} depth`);
  await settled();
  assert.deepEqual([asked().at(-1), said.length, track().controls[0]!.settings[0]!.back], [{ is: "give_back", set: ids.lfo, field: "set.depth" }, before, undefined]);
  pretend.refusal = { wrong: "That setting isn't there, or a hand is on it" };
  act.giveBack!(`${ids.macro} value`);
  await settled();
  assert.equal(said.at(-1)?.text, "Moss has hold of Energy, so its automation is still off.");
  // One without automation says what it is that wasn't put back.
  taken(false);
  pretend.taken = [{ set: ids.lfo, field: "set.depth", by: "a2", back: "song", does: "ramp", ends: -1 }];
  pretend.say({ is: "taken", taken: pretend.taken });
  pretend.refusal = { wrong: "That setting isn't there, or a hand is on it" };
  act.giveBack!(`${ids.lfo} depth`);
  await settled();
  assert.match(said.at(-1)!.text, /^“.+ depth” wasn’t put back\. That setting isn’t there, or a hand is on it\.$/);
});

test("turning one setting back on says that it stopped somebody else's own player, and nothing of one that goes on", async () => {
  const { pretend, act, ids, said } = await start();
  pretend.say({ is: "people", people: [{ id: "p1", name: "You", person: true }, { id: "a2", name: "Pico", person: false }] });
  const player = (id: string, more: { on: string; setting?: string }) => ({ make: { id, kind: "player" as const, name: id.slice(1), code: "", seed: 1, by: "a2", ...more } });
  pretend.by("a2", player("?own", { on: ids.filter, setting: "cutoff" }) as never, player("?song", { on: "song" }) as never, player("?other", { on: ids.filter, setting: "kind" }) as never);
  await settled();
  const id = (name: string) => [...pretend.song.values()].find((r) => r.kind === "player" && r.name === name)!.id;
  const press = async (name: string, by = "a2") => {
    pretend.say({ is: "taken", taken: (pretend.taken = [{ set: ids.filter, field: "set.cutoff", by, back: "curve", does: "player", player: id(name) }]) });
    const before = said.length;
    act.giveBack!(`${ids.filter} cutoff`);
    await settled();
    return said.slice(before).map((m) => m.text);
  };
  assert.deepEqual(await press("song"), []);
  assert.deepEqual(await press("other"), []);
  assert.deepEqual(await press("own", "p1"), []);
  assert.deepEqual(await press("own"), [`Automation is back on. Pico’s player on ${"Bass cutoff"} stopped.`]);
});

test("turning automation back on is a line in What's happened, whoever did it, with what ended by the names it had", async () => {
  const { pretend, act, said, ids, dawai } = await start(), lines = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).happened.map((e) => [e.who.name, e.text, e.edit]);
  pretend.say({ is: "people", people: (pretend.people = [{ id: "p1", name: "You", person: true }, { id: "a2", name: "Moss", person: false }]) });
  pretend.by("a2", { set: ids.track as never, field: "colour", now: 7 });
  const first = lines();
  pretend.turnsOn({ by: "a2", track: ids.track as never, ended: [{ set: ids.filter, field: "set.cutoff", by: "p1", was: "ramp" }], left: [{ set: ids.level, field: "set.level", by: "p1" }] });
  const theirs = ["Moss", "re-enabled automation for Bass. Your fade on Bass cutoff ended. You had hold of Bass level, so its automation stayed off.", false];
  assert.deepEqual(lines(), [theirs, ...first]);
  assert.equal(said.length, 0, "only the one who pressed gets a notice");
  // Another change is above it, and a new name for the track changes nothing in the line.
  pretend.by("a2", { set: ids.track as never, field: "name", now: "Low" });
  assert.deepEqual(lines().slice(1), [theirs, ...first]);
  pretend.say({ is: "taken", taken: (pretend.taken = [{ set: ids.filter, field: "set.cutoff", by: "a2", back: "curve", does: "ramp", ends: 64 }]) });
  act.allBack!();
  await settled();
  assert.deepEqual(lines()[0], ["You", "re-enabled automation. Moss’s fade on Low cutoff ended.", false]);
  // They're there again when the window comes back, by the same names.
  const all = lines().filter(([, , edit]) => !edit);
  pretend.cut();
  while (dawai.known().state !== "on") await settled();
  assert.deepEqual(lines().filter(([, , edit]) => !edit), all);
  // A window that comes later doesn't know what a setting was called that's gone since, nor a track.
  pretend.by("a2", { remove: ids.filter }, { remove: ids.level }, { remove: ids.track as never });
  const later = new Dawai(pretend.connect);
  while (later.known().state !== "on") await settled();
  const texts = songOf(later.known(), [], new Map(), peopleOf(later.known(), new Shapes())).happened.map((e) => e.text);
  assert.deepEqual(texts, ["re-enabled automation. Moss’s fade on a setting ended.", "re-enabled automation for a track. Your fade on a setting ended. You had hold of a setting, so its automation stayed off."]);
});

test("an agent saving a rack is a line in History, after the change before it, and it's there when the window comes back", async () => {
  const { pretend, ids, dawai } = await start(), lines = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).happened.map((e) => [e.who.name, e.text, e.edit]);
  pretend.say({ is: "people", people: (pretend.people = [{ id: "p1", name: "You", person: true }, { id: "a2", name: "Moss", person: false }]) });
  pretend.by("a2", { set: ids.track as never, field: "colour", now: 7 });
  const before = lines();
  pretend.savesRack("a2", "Growl 2", "An old name");
  const saved = ["Moss", "saved the rack Growl 2 to the browser", false];
  await settled();
  assert.deepEqual(lines(), [saved, ...before]);
  pretend.by("a2", { set: ids.track as never, field: "name", now: "Low" });
  pretend.savesRack("a9", "Dust", "Fern"); // not among the people any more
  await settled();
  const all = lines(), gone = ["Fern", "saved the rack Dust to the browser", false];
  assert.deepEqual([all[0], ...all.slice(2)], [gone, saved, ...before]);
  pretend.cut();
  while (dawai.known().state !== "on") await settled();
  assert.deepEqual(lines(), all);
});

test("two compressors on one track listen to different things, and changing one leaves the other", async () => {
  const w = new Writing(), kick = w.track("Kick", 1), snare = w.track("Snare", 2), bass = w.track("Bass", 3), one = w.node(bass.track, "compressor"), two = w.node(bass.track, "compressor");
  w.cable(one, two); w.cable(two, bass.mute); w.cable(kick.track, one, "trigger", { tap: "after" }); w.cable(snare.track, two, "trigger", { tap: "raw" });
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [], act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const hears = () => dawai.known().music!.tracks[2]!.nodes.map((n) => [n.hears!.from, n.hears!.tap]);
  assert.deepEqual(hears(), [[[kick.track], "after"], [[snare.track], "raw"]]);
  assert.equal(await act.listen(one, snare.track), undefined);
  assert.deepEqual(hears(), [[[snare.track], "after"], [[snare.track], "raw"]], "it keeps the tap it had");
  assert.equal(pretend.changes.length, 1, "one change, so one undo");
  const into = () => [...pretend.song.values()].filter((x) => x.kind === "cable" && x.into === "trigger").map((x) => x.id), [cable] = into();
  const steps = () => { const last = pretend.heard.at(-1)!; return last.is === "edit" ? last.steps : last; };
  assert.deepEqual(steps(), [{ set: cable, field: "from", now: snare.track }, { set: cable, field: "tap", now: "after" }], "the cable that's there stays");
  await act.listen(one, snare.track);
  assert.deepEqual(steps(), [{ set: cable, field: "from", now: snare.track }, { set: cable, field: "tap", now: "after" }], "the same is sent too: an agent's change to it can be waiting");
  await act.listen(one, two); // a box has no such places
  assert.deepEqual([steps(), into()[0]], [[{ set: cable, field: "from", now: two }, { set: cable, field: "tap" }], cable]);
  await act.listen(one, snare.track, "after");
  await act.listen(two);
  assert.deepEqual(hears(), [[[snare.track], "after"], [[], undefined]]);
  pretend.refusal = { wrong: "That goes round in a circle: Bass > Kick > Bass" };
  assert.equal(await act.listen(two, kick.track), "That goes round in a circle: Bass > Kick > Bass.");
  assert.deepEqual([hears()[1], said], [[[], undefined], []]);
});

test("a ramp is asked for in the setting's own unit, and what can't be one says why", async () => {
  const { act, asked, ids, pretend } = await start(), macro = act.rampOf!({ box: ids.macro, setting: "value" })!, cutoff = act.rampOf!({ box: ids.filter, setting: "cutoff" })!;
  assert.deepEqual([macro.name, macro.percent, cutoff.name, cutoff.percent], ["Energy", true, "Bass cutoff", undefined]);
  assert.equal(act.rampOf!({ box: ids.filter, setting: "kind" }), undefined, "a choice has nothing between two values");
  assert.deepEqual(await act.ramp!(macro.id, "140", "4"), { field: "to", refused: "Use 0 to 100." });
  assert.deepEqual(await act.ramp!(macro.id, "90", "2.5"), { field: "over", refused: "Use whole bars, 1 or more." });
  assert.deepEqual(await act.ramp!(macro.id, "90", "0"), { field: "over", refused: "Use whole bars, 1 or more." });
  assert.equal((await act.ramp!(macro.id, macro.text, "4") as { refused: string }).refused, `Energy is already at ${macro.text}.`);
  assert.deepEqual(asked(), []);
  assert.equal(await act.ramp!(macro.id, "90 %", "4 bars"), undefined);
  assert.equal(await act.ramp!(cutoff.id, "2 kHz", "1"), undefined);
  assert.deepEqual(asked(), [{ is: "ramp", set: ids.macro, field: "set.value", to: 90, bars: 4 }, { is: "ramp", set: ids.filter, field: "set.cutoff", to: 2000, bars: 1 }]);
  pretend.say({ is: "moved", moved: [{ set: ids.filter, field: "set.cutoff", now: 500, by: "a2", does: "hand", on: true, back: "song" }] });
  assert.deepEqual(await act.ramp!(cutoff.id, "3 kHz", "1"), { field: "to", refused: "Moss has hold of Bass cutoff. Try again when they let go." });
});

test("a ramp under way is in Upcoming changes with the bars left, and Stop ends that one", async () => {
  const { act, asked, ids, dawai } = await start(), who = peopleOf(dawai.known(), new Shapes()), music = dawai.known().music!;
  const taken = [{ set: ids.macro, field: "set.value", by: "a2", back: "song" as const, does: "ramp" as const, ends: 16 }, { set: ids.filter, field: "set.cutoff", by: "a2", back: "song" as const, does: "ramp" as const, ends: 0 }];
  const rows = rampsOf(dawai, { taken, tempoTaken: { by: "a2", does: "ramp", to: 96, ends: 8 } }, who, music, 0, 0, []);
  assert.deepEqual(rows.map((c) => [c.text, c.who.name, c.bar, c.long]), [["Fade on Energy", "Moss", 0, 4], ["Tempo to 96", "Moss", 0, 2]], "one that has arrived isn't there");
  const onTrack = rampsOf(dawai, { taken: [{ ...taken[1]!, ends: 16 }] }, who, music, 0, 0, []);
  assert.deepEqual([...rows, ...onTrack].map((c) => [c.about, c.track]), [[undefined, undefined], [undefined, undefined], [[ids.track], undefined]], "a row names its track, and marks no lane");
  act.cancel(rows[0]!.id);
  act.cancel(rows[1]!.id);
  act.cancel("7");
  assert.deepEqual(asked(), [{ is: "stop_ramp", set: ids.macro, field: "set.value" }, { is: "stop_ramp", tempo: true }, { is: "cancel", number: 7 }]);
});

test("each line names its track as it's called now, one that's gone by what it was called, and several by how many", async () => {
  const { pretend, ids, dawai } = await start(), moss = { id: "a2", name: "Moss", person: false };
  const rows = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).happened;
  pretend.say({ is: "people", people: (pretend.people = [{ id: "p1", name: "You", person: true }, moss]) });
  pretend.about = [ids.track];
  pretend.by("a2", { set: ids.filter as never, field: "set.cutoff", now: 900 });
  assert.deepEqual([rows()[0]!.on, rows()[0]!.show], [{ name: "Bass", colour: 2 }, { track: ids.track }]);
  pretend.by("a2", { set: ids.track as never, field: "name", now: "Low" });
  assert.deepEqual(rows().map((r) => r.on?.name), ["Low", "Low"]);
  pretend.about = [ids.track, "main" as never];
  pretend.by("a2", { set: ids.track as never, field: "colour", now: 3 });
  assert.deepEqual([rows()[0]!.on, rows()[0]!.show], [{ name: "2 tracks", all: "Low, Master" }, undefined]);
  pretend.about = [ids.track];
  pretend.by("a2", { remove: ids.track as never });
  assert.deepEqual(rows().map((r) => [r.on?.name, r.on?.colour, r.show]), [["Low", undefined, undefined], ["2 tracks", undefined, undefined], ["Low", undefined, undefined], ["Low", undefined, undefined]]);

  // A window that comes later is told what it was called.
  const change = { edit: 90, who: "a2", date: 0, bar: 3, title: "added 3 notes", called: "a reply", lines: ["Dust/Rain: 0 notes → 3"], undoes: [] };
  pretend.happened = [{ change, tracks: ["t999"] }];
  pretend.gone = { t999: "Dust" };
  const later = new Dawai(pretend.connect);
  while (later.known().state !== "on") await settled();
  const [line] = songOf(later.known(), [], new Map(), peopleOf(later.known(), new Shapes())).happened;
  assert.deepEqual([line!.on, line!.lines, line!.show], [{ name: "Dust" }, ["added 3 notes", "Dust/Rain: 0 notes → 3"], undefined]);
});

test("a line goes to its clip if that's on the timeline, to its track if not, and nowhere once it's gone. A group's has no lines", async () => {
  const track = { id: "t1", name: "Bass", colour: 1, placed: [{ clip: { id: "c1" } }], clips: [{ id: "c2" }] }, music = { tracks: [track] } as never;
  const at = (clips?: string[], tracks = ["t1"]) => placeOf({ tracks, clips } as never, music);
  assert.deepEqual([at(), at(["c1"]), at(["c2"]), at(["c2", "c1"]), at(["c9"]), at(["c1"], ["t1", "t2"]), at(["c1"], ["t9"]), at([], [])], [{ track: "t1" }, { track: "t1", clip: "c1" }, { track: "t1" }, { track: "t1", clip: "c1" }, undefined, undefined, undefined, undefined]);
  const change = { edit: 5, who: "a2", date: 0, bar: 1, title: "moved 1 note", lines: ["Bass/A: 1 note moved"], undoes: [] };
  const lines = (group?: { first: number }, together?: string) => happenedOf([{ change: { ...change, group }, together }], new Map(), new Map())[0]!.lines;
  assert.deepEqual([lines(), lines({ first: 5 }), lines({ first: 4 }), lines({ first: 4 }, "moved 3 notes")], [["Bass/A: 1 note moved"], ["Bass/A: 1 note moved"], undefined, undefined]);
  // Under a group's or a player's own words stands dawai's title, unless a line begins with it.
  const under = (lines: string[]) => happenedOf([{ change: { ...change, title: "added a clip", called: "a reply", lines } }], new Map(), new Map())[0]!.lines;
  assert.deepEqual([under(["added a clip to Bass, with 2 notes"]), under(["Bass: a clip"])], [["added a clip to Bass, with 2 notes"], ["added a clip", "Bass: a clip"]]);
  assert.deepEqual(clipsIn([{ set: "x1" as never, field: "at" }, { made: { id: "c2", kind: "clip", in: "t1" } as never }, { set: "n1" as never, field: "set.cutoff" }], (id) => ({ x1: { kind: "note", in: "c1" }, c1: { kind: "clip" }, n1: { kind: "node", in: "t1" } } as Record<string, { kind: string; in?: string }>)[id]), ["c1", "c2"]);
});

const CHANGED = (number: number) => ({ wrong: `Change ${number} has changed it since`, fix: `Undo change ${number} first`, why: "changed_since" as const });

test("a refused undo says why without dawai's numbers, and has one way to each change in the way", async () => {
  const w = new Writing(), bass = w.track("Bass", 1), filter = w.node(bass.track, "filter"), answer = w.clip(bass.track, "Answer", { at: 0, for: 16 });
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [], refused = new Map<string, unknown>(), group = { gesture: 1 };
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: (row, why, more) => (why ? refused.set(row, [why, more?.ways]) : refused.delete(row)), gesture: () => group.gesture, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const newest = () => dawai.known().happened[0]!.change.edit;
  // Mine, then two of an agent's. Then two of mine that are one group: the older of them has no line of its own.
  act.mute(bass.track); await settled();
  const mine = newest();
  pretend.by("a2", { set: filter, field: "set.cutoff", now: 400 }); const first = newest();
  pretend.by("a2", { set: answer.clip, field: "name", now: "Reply" }); const second = newest();
  void dawai.edit([{ set: filter, field: "set.cutoff", now: 500 }], "g"); await settled();
  const older = newest();
  void dawai.edit([{ set: filter, field: "set.cutoff", now: 600 }], "g"); await settled();
  const group2 = newest();
  const undo = async (refusal: NonNullable<Pretend["refusal"]>) => {
    pretend.refusal = refusal;
    act.undo(String(mine));
    await settled();
    return refused.get(`undo ${mine}`);
  };
  const cause = (number: number, name: string, who = "a2") => ({ id: filter, name, number, who });

  assert.deepEqual(await undo({ ...CHANGED(first), causes: [cause(first, "Bass Cutoff")] }),
    [`Not undone. Change ${first} has changed it since. Undo that first.`, [{ text: "Bass Cutoff, by Moss", line: String(first) }]]);
  // Several with one number are one, and each number has its own.
  assert.deepEqual(await undo({ ...CHANGED(second), causes: [cause(second, "\"Reply\" on Bass"), cause(second, "Bass Cutoff"), cause(first, "Bass Cutoff")] }),
    [`Not undone. Change ${second} has changed it since. Undo that first.`, [{ text: "\"Reply\" on Bass, by Moss", line: String(second) }, { text: "Bass Cutoff, by Moss", line: String(first) }]]);
  assert.deepEqual(await undo({ ...CHANGED(older), causes: [cause(older, "Bass Cutoff", "p1")] }),
    [`Not undone. Change ${older} has changed it since. Undo that first.`, [{ text: "Bass Cutoff, by you", line: String(group2) }]]);
  // Something in the song and no change: a clip, or else its track. And what's gone has no way.
  assert.deepEqual(await undo({ wrong: "There's a clip there", fix: "Move it", why: "in_the_way", causes: [{ id: answer.clip, name: "Answer", who: "a2" }, { id: filter, name: "Bass Filter" }, { id: "c999", name: "Gone" }] }),
    ["Not undone. There’s a clip there. Move it.", [{ text: "Answer, by Moss", at: { track: bass.track, clip: answer.clip } }, { text: "Bass Filter", at: { track: bass.track } }]]);
  assert.deepEqual(await undo({ ...CHANGED(5000), causes: [cause(5000, "Bass Cutoff")] }), ["Not undone. Change 5000 has changed it since.", []]);
  assert.deepEqual(await undo({ wrong: "Change 1 is too old to undo", fix: "Change it back by hand", why: "not_there" }),
    ["Not undone. Change 1 is too old to undo. Change it back by hand.", []]);

  // Already undone is no change to undo first.
  assert.deepEqual(await undo({ ...CHANGED(first), why: "already_undone", causes: [cause(first, "Bass Cutoff")] }),
    [`Not undone. Change ${first} has changed it since.`, [{ text: "Bass Cutoff, by Moss", line: String(first) }]]);

  // A notice has room for one: the first.
  pretend.refusal = { ...CHANGED(second), causes: [cause(second, "Reply"), cause(first, "Bass Cutoff")] };
  act.back!("undo");
  await settled();
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.way], [`Not undone: changed 1 thing. Change ${second} has changed it since. In History, undo that first, then this one.`, { text: "Reply, by Moss", line: String(second) }]);
});

test("Cmd Z says what it undid, and after a refusal tries the change before, until the person does something new", async () => {
  const w = new Writing(), bass = w.track("Bass", 1), filter = w.node(bass.track, "filter");
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const newest = () => dawai.known().happened[0]!.change.edit;
  const cutoff = async (now: number) => { void dawai.edit([{ set: filter, field: "set.cutoff", now }]); await settled(); return newest(); };
  const press = async (which: "undo" | "redo", refusal?: Pretend["refusal"]) => {
    pretend.refusal = refusal;
    act.back!(which);
    await settled();
    const last = pretend.heard.at(-1)! as { is: string; number?: number };
    return [last.is === "undo" ? last.number : undefined, said.at(-1)!.text];
  };
  await press("undo");
  assert.deepEqual([said.map((m) => m.text), pretend.heard.some((m) => m.is === "undo")], [["There’s nothing of yours to undo."], false]);

  const first = await cutoff(400), second = await cutoff(500), third = await cutoff(600);
  const no = (before?: number) => ({ ...CHANGED(9), ...(before && { before }) });
  const REFUSED = "Not undone: changed 1 thing. Change 9 has changed it since. Undo change 9 first.";
  assert.deepEqual(await press("undo", no(second)), [third, REFUSED]);
  assert.deepEqual(await press("undo", no(first)), [second, REFUSED]);
  pretend.by("a2", { set: "song" as never, field: "name", now: "Rain" }); // an agent's change is nothing of the person's
  assert.deepEqual(await press("undo"), [first, "Undone: changed 1 thing."]);
  // Something of theirs was undone, so it starts at the newest again. Shift Cmd Z brings back only what was undone.
  const redo = pretend.next.redo;
  assert.deepEqual(await press("redo"), [redo, "Redone: changed 1 thing."]);
  const again = pretend.next.undo;
  assert.deepEqual(await press("undo", no(second)), [again, REFUSED]);
  const fourth = await cutoff(700);
  assert.deepEqual(await press("undo", no()), [fourth, REFUSED]);
  assert.deepEqual(await press("undo"), [fourth, "Undone: changed 1 thing."], "none before it, so it's tried again");
  await cutoff(800);
  await press("redo");
  assert.equal(said.at(-1)!.text, "There’s nothing of yours to redo.");
  // They go by themselves, and each has its own time.
  assert.deepEqual([said.some((m) => m.stays), new Set(said.map((m) => m.id)).size], [false, said.length]);

  // A refused redo says to redo it, since that's what its line's button says.
  await press("undo");
  const undid = dawai.known().last!.edit, way = (c: Pretend["refusal"]) => ({ ...c!, causes: [{ id: filter, name: "Cutoff", number: newest(), who: "a2" }] });
  pretend.by("a2", { set: filter, field: "set.cutoff", now: 850 });
  pretend.say({ is: "next", next: (pretend.next = { redo: undid }) });
  assert.deepEqual(await press("redo", way(no())), [undid, "Not redone: changed 1 thing. Change 9 has changed it since. In History, undo that first, then redo this one."]);

  // The undo of somebody else's change is a step too.
  pretend.by("a2", { set: filter, field: "set.cutoff", now: 900 });
  act.undo(String(newest())); await settled();
  const undone = dawai.known().last!.edit, next = (now: Pretend["next"]) => pretend.say({ is: "next", next: (pretend.next = now) }); // as dawai counts it, and the stand-in doesn't
  next({ undo: undone });
  assert.deepEqual(await press("undo", no()), [undone, REFUSED.replace("undone: changed", "brought back: Moss changed")]);
  assert.deepEqual(await press("undo"), [undone, "Brought back: Moss changed 1 thing."]);
  const back = dawai.known().last!.edit;
  next({ redo: back });
  assert.deepEqual(await press("redo"), [back, "Undone: Moss changed 1 thing."]);
});

test("a notice's own Undo that's refused says so without quote marks", async () => {
  const w = new Writing(), bass = w.track("Bass", 1), said: Said[] = [], pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const say = (m: Said) => void said.push(m), notice = noticing(dawai, (is, more) => dawai.ask(is, more), telling(say, dawai), { say });
  pretend.by("a2", { set: bass.track, field: "name", now: "Low" });
  for (const [name, says] of [[undefined, "That change wasn’t undone."], ["Low", "“Low” wasn’t undone."]] as const) {
    notice("x", "Done.", dawai.known().happened[0]!.change.edit, { name });
    pretend.refusal = { wrong: "It's too old" };
    said.at(-1)!.actions![0]!.onPress();
    await settled();
    assert.equal(said.at(-1)!.text, `${says} It’s too old.`);
  }
  // With a later change in the way, it says what to do, and doesn't name its number.
  const later = dawai.known().happened[0]!.change.edit;
  notice("x", "Done.", later, { name: "Low" });
  pretend.refusal = { wrong: "Moss has changed it since", fix: `Undo change ${later} first`, why: "changed_since", causes: [{ id: bass.track, name: "Low", number: later, who: "a2" }] };
  said.at(-1)!.actions![0]!.onPress();
  await settled();
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.way], ["“Low” wasn’t undone. Moss has changed it since. In History, undo that first, then this one.", { text: "Low, by Moss", line: String(later) }]);
});

test("“Save as” says where you are now and what couldn't come along, and stopped it leaves the song as it was", async () => {
  const { act, asked, said, pretend, dawai } = await start(), name = dawai.known().music!.name;
  assert.equal(await act.saveAs!("Dusk"), undefined);
  assert.deepEqual([asked().at(-1), said.at(-1)!.text, said.at(-1)!.stays], [{ is: "save_as", name: "Dusk" }, `You’re in “Dusk” now. “${name}” is as it was.`, undefined]);
  pretend.leftOut = ["rain.wav", "Snare", "Kick"];
  await act.saveAs!("Dawn", { save_in: 1 });
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.stays], ["Saved as “Dawn”. Couldn’t be brought along: rain.wav, Snare and Kick.", true]);
  assert.deepEqual(await act.saveAs!("Night bus"), { wrong: "There’s already a song called “Night bus”.", field: true });
  pretend.copying = 0.2;
  const going = act.saveAs!("Later"), told = said.length;
  await settled();
  act.stopSaveAs!();
  assert.deepEqual([await going, dawai.known().music!.name, dawai.known().savingAs, said.length], [{ wrong: "Stopped." }, "Dawn", undefined, told]);
});
