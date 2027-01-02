// The connection: requests and answers in every order, breaks, the whole song again, and where the song is.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai, type Clock, type Outcome } from "./dawai.ts";
import { example } from "./examples.ts";
import { NODES, NOTE_TOOLS, large } from "./songs.ts";
import type { Ask, Asks, Changed, Fault, FromDawai, Playing, Step, Whole, WindowHello } from "./messages.ts";
import type { Edit, Id } from "./records.ts";
import { Pretend } from "./pretend.ts";
import { removedBy } from "./who.ts";
import { comingOf } from "./now.ts";

/** Everything that's to happen without time going by. */
const settled = () => new Promise<void>((r) => setImmediate(r));

class Time implements Clock {
  #now = 1000;
  #all = new Set<{ at: number; run: () => void }>();
  now = () => this.#now;
  later = (run: () => void, after: number) => { const t = { at: this.#now + after, run }; this.#all.add(t); return () => { this.#all.delete(t); }; };
  async pass(ms: number) {
    const end = this.#now + ms;
    for (;;) {
      const next = [...this.#all].filter((t) => t.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      this.#all.delete(next);
      this.#now = Math.max(this.#now, next.at);
      next.run();
      await settled();
    }
    this.#now = end;
  }
}

const SONG = example<Whole>("dawai-whole").song;
async function start(set: Partial<Pretend> = {}, song = SONG) {
  const pretend = Object.assign(new Pretend(song, NODES), set), time = new Time(), dawai = new Dawai(pretend.connect, time);
  await settled();
  const pitch = () => dawai.song.is("x33", "note")?.pitch, shown = () => dawai.known().music!.tracks[0]!.clips[0]!.notes.map((n) => n.pitch);
  const asks = () => pretend.heard.filter((m): m is Ask => m.is !== "hello"), turns = () => asks().map((a) => (a.is === "edit" ? (a.steps[0] as { now?: unknown }).now : a.is));
  return { pretend, time, dawai, pitch, shown, asks, turns, state: () => dawai.known().state };
}
const set = (now: number): Step[] => [{ set: "x33", field: "pitch", now }];
/** What has become of it so far. */
const outcome = async (p: Promise<Outcome>) => { let is: string = "waiting"; void p.then((o) => { is = o.is; }); await settled(); return is; };

test("it says hello, takes the song, and then each change", async () => {
  const { pretend, dawai, shown, state } = await start();
  assert.deepEqual([pretend.heard, pretend.again], [[{ is: "hello", version: 1, secret: "secret" }], [{ is: "hello", version: 1, secret: "secret", window: "w1" }]]);
  assert.deepEqual([state(), shown(), dawai.known().you], ["on", [44], "p1"]);
  pretend.by("a2", ...set(50));
  assert.deepEqual(shown(), [50]);
  assert.deepEqual(dawai.known().happened.map((h) => h.change.who), ["a2"]);
});

test("every example dawai can say is taken in", async () => {
  const { pretend, dawai } = await start(), known = () => dawai.known();
  pretend.say(...["people", "waiting", "saving", "next", "answer", "refused", "nodes", "whole", "change", "change-drag", "change-undo", "playback", "loop", "play_marker", "bars"].map((f) => example<FromDawai>(`dawai-${f}`)));
  assert.deepEqual([known().people.length, known().playback.turn, known().next, known().music!.tracks[0]!.placed.length], [2, 4, { undo: 409 }, 2]);
  assert.deepEqual([known().loop?.now?.from, known().loop?.waiting?.number, known().bars!.map((b) => b.bar)], [64, 415, [20, 17]]);
  assert.deepEqual(known().playMarker, { at: 64 });
  assert.deepEqual(known().happened.map((h) => [h.change.edit, h.undone?.by]), [[415, 416], [414, undefined]], "an undo marks what it undid");
  const was = known();
  pretend.say({ is: "something new" } as unknown as FromDawai);
  assert.equal(known(), was, "what it doesn't know, it leaves alone");
});

test("which samples can't be heard is known as dawai says it", async () => {
  const { pretend, dawai } = await start(), said = example<Extract<FromDawai, { is: "not_loaded" }>>("dawai-not_loaded");
  assert.deepEqual(dawai.known().notLoaded, [], "also from a dawai that doesn't say it");
  pretend.say(said);
  assert.deepEqual(dawai.known().notLoaded, said.not_loaded);
  pretend.say({ is: "not_loaded", not_loaded: [] });
  assert.deepEqual(dawai.known().notLoaded, []);
});

test("which player gives a track its notes is known until the song is gone, and a player that moves a setting is named", async () => {
  const { pretend, dawai } = await start(), given = example<Extract<FromDawai, { is: "given" }>>("dawai-given"), n = SONG.find((x) => x.kind === "node" && x.is === "filter")!.id as Id;
  assert.deepEqual(dawai.known().given, [], "also from a dawai that doesn't say it");
  pretend.say(given);
  assert.deepEqual(dawai.known().given, given.given);
  const player = { does: "player", player: "y71", by: "a2" } as const;
  pretend.place(9, 9, undefined, {}, { [n]: { cutoff: 812.3 } }, { [n]: { cutoff: player } });
  assert.deepEqual(dawai.mover(n, "cutoff"), player);
  const cutoff = dawai.known().music!.tracks.flatMap((t) => t.nodes).flatMap((b) => b.settings).find((x) => x.at?.() !== undefined)!;
  assert.deepEqual(cutoff.mover!(), { does: "player", on: true, by: "a2" });
  pretend.place(9, 9, undefined, {}, { [n]: { cutoff: 812.3 } }, { [n]: { cutoff: { does: "curve" } } });
  assert.deepEqual(cutoff.mover!(), { does: "curve", on: true });
});

test("the note tools are dawai's own list, whatever is in it", async () => {
  const more = { id: "new_one", name: "New one", about: "", pitch: false, settings: [] }, { dawai } = await start({ noteTools: [...NOTE_TOOLS, more] });
  assert.deepEqual(dawai.known().noteTools, [...NOTE_TOOLS, more]);
});

test("shown at once, once, and the answer changes nothing that's drawn", async () => {
  const { pretend, dawai, shown } = await start({ holding: true }), done = dawai.edit(set(60)), music = dawai.known().music;
  assert.deepEqual([shown(), await outcome(done)], [[60], "waiting"]);
  pretend.answer();
  assert.equal(await outcome(done), "done");
  assert.equal(dawai.known().music, music);
});

test("refused, it goes back, and says why", async () => {
  const { pretend, dawai, shown } = await start({ holding: true }), done = dawai.edit(set(60));
  pretend.by("a2", { set: "x33", field: "vel", now: 3 });
  pretend.refusal = { wrong: "No", fix: "Don't" };
  pretend.answer();
  assert.deepEqual(shown(), [44]);
  assert.equal(dawai.song.is("x33", "note")!.vel, 3, "what someone else did meanwhile stays");
  assert.deepEqual(await done, { is: "refused", along: 0, why: { is: "refused", ask: 1, wrong: "No", fix: "Don't" } });
});

test("an answer in the wrong order, twice, or to nothing doesn't break it", async () => {
  const { pretend, dawai, shown } = await start({ holding: true }), done = dawai.edit(set(60));
  pretend.say({ is: "answer", ask: 1 }, { is: "answer", ask: 1 }, { is: "refused", ask: 77, wrong: "No" }); // before the change that it's for
  assert.deepEqual([shown(), await outcome(done)], [[44], "done"]);
  pretend.answer(); // and its change says it again
  assert.deepEqual(shown(), [60]);
});

test("a drag sends its newest value, once the last one is answered", async () => {
  const { pretend, dawai, turns, asks, shown } = await start({ holding: true });
  const all = [50, 51, 52, 53].map((p) => dawai.edit(set(p), "drag 1"));
  assert.deepEqual([turns(), shown()], [[50], [53]]);
  pretend.answer();
  assert.deepEqual([turns(), shown()], [[50, 53], [53]]);
  pretend.answer();
  assert.deepEqual(await Promise.all(all.map(outcome)), ["done", "done", "done", "done"]);
  assert.ok(asks().every((a) => a.is === "edit" && a.group === "drag 1"));
  assert.deepEqual(asks().map((a) => a.ask), [1, 2]);
});

/** A hand on a filter, until it lets go. */
function hand() {
  let off!: (how?: "back") => void;
  const until = new Promise<"back" | undefined>((r) => { off = r; });
  return { until, off };
}
const FILTER = SONG.find((x) => x.kind === "node" && x.is === "filter")!.id as Id;
const cutoff = (now: number) => ({ set: FILTER, field: "set.cutoff", now });
const shownAt = (dawai: Dawai) => dawai.song.is(FILTER, "node")?.set?.cutoff;

test("a hand on a knob is heard while it moves, and is one edit once it lets go", async () => {
  const { pretend, dawai, asks } = await start(), { until, off } = hand(), was = pretend.number;
  const all = [500, 600, 700].map((x) => dawai.turn([cutoff(x)], "turn 1", until));
  assert.deepEqual([asks().map((a) => a.is), pretend.number, shownAt(dawai)], [["turn", "turn", "turn"], was, 700]);
  off();
  assert.deepEqual(await Promise.all(all.map(outcome)), ["done", "done", "done"]);
  assert.deepEqual([asks().at(-1), pretend.number, shownAt(dawai)], [{ is: "let_go", ask: 4, group: "turn 1", all: [cutoff(700)] }, was + 1, 700]);
});

test("a hand that gives up leaves the knob as it was, and no edit", async () => {
  const { pretend, dawai } = await start(), { until, off } = hand(), was = [pretend.number, shownAt(dawai)];
  const done = dawai.turn([cutoff(700)], "turn 1", until);
  off("back");
  assert.deepEqual([await outcome(done), pretend.number, shownAt(dawai)], ["done", ...was]);
});

test("one hand moves several, all of them in each request, and lets go of them in one", async () => {
  const { pretend, dawai, asks } = await start({ holding: true }), { until, off } = hand(), was = pretend.number;
  const both = (x: number) => [cutoff(x), { set: FILTER, field: "set.reso", now: x / 100 }], at = () => { const { cutoff: c, reso } = dawai.song.is(FILTER, "node")!.set!; return [c, reso]; };
  const all = [500, 600, 700].map((x) => dawai.turn(both(x), "turn 1", until));
  assert.deepEqual([asks(), at()], [[{ is: "turn", ask: 1, group: "turn 1", all: both(500) }], [700, 7]]);
  pretend.answer();
  off();
  await until;
  while (pretend.unanswered) { pretend.answer(); await Promise.resolve(); }
  assert.deepEqual(await Promise.all(all.map(outcome)), ["done", "done", "done"]);
  assert.deepEqual([asks().at(-1), pretend.number, at()], [{ is: "let_go", ask: 3, group: "turn 1", all: both(700) }, was + 1, [700, 7]]);
  const next = hand(), given = dawai.turn(both(300), "turn 2", next.until);
  next.off("back");
  await next.until;
  while (pretend.unanswered) { pretend.answer(); await Promise.resolve(); }
  assert.deepEqual([await outcome(given), asks().at(-1), at()], ["done", { is: "let_go", ask: 5, group: "turn 2", all: both(0).map(({ set, field }) => ({ set, field })), back: true }, [700, 7]]);
});

test("what a hand is on is removed under it: dawai is still told that the hand lets go", async () => {
  const { pretend, dawai, asks } = await start(), { until, off } = hand();
  const done = dawai.turn([cutoff(700)], "turn 1", until);
  pretend.by("a2", { remove: FILTER });
  assert.equal(dawai.song.is(FILTER, "node"), undefined);
  off();
  assert.equal(await outcome(done), "done");
  assert.deepEqual(asks().at(-1), { is: "let_go", ask: 2, group: "turn 1", all: [cutoff(700)] });
});

test("the connection breaks under a hand: what it did isn't lost, and it goes on", async () => {
  const { pretend, time, dawai } = await start(), { until, off } = hand(), was = pretend.number;
  void dawai.turn([cutoff(700)], "turn 1", until);
  pretend.cut();
  await time.pass(300);
  assert.deepEqual([pretend.number, shownAt(dawai)], [was + 1, 700], "dawai let go by itself");
  const done = dawai.turn([cutoff(800)], "turn 1", until);
  off();
  assert.deepEqual([await outcome(done), pretend.number, shownAt(dawai)], ["done", was + 2, 800]);
});

test("a hand that lets go while dawai is away: nobody says that nothing changed", async () => {
  const { pretend, time, dawai } = await start(), { until, off } = hand(), done = dawai.turn([cutoff(700)], "turn 1", until);
  pretend.cut(true);
  await time.pass(1000);
  off();
  assert.equal(await outcome(done), "unknown");
});

test("edits go in the order they were made, also after a drag that waits", async () => {
  const { pretend, dawai, turns } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1"); void dawai.edit(set(70)); void dawai.edit(set(52), "drag 2");
  assert.deepEqual(turns(), [50]);
  pretend.answer(1);
  assert.deepEqual(turns(), [50, 51, 70, 52], "only the drag itself has to wait");
});

test("play and the rest don't wait for edits, and of many jumps only the newest goes", async () => {
  const { pretend, dawai, turns, asks } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1");
  void dawai.ask("play", {});
  const jumps = [4, 8, 12].map((at) => dawai.ask("jump", { at }));
  assert.deepEqual(turns(), [50, "play", "jump"]);
  pretend.answer(3);
  assert.deepEqual(asks().filter((a) => a.is === "jump").map((a) => (a as Asks["jump"]).at), [4, 12]);
  pretend.answer();
  assert.deepEqual(await Promise.all(jumps.map(outcome)), ["done", "done", "done"]);
  assert.equal(dawai.beat(), 12);
});

test("of searches typed fast only the first and the newest go, and the newest answers the rest", async () => {
  const { pretend, dawai, asks } = await start({ holding: true });
  const all = ["f", "fi", "fil"].map((text) => dawai.find(text)), jump = dawai.ask("jump", { at: 4 });
  const sent = () => asks().flatMap((a) => (a.is === "find" ? [a.for] : []));
  assert.deepEqual(sent(), ["f"]);
  pretend.answer(1);
  assert.deepEqual([sent(), await outcome(all[0]!), await outcome(all[1]!)], [["f", "fil"], "done", "waiting"]);
  pretend.answer();
  const [first, older, newest] = await Promise.all(all);
  assert.equal(older, newest);
  assert.deepEqual([first, newest].map((o) => o!.is === "done" && o!.found!.length > 0), [true, true]);
  assert.equal(await outcome(jump), "done");
});

test("a search is for one kind, if asked, and what this window doesn't know isn't shown", async () => {
  const { pretend, dawai, asks } = await start({ holding: true }), found = async (p: Promise<Outcome>) => { const o = await p; return o.is === "done" ? [o.found, o.more] : o.is; };
  const tools = dawai.find("", "note tool");
  assert.deepEqual(asks(), [{ is: "find", ask: 1, for: "", kind: "note tool" }]);
  pretend.say({ is: "answer", ask: 1, found: [{ is: "smell" as never, id: "x", name: "X" }, { is: "sample", id: "a1", name: "Kick" }, { is: "sound", id: "clap", name: "Clap" }], more: 3 });
  assert.deepEqual(await found(tools), [[{ is: "sample", id: "a1", name: "Kick" }, { is: "sound", id: "clap", name: "Clap" }], 3]);
});

const CLIP: Step = { make: { id: "?1", kind: "clip", in: "t10", name: "New", loop: 8, from: 0, at: 0, for: 8 } };
const note = (id: `?${string}`, inside: Id | `?${string}`): Step => ({ make: { id, kind: "note", in: inside, at: 0, pitch: 60, len: 1, vel: 100 } });

test("what's done to a new thing waits for its id, and then goes by it", async () => {
  const { pretend, dawai, asks } = await start({ holding: true }), clips = () => dawai.known().music!.tracks[0]!.placed.map((p) => [p.clip.name, p.clip.notes.length]);
  void dawai.edit([CLIP]); void dawai.edit([note("?2", "?1")]); void dawai.edit([{ set: "?2", field: "pitch", now: 61 }]);
  assert.deepEqual([asks().length, clips()], [1, [["New", 1], ["Long notes", 1]]]);
  pretend.answer(1);
  assert.deepEqual([asks().length, clips()], [2, [["New", 1], ["Long notes", 1]]]);
  assert.equal((asks()[1] as unknown as { steps: { make: { in: string } }[] }).steps[0]!.make.in, "c9000");
  pretend.answer(); pretend.answer();
  assert.deepEqual([(asks()[2] as unknown as { steps: { set: string }[] }).steps[0]!.set, clips()], ["x9001", [["New", 1], ["Long notes", 1]]]);
});

test("an action's answer brings its ids and what it did, once, and nothing is shown before it", async () => {
  const { pretend, dawai, asks } = await start({ holding: true }), clips = () => dawai.known().music!.tracks[0]!.placed.map((p) => p.clip.name);
  const copied = dawai.edit([{ do: "copy_clips", as: ["?1"], copies: [{ id: "c32", to: { in: "t10", at: 128 } }] }]), named = dawai.edit([{ set: "?1", field: "name", now: "Again" }]);
  assert.deepEqual([asks().length, clips()], [1, ["Long notes"]]);
  const outcome = { copied: [{ id: "c32", copy: "c9000" }] } as const;
  pretend.acts = { did: [{ made: { id: "c9000", kind: "clip", in: "t10", name: "Long notes", loop: 8, from: 0, at: 128, for: 32 } }], ids: { "?1": "c9000" }, outcome: { copied: [...outcome.copied] } };
  pretend.answer(1);
  assert.deepEqual(await copied, { is: "done", number: 501, ids: { "?1": "c9000" }, outcome });
  assert.deepEqual([(asks()[1] as unknown as { steps: unknown[] }).steps, clips()], [[{ set: "c9000", field: "name", now: "Again" }], ["Long notes", "Again"]]);
  pretend.answer();
  assert.deepEqual([(await named).is, clips()], ["done", ["Long notes", "Again"]]);
});

test("a name for what was there already comes back though nothing changed", async () => {
  const { pretend, dawai, asks } = await start({ holding: true });
  void dawai.edit([{ do: "put_mark", as: "?1", kind: "tempo", at: 8, bpm: 90, then: "hold" }]);
  void dawai.edit([{ set: "?1", field: "bpm", now: 91 }]);
  pretend.say({ is: "answer", ask: 1, ids: { "?1": "b1" } });
  assert.deepEqual((asks()[1] as unknown as { steps: unknown[] }).steps, [{ set: "b1", field: "bpm", now: 91 }]);
  assert.equal(dawai.song.is("b1", "tempo")!.bpm, 91);
});

test("when a new thing is refused, what was done to it goes along, and the rest goes on", async () => {
  const { pretend, dawai, asks, pitch } = await start({ holding: true }), made = dawai.edit([CLIP]), more = [dawai.edit([note("?2", "?1")]), dawai.edit([{ set: "?2", field: "pitch", now: 61 }])], other = dawai.edit(set(60));
  pretend.refusal = { wrong: "There's something there" };
  pretend.answer(1);
  const o = await made;
  assert.equal(o.is === "refused" && o.along, 2);
  assert.deepEqual(await Promise.all(more.map(outcome)), ["went along", "went along"]);
  assert.deepEqual([dawai.known().music!.tracks[0]!.placed.length, asks().length, pitch()], [1, 2, 60]);
  pretend.answer();
  assert.equal(await outcome(other), "done");
});

test("what goes along with a refused change is taken off what's shown, also where it's about what was there before", async () => {
  const { pretend, dawai, pitch } = await start({ holding: true });
  void dawai.edit([CLIP]);
  const more = dawai.edit([...set(61), note("?2", "?1")]);
  assert.equal(pitch(), 61);
  pretend.refusal = { wrong: "There's something there" };
  pretend.answer(1);
  assert.deepEqual([await outcome(more), pitch()], ["went along", 44]);
});

test("undo waits for every answer, and takes the number dawai gives", async () => {
  const { pretend, dawai, asks, pitch } = await start({ holding: true, next: { undo: 7 } });
  void dawai.edit(set(60));
  const undone = dawai.back("undo");
  assert.equal(asks().length, 1);
  pretend.answer(1);
  assert.deepEqual(asks()[1], { is: "undo", ask: 2, number: 501 }, "not 7: that was before the edit");
  pretend.answer();
  assert.deepEqual([await outcome(undone), pitch()], ["done", 44]);
  void dawai.back("redo"); void dawai.back("redo");
  assert.deepEqual(asks()[2], { is: "undo", ask: 3, number: 502 });
  pretend.answer();
  assert.deepEqual([asks().length, pitch()], [3, 60], "there's no second one");
  // One pressed in the list goes first, or both would undo the same.
  void dawai.ask("undo", { number: 503 }); void dawai.back("undo");
  assert.equal(asks().length, 4);
});

/** What the list shows of each, so that two windows can be compared. */
const linesOf = (dawai: Dawai) => dawai.known().happened.map((h) => [h.change.edit, h.change.who, h.together ?? h.change.called ?? h.change.title, h.change.bar, h.undone, h.redone]);

test("a window that opens later lists what one that was there all along does", async () => {
  const early = await start(), change = (edit: number, more: Partial<Edit> = {}): Edit => ({ edit, after: edit - 1, who: "p1", date: 0, bar: edit - 600, title: `change ${edit}`, lines: [], undoes: [], did: [], ...more });
  const drag = (edit: number, first: number) => change(edit, { group: { first, name: `drag ${first}`, place: edit - first + 1 } });
  const all: { change: Edit; together?: string }[] = [
    { change: change(601, { who: "a2", called: "opened it up" }) }, { change: drag(602, 602) }, { change: drag(603, 602), together: "from 0 to 2" }, { change: drag(604, 604) }, { change: drag(605, 604), together: "from 2 to 5" },
    { change: change(606, { undoes: [601] }) }, { change: change(607, { undoes: [605, 604] }) }, { change: change(608, { undoes: [606], who: "a2" }) }, { change: change(609) },
  ];
  for (const one of all) early.pretend.say({ is: "change", ...one });
  // What dawai says of them later: of a group only the last, and nothing of what they did.
  const happened = all.filter(({ change: { edit } }) => edit !== 602 && edit !== 604).map(({ change: { edit, who, date, bar, called, title, undoes, group }, together }) => ({ change: { edit, who, date, bar, title, undoes: undoes.filter((n) => n !== 604), ...(called && { called }), ...(group && { group: { first: group.first } }) }, ...(together && { together }) }));
  const late = await start({ happened });
  assert.deepEqual(linesOf(late.dawai), linesOf(early.dawai));
  assert.deepEqual(linesOf(late.dawai).map((l) => [l[0], l[2], !!l[4], l[5]]), [[609, "change 609", false, undefined], [605, "from 2 to 5", true, undefined], [603, "from 0 to 2", false, undefined], [601, "opened it up", false, 608]]);
  assert.equal(removedBy(late.dawai.known().happened, "x33"), undefined, "it isn't told what they did");
  // What comes next goes on from there, also with one of those.
  for (const { pretend } of [early, late]) pretend.say({ is: "change", change: change(610, { undoes: [607] }) }, { is: "change", change: change(611, { undoes: [609] }) });
  assert.deepEqual(linesOf(late.dawai), linesOf(early.dawai));
  // It falls behind, and is told everything again. What it knew of those it was there for, it still knows.
  early.pretend.by("a2", { set: "x33", field: "vel", now: 3 });
  const known = early.dawai.known().happened;
  const { edit, who, date, bar, title } = known[0]!.change;
  early.pretend.happened = [...happened, ...[{ edit: 610, undoes: [607] }, { edit: 611, undoes: [609] }].map((o) => ({ change: { ...o, who: "p1", date: 0, bar: 1, title: "undid it" } })), { change: { edit, who, date, bar, title, undoes: [] } }];
  early.pretend.whole();
  assert.deepEqual(early.dawai.known().happened, known);
});

test("older lines come as they are now, a page at a time, everyone's or one person's", async () => {
  const line = (edit: number) => ({ change: { edit, who: edit % 2 ? "p1" : "a2", date: 0, bar: 1, title: `did ${edit}`, undoes: [] }, ...(edit === 90 && { undone: { by: 700, who: "p1" } }) });
  const { pretend, dawai } = await start();
  pretend.older = { happened: Array.from({ length: 300 }, (_, n) => line(n + 1)), gone: {}, beside: [] };
  const page = async (what: Asks["older"]) => { const o = await dawai.ask("older", what); return o.is === "done" ? o.older : undefined; };
  const first = await page({ before: 251 }), rest = await page({ before: first!.happened[0]!.change.edit }), theirs = await page({ who: "a2" });
  assert.deepEqual([first!.happened.length, first!.more, rest!.happened.length, rest!.more], [200, true, 50, undefined]);
  assert.deepEqual(first!.happened.find((h) => h.undone), line(90));
  assert.deepEqual([theirs!.happened.length, theirs!.more], [150, undefined]);
});

test("an agent's loop goes above what was done before the window opened", async () => {
  const happened = [{ change: { edit: 400, who: "a2", date: 0, bar: 1, title: "changed it", undoes: [] } }], { pretend, dawai } = await start({ happened });
  pretend.looping({ now: { from: 0, to: 16, on: true, by: "a2", switched_by: "a2" } });
  assert.ok(dawai.known().looped[0]!.after >= 400);
});

test("an undone change that was redone and is undone again stays one line", async () => {
  const { dawai, shown } = await start(), lines = () => dawai.known().happened.map((h) => [h.change.edit, h.undone?.by, h.redone]);
  for (const p of [50, 51]) void dawai.edit(set(p), "drag 1");
  void dawai.edit(set(60));
  assert.deepEqual(lines(), [[503, undefined, undefined], [502, undefined, undefined]]);
  await dawai.ask("undo", { number: 503 });
  await dawai.ask("undo", { number: 502 });
  assert.deepEqual([shown(), lines()], [[44], [[503, 504, undefined], [502, 505, undefined]]], "the whole drag");
  await dawai.ask("undo", { number: 505 });
  assert.deepEqual([shown(), lines()], [[51], [[503, 504, undefined], [502, undefined, 506]]]);
  await dawai.ask("undo", { number: 506 });
  assert.deepEqual([shown(), lines()], [[44], [[503, 504, undefined], [502, 507, undefined]]]);
});

test("a drag's line has the words for all of it, also once it's undone", async () => {
  const { pretend, dawai } = await start(), said = () => dawai.known().happened.map((h) => [h.change.edit, h.together, !!h.undone]);
  const step = (edit: number, together?: string) => pretend.say({ is: "change", change: { edit, after: edit - 1, who: "p1", date: 0, bar: 1, title: `step ${edit}`, lines: [], group: { first: 600, name: "drag 1", place: edit - 599 }, undoes: [], did: [] }, ...(together && { together }) });
  step(600);
  assert.deepEqual(said(), [[600, undefined, false]]);
  step(601, "from 0 to 2");
  step(602, "from 0 to 3");
  assert.deepEqual(said(), [[602, "from 0 to 3", false]]);
  const undo = (edit: number, undoes: number[]) => pretend.say({ is: "change", change: { edit, after: edit - 1, who: "p1", date: 0, bar: 1, title: "undid", lines: [], undoes, did: [] } });
  undo(603, [602, 601, 600]);
  assert.deepEqual(said(), [[602, "from 0 to 3", true]]);
  undo(604, [603]);
  assert.deepEqual(said(), [[602, "from 0 to 3", false]]);
  // Back where it began, the last step has none, and then its own words are all there is.
  step(605);
  assert.deepEqual(said(), [[605, undefined, false]]);
});

test("a step of a drag is refused and a later one isn't: the drag was made", async () => {
  const { pretend, dawai, shown, turns } = await start({ holding: true }), first = dawai.edit(set(50), "drag 1"), last = dawai.edit(set(51), "drag 1");
  pretend.refusal = { wrong: "No" };
  pretend.answer(1);
  assert.deepEqual([turns(), shown(), await outcome(first)], [[50, 51], [51], "waiting"]);
  pretend.answer();
  assert.deepEqual([shown(), await outcome(first), await outcome(last)], [[51], "done", "done"]);
});

test("refused under a hand that holds still: it goes back when the hand lets go", async () => {
  const { pretend, dawai, shown } = await start({ holding: true }), hand = () => { let go!: () => void; return { until: new Promise<void>((r) => { go = r; }), go }; };
  const refused = (p: number, until: Promise<void>) => { const done = dawai.edit(set(p), "drag 1", until); pretend.refusal = { wrong: "No" }; pretend.answer(1); return done; };
  const one = hand(), first = refused(50, one.until);
  assert.deepEqual([shown(), await outcome(first)], [[50], "waiting"]);
  one.go();
  assert.deepEqual([await outcome(first), shown()], ["refused", [44]]);
  // The hand goes on, and then it's all right.
  const two = hand(), second = refused(50, two.until), third = dawai.edit(set(51), "drag 1", two.until);
  assert.deepEqual(shown(), [51]);
  pretend.answer();
  two.go();
  assert.deepEqual([await outcome(second), await outcome(third), shown()], ["done", "done", [51]]);
});

test("a blink: nothing shows, and what was still to be sent is sent", async () => {
  const { pretend, time, dawai, state, turns, shown } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); const last = dawai.edit(set(51), "drag 1");
  pretend.cut();
  await time.pass(300);
  assert.deepEqual([state(), shown()], ["on", [51]]);
  assert.deepEqual((pretend.heard[2] as WindowHello).back, { run: "run 1", window: "w1", answered: 0 });
  pretend.answer(1);
  assert.deepEqual([turns(), shown()], [[50, 51], [51]]);
  pretend.answer();
  assert.equal(await outcome(last), "done");
});

test("back after a break, it says which answer it got last, so none is sent again", async () => {
  const { pretend, time, dawai } = await start();
  void dawai.edit(set(50)); void dawai.edit(set(51));
  await settled();
  pretend.cut();
  await time.pass(300);
  assert.equal((pretend.heard.findLast((m) => m.is === "hello") as WindowHello).back!.answered, 2);
});

test("play pressed during a blink is asked for when it's back, and during a longer break it isn't", async () => {
  const { pretend, time, dawai, turns } = await start();
  pretend.cut();
  const soon = dawai.ask("play", {});
  assert.deepEqual([turns(), await outcome(soon)], [[], "waiting"]);
  await time.pass(300);
  assert.deepEqual([turns(), await outcome(soon)], [["play"], "done"]);
  pretend.cut(true);
  const late = dawai.ask("pause", {});
  await time.pass(500);
  pretend.down = false;
  await time.pass(2000);
  assert.deepEqual([await outcome(late), turns()], ["not made", ["play"]]);
});

test("several jumps around a blink: the newest is where it ends up", async () => {
  // None sent yet, one that got there, and one that didn't.
  for (const [way, sent] of [["in between", false], ["got there", true], ["went missing", true]] as const) {
    const { pretend, time, dawai, asks } = await start({ holding: true }), jump = (at: number) => dawai.ask("jump", { at });
    pretend.deaf = way === "went missing";
    const all = sent ? [jump(4), jump(8)] : [];
    pretend.deaf = false;
    pretend.cut();
    all.push(jump(12), jump(16));
    pretend.holding = false;
    await time.pass(300);
    pretend.answer();
    assert.equal(dawai.beat(), 16, way);
    assert.deepEqual(asks().map((a) => (a as Asks["jump"]).at), way === "got there" ? [4, 16] : [16], way);
    assert.deepEqual(await Promise.all(all.map(outcome)), way === "went missing" ? ["not made", "done", "done", "done"] : all.map(() => "done"), way);
  }
  const { pretend, time, dawai, asks } = await start({ holding: true }), first = dawai.ask("jump", { at: 4 }), last = dawai.ask("jump", { at: 8 });
  pretend.cut(true);
  await time.pass(600);
  pretend.down = false;
  await time.pass(2000);
  pretend.answer();
  assert.deepEqual([await outcome(first), await outcome(last), asks().length], ["done", "not made", 1], "a longer break: what wasn't sent isn't sent later");
});

test("a longer break: it says so, and comes back by itself with everything since", async () => {
  const { pretend, time, dawai, state, shown } = await start();
  pretend.cut(true);
  await time.pass(499);
  assert.equal(state(), "on");
  await time.pass(1);
  assert.equal(state(), "lost");
  assert.deepEqual(shown(), [44], "the song stays, to look at");
  pretend.by("a2", ...set(50));
  pretend.down = false;
  await time.pass(2000);
  assert.deepEqual([state(), shown(), dawai.known().restarted], ["on", [50], 0]);
});

test("after a break it knows what became of each request", async () => {
  const { pretend, time, dawai, shown } = await start({ holding: true });
  const done = dawai.edit(set(50)), no = dawai.edit(set(51)), missing = (pretend.deaf = true, dawai.edit(set(52)));
  pretend.deaf = false;
  pretend.cut(true); // the answers go nowhere
  pretend.answer(1);
  pretend.refusal = { wrong: "No" };
  pretend.answer(1);
  pretend.down = false;
  await time.pass(300);
  assert.deepEqual(await Promise.all([done, no, missing].map(outcome)), ["done", "refused", "not made"]);
  assert.deepEqual(shown(), [50]);
  void dawai.edit(set(53));
  assert.equal(pretend.heard.at(-1)!.is === "edit" && (pretend.heard.at(-1) as Ask).ask, 4, "its numbers go on");
});

test("if dawai can't tell any more, neither can the window", async () => {
  const { pretend, time, dawai } = await start({ holding: true, forgets: true }), sent = dawai.edit(set(50));
  pretend.cut();
  await time.pass(300);
  assert.equal(await outcome(sent), "unknown");
});

test("what waits to be sent when the connection is lost for longer is never sent", async () => {
  const { pretend, time, dawai, turns, shown } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); const last = dawai.edit(set(51), "drag 1");
  pretend.cut(true);
  await time.pass(500);
  assert.deepEqual([await outcome(last), shown()], ["waiting", [50]], "the drag's end is what becomes of what was sent");
  pretend.down = false;
  await time.pass(2000);
  pretend.answer();
  assert.deepEqual([turns(), shown(), await outcome(last)], [[50], [50], "done"]);
});

test("a save comes after all that was asked before it, also what's still held back", async () => {
  const { pretend, dawai, turns } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1");
  const saved = dawai.ask("save", {});
  void dawai.edit(set(70));
  assert.deepEqual(turns(), [50], "the drag's end waits, so the save does");
  pretend.answer(1);
  assert.deepEqual([turns(), await outcome(saved)], [[50, 51, "save", 70], "waiting"]);
  pretend.answer();
  assert.equal(await outcome(saved), "done");
  // An undo waits until all before it has an answer, and holds up a save.
  void dawai.edit(set(52)); void dawai.back("undo"); void dawai.ask("save", {});
  assert.deepEqual(turns().slice(4), [52]);
  pretend.answer(1);
  assert.deepEqual(turns().slice(4), [52, "undo", "save"]);
});

test("a new version is asked for after all that was done before it, also what's still held back", async () => {
  const { pretend, dawai, turns } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1");
  const made = dawai.ask("new_version", { name: "Warmer" });
  assert.deepEqual(turns(), [50], "the drag's end waits, so the version does");
  pretend.answer(1);
  assert.deepEqual([turns(), await outcome(made)], [[50, 51, "new_version"], "waiting"]);
  pretend.answer();
  assert.equal(await outcome(made), "done");
});

test("“Save as” comes after all that was done before it, and an undo doesn't wait for it, however long it takes", async () => {
  const { pretend, dawai, turns } = await start({ copying: 0.4, holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1");
  const saved = dawai.ask("save_as", { name: "Dusk" });
  assert.deepEqual(turns(), [50], "the drag's end waits, so “Save as” does");
  pretend.answer(1);
  assert.deepEqual(turns(), [50, 51, "save_as"]);
  pretend.answer();
  assert.deepEqual([await outcome(saved), dawai.known().savingAs], ["waiting", 0.4]);
  void dawai.back("undo");
  assert.equal(turns().at(-1), "undo");
  pretend.answer();
  pretend.savedAs();
  assert.equal(await outcome(saved), "done");
  assert.deepEqual([dawai.known().savingAs, dawai.known().music!.name, dawai.known().song], [undefined, "Dusk", pretend.songNumber("Dusk")]);
  pretend.whole(); // it can come again at any time, without a new `hello`
  assert.equal(dawai.known().song, pretend.songNumber("Dusk"));
});

test("a change and then a save during a short break: dawai hears them in that order", async () => {
  const { pretend, time, dawai, turns } = await start();
  pretend.cut();
  void dawai.edit(set(50)); const saved = dawai.ask("save", {});
  assert.equal(await outcome(saved), "waiting");
  await time.pass(300);
  assert.deepEqual([turns(), await outcome(saved)], [[50, "save"], "done"]);
});

test("a save that isn't answered yet doesn't hold up an undo", async () => {
  const { pretend, dawai, turns } = await start();
  void dawai.edit(set(50));
  pretend.holding = true;
  void dawai.ask("save", {}); void dawai.back("undo");
  assert.deepEqual(turns(), [50, "save", "undo"]);
});

test("a save on a slow disk is answered after what was asked later, also when the connection breaks in between", async () => {
  const { pretend, time, dawai } = await start({ holding: true });
  const saved = dawai.ask("save", {}), edit = dawai.edit(set(50));
  pretend.say({ is: "answer", ask: 2 });
  assert.deepEqual([await outcome(edit), await outcome(saved)], ["done", "waiting"]);
  pretend.say({ is: "answer", ask: 1 });
  assert.equal(await outcome(saved), "done");
  const again = dawai.ask("save", {}), last = dawai.edit(set(60));
  pretend.say({ is: "answer", ask: 4 });
  pretend.cut();
  await time.pass(300);
  assert.equal((pretend.heard.findLast((m) => m.is === "hello") as WindowHello).back!.answered, 4);
  assert.deepEqual([await outcome(last), await outcome(again)], ["done", "waiting"], "it can still come");
  pretend.say({ is: "answer", ask: 3 }, { is: "answer", ask: 3 });
  assert.equal(await outcome(again), "done");
});

test("something else that waits to be sent then wasn't made", async () => {
  const { pretend, time, dawai, turns, shown } = await start({ holding: true });
  void dawai.edit(set(50), "drag 1"); void dawai.edit(set(51), "drag 1"); const other = dawai.edit(set(70));
  pretend.cut(true);
  await time.pass(500);
  assert.deepEqual([await outcome(other), turns(), shown()], ["not made", [50], [50]]);
});

test("dawai stopped and started again: everything is new, and nothing old is asked for", async () => {
  const { pretend, time, dawai, shown, state } = await start({ holding: true }), old = dawai.edit(set(50));
  pretend.by("a2", { set: "x33", field: "vel", now: 3 });
  pretend.restart(SONG);
  await time.pass(300);
  assert.deepEqual([await outcome(old), state(), shown(), dawai.known().restarted, dawai.known().happened], ["gone", "on", [44], 1, []]);
  void dawai.edit(set(51));
  assert.equal((pretend.heard.at(-1) as Ask).ask, 1);
});

test("dawai started again: whether the song was kept is what the one before it said", async () => {
  const { pretend, time, dawai } = await start();
  assert.equal(dawai.known().before, undefined);
  pretend.say({ is: "saving", saving: { saving: "failing", why: "The disk is full." } });
  pretend.saving = { saving: "yes" };
  pretend.restart(SONG);
  await time.pass(300);
  assert.deepEqual([dawai.known().before, dawai.known().saving], [{ saving: "failing", why: "The disk is full." }, { saving: "yes" }]);
});

test("whether the song is saved isn't known until this dawai has said it", async () => {
  const { pretend, time, dawai } = await start({ saving: { saving: "yes" } });
  assert.deepEqual(dawai.known().saving, { saving: "yes" });
  Object.assign(pretend, { version: 2 });
  pretend.restart(SONG);
  await time.pass(300);
  assert.deepEqual([dawai.known().state, dawai.known().saving], ["other", undefined]);
  // It starts again twice, and the first of them never gets as far as its song.
  const b = await start({ saving: { saving: "yes" }, breaks: 0 });
  b.pretend.breaks = 1;
  b.pretend.restart(SONG);
  await b.time.pass(100);
  b.pretend.restart(SONG);
  await b.time.pass(3000);
  assert.deepEqual([b.state(), b.dawai.known().before], ["on", { saving: "yes" }]);
});

test("it stops on purpose: stopped. It stays away: only probably", async () => {
  const a = await start();
  a.pretend.say({ is: "stopping" });
  a.pretend.cut(true);
  assert.equal(a.state(), "stopped");
  a.pretend.down = false;
  a.pretend.run = "another";
  await a.time.pass(2000);
  assert.deepEqual([a.state(), a.dawai.known().restarted], ["on", 0], "the window has said so already");
  const b = await start();
  b.pretend.cut(true);
  await b.time.pass(9000);
  assert.equal(b.state(), "lost");
  await b.time.pass(4000);
  assert.equal(b.state(), "away");
  await b.time.pass(60_000);
  assert.equal(b.state(), "away");
  b.pretend.down = false;
  await b.time.pass(2000);
  assert.deepEqual([b.state(), b.dawai.known().restarted], ["on", 0], "it was there all along");
  b.pretend.cut(true);
  await b.time.pass(13_000);
  b.pretend.down = false;
  b.pretend.run = "another";
  await b.time.pass(2000);
  assert.deepEqual([b.state(), b.dawai.known().restarted], ["on", 1], "now it's certain, so it's said");
});

test("another song is opened: it's shown, what was asked for in the last one is gone, and dawai hasn't restarted", async () => {
  const { pretend, time, dawai, shown, state } = await start({ holding: true, started: "run 1", openedBy: "Moss" }), old = dawai.edit(set(50));
  pretend.restart(SONG);
  await time.pass(300);
  const { songs, openedBy, restarted } = dawai.known();
  assert.deepEqual([await outcome(old), state(), shown(), songs, openedBy, restarted], ["gone", "on", [44], 1, "Moss", 0]);
});

test("dawai can't be reached, however that shows, and the tries get fewer", async () => {
  const ways: Record<string, (p: Pretend) => void> = {
    "nothing there": (p) => p.cut(true),
    "opens, and closes at once": (p) => { p.breaks = Infinity; p.cut(); },
    "opens, and says nothing": (p) => { p.deaf = true; p.cut(); },
    "another secret for good": (p) => { p.told = "old"; p.cut(); },
  };
  for (const [way, happens] of Object.entries(ways)) {
    const { pretend, time, dawai, state } = await start();
    happens(pretend);
    await time.pass(600);
    assert.equal(state(), "lost", way);
    await time.pass(9500);
    assert.equal(state(), "away", way);
    assert.ok(pretend.heard.length < 12, `${way}: ${pretend.heard.length} tries`);
    Object.assign(pretend, { down: false, breaks: 0, deaf: false, told: undefined });
    await time.pass(8000);
    assert.deepEqual([state(), dawai.known().restarted], ["on", 0], way);
  }
});

test("a break between hello and the song: what became of each request is still known", async () => {
  const { pretend, time, dawai, shown } = await start({ holding: true }), sent = dawai.edit(set(50));
  pretend.cut(true);
  pretend.answer();
  pretend.down = false;
  await time.pass(2000);
  assert.deepEqual([await outcome(sent), shown()], ["done", [50]]);
});

test("before the first song: whether dawai answered the last time it was tried", async () => {
  const pretend = Object.assign(new Pretend(SONG, NODES), { whole: () => {} }), time = new Time(), dawai = new Dawai(pretend.connect, time), now = () => [dawai.known().state, dawai.known().there];
  await settled();
  assert.deepEqual(now(), ["opening", true]);
  for (let i = 0; i < 12; i++) { await time.pass(1000); assert.deepEqual(now(), ["opening", true], "it's tried again, and answers each time"); }
  pretend.cut(true);
  await time.pass(3000);
  assert.deepEqual(now(), ["opening", false], "it said hello before, but it's gone");
  pretend.down = false;
  await time.pass(3000);
  assert.deepEqual(now(), ["opening", true]);
  // It stops while the window still has no song: nothing of the person's is gone.
  pretend.say({ is: "stopping" });
  pretend.cut(true);
  await time.pass(3000);
  assert.deepEqual(now(), ["opening", false]);
});

test("another version: nothing else is tried", async () => {
  for (const say of [(p: Pretend) => { p.version = 2; }, (p: Pretend) => { p.say = (function (this: Pretend, ...all: FromDawai[]) { Pretend.prototype.say.call(this, ...all.map((m) => (m.is === "hello" ? example<FromDawai>("dawai-no") : m))); }); }]) {
    const pretend = new Pretend(SONG, NODES), time = new Time();
    say(pretend);
    const dawai = new Dawai(pretend.connect, time);
    await settled();
    assert.deepEqual([dawai.known().state, dawai.known().music], ["other", undefined]);
    await time.pass(60_000);
    assert.equal(pretend.heard.length, 1);
  }
});

test("a fault in dawai: what was asked is over, the song goes, and it waits for dawai to start again", async () => {
  const { pretend, time, dawai, asks } = await start({ holding: true }), fault = example<Fault>("dawai-fault"), { wrong, fix } = fault;
  const all = [dawai.edit(set(50), "drag 1"), dawai.edit(set(51), "drag 1"), dawai.ask("jump", { at: 4 }), dawai.ask("jump", { at: 5 }), dawai.back("undo")];
  pretend.say(fault);
  for (const p of all) assert.equal(await outcome(p), "gone");
  const { state, music, people, waiting, happened } = dawai.known();
  assert.deepEqual([state, music, people, waiting, happened, dawai.known().fault], ["fault", undefined, [], [], [], { wrong, fix }]);
  const sent = asks().length, hellos = () => pretend.heard.filter((m) => m.is === "hello").length;
  assert.equal(await outcome(dawai.ask("play", {})), "not made");
  await time.pass(60_000);
  assert.deepEqual([asks().length, hellos(), dawai.known().state], [sent, 1, "fault"], "it's there, so it isn't called again");
  // It goes away, and is there again with a song.
  pretend.cut(true);
  await time.pass(15_000);
  assert.equal(dawai.known().state, "fault", "that's still what went wrong");
  pretend.holding = false;
  pretend.down = false;
  pretend.restart(SONG);
  await time.pass(3000);
  assert.deepEqual([dawai.known().state, dawai.known().fault, dawai.known().restarted, dawai.known().music!.tracks.length > 0], ["on", undefined, 0, true]);
  assert.equal(await outcome(dawai.edit(set(52))), "done");
});

test("in a fault quiet can still be asked for, and it's known once it is", async () => {
  const { pretend, dawai, turns, time } = await start(), quiet = example<Fault>("dawai-fault-quiet");
  pretend.say(example<Fault>("dawai-fault"));
  pretend.quiet = quiet;
  pretend.holding = true;
  const asked = dawai.ask("pause", {});
  assert.deepEqual([turns(), dawai.known().fault!.quiet], [["pause"], undefined], "not before dawai says so");
  pretend.holding = false;
  pretend.answer();
  assert.equal(await outcome(asked), "done");
  assert.deepEqual([dawai.known().state, dawai.known().fault], ["fault", { wrong: quiet.wrong, fix: quiet.fix, quiet: true }]);
  assert.equal(await outcome(dawai.ask("pause", {})), "done");
  // The connection breaks before the answer, and then there's none.
  pretend.holding = true;
  const lost = dawai.ask("pause", {});
  pretend.cut(true);
  assert.deepEqual([await outcome(lost), await outcome(dawai.ask("pause", {}))], ["unknown", "not made"]);
  await time.pass(1000);
  assert.equal(dawai.known().state, "fault");
});

test("a window that connects after a fault hears of it, and has no song", async () => {
  const pretend = new Pretend(SONG, NODES), time = new Time();
  pretend.whole = () => pretend.say(example<Fault>("dawai-fault"));
  const dawai = new Dawai(pretend.connect, time);
  await settled();
  await time.pass(60_000);
  assert.deepEqual([dawai.known().state, dawai.known().music, pretend.heard.length], ["fault", undefined, 1]);
});

test("another version after there was a song: nothing of it is left", async () => {
  const { pretend, time, dawai } = await start();
  pretend.by("a2", ...set(50));
  pretend.version = 2;
  pretend.cut();
  await time.pass(300);
  const { state, music, people, waiting, happened } = dawai.known();
  assert.deepEqual([state, music, people, waiting, happened], ["other", undefined, [], [], []]);
});

test("the whole song again, and nothing is drawn for what's the same", async () => {
  const { pretend, dawai } = await start(), { music } = dawai.known();
  pretend.whole();
  assert.equal(dawai.known().music, music);
  pretend.cut();
  await settled();
  assert.equal(dawai.known().music, music);
});

test("a lot at once, and one that falls behind gets the whole song in between", async () => {
  const { song, first } = large(), { pretend, dawai } = await start({}, song), { say } = pretend;
  let behind = 0;
  pretend.say = (...all) => { if (!behind) say.apply(pretend, all); };
  const mine = [1, 2, 3].map((n) => dawai.edit([{ set: first.note, field: "pitch", now: 60 + n }], "drag"));
  for (let i = 0; i < 300; i++) {
    if (i === 100) behind = 1;
    pretend.by("a2", { set: first.level, field: "set.level", now: -(i % 60) });
    if (i === 200) { behind = 0; pretend.whole(); }
  }
  assert.deepEqual(await Promise.all(mine.map(outcome)), ["done", "done", "done"]);
  const { tracks } = dawai.known().music!;
  assert.deepEqual([tracks[0]!.levelText, tracks[0]!.placed[0]!.clip.notes.find((n) => n.id === first.note)!.pitch], ["−59 dB", 63]);
});

test("the place: exact when paused, by the song's tempo while it plays, and never back", async () => {
  const { pretend, time, dawai } = await start(), beat = dawai.beat, beats = (ms: number) => (ms / 60_000) * 122;
  pretend.playback.place = { at: 8.3125, running: 20 };
  await dawai.ask("play", { going_on: true });
  assert.equal(beat(), 8.3125);
  await time.pass(500);
  assert.ok(Math.abs(beat() - 8.3125 - beats(500)) < 1e-6);
  assert.ok(Math.abs(dawai.running() - 20 - beats(500)) < 1e-6);
  // dawai is 60 ms behind what the window thought: it slides there.
  let last = beat();
  pretend.place(8.3125 + beats(440), 20 + beats(440));
  assert.ok(Math.abs(beat() - last) < 1e-9);
  for (let i = 0; i < 40; i++) { await time.pass(10); assert.ok(beat() > last); last = beat(); }
  assert.ok(Math.abs(beat() - 8.3125 - beats(840)) < 1e-6);
  pretend.place(40);
  assert.equal(beat(), 40, "far off, it goes there");
  pretend.place(99, 99, 1);
  assert.equal(beat(), 40, "one from before the last jump doesn't count");
  await dawai.ask("pause", {});
  const at = beat();
  await time.pass(1000);
  assert.equal(beat(), at);
  pretend.place(77);
  assert.equal(beat(), at);
});

test("how loud each track is: until the last thing has rung out, and nothing old after a break", async () => {
  const { pretend, time, dawai } = await start(), says = (levels: Record<string, [number, number]>, turn?: number) => pretend.place(9, 9, turn, levels);
  assert.equal(dawai.loud("t10"), 0);
  await dawai.ask("play", {});
  says({ t10: [0.2, 0.4] });
  assert.deepEqual([dawai.loud("t10"), dawai.loud("t11")], [0.4, 0]);
  await dawai.ask("pause", {});
  says({ t10: [0.1, 0.05] });
  assert.equal(dawai.loud("t10"), 0.1, "it rings");
  says({}, pretend.playback.turn + 1);
  assert.equal(dawai.loud("t10"), 0, "it counts before the window knows of the turn, or it would stay lit");
  says({ t10: [0.3, 0.3] });
  pretend.cut();
  await time.pass(1);
  assert.equal(dawai.loud("t10"), 0);
});

test("a setting that an edit will change later shows what's heard until then, and a hand begins there", async () => {
  const { pretend, time, dawai } = await start(), n = SONG.find((x) => x.kind === "node" && x.is === "filter")!.id as Id;
  const knob = () => dawai.known().music!.tracks.flatMap((t) => t.nodes).find((b) => b.id === n)!.settings.find((s) => s.id === "cutoff")!, reads = () => [knob().text, knob().at!()];
  const waits = (hz: number) => pretend.place(9, 9, undefined, {}, { [n]: { cutoff: hz } }, { [n]: { cutoff: { does: "waits", next: { change: 415, to: 5000 } } } });
  pretend.by("a2", { set: n, field: "set.cutoff", now: 5000 });
  const later = knob();
  waits(300);
  assert.deepEqual(reads(), ["300 Hz", undefined], "it's as if it had been left there");
  assert.ok(knob().value < later.value);
  assert.equal(knob().mover!(), undefined, "nothing moves it");
  assert.deepEqual(knob().coming!(), { change: 415, to: later.value, text: later.text }, "what it's going to be");
  const was = dawai.known().music;
  waits(300);
  assert.equal(dawai.known().music, was, "the same again draws nothing");
  pretend.say({ is: "moved", moved: [{ set: n, field: "set.cutoff", by: "p1", does: "hand", on: true, back: "song", now: 290 }] });
  waits(300);
  assert.equal(knob().text, "290 Hz", "what's told on the second connection can be from before the hand came");
  assert.equal(knob().coming!(), undefined, "the hand comes after what waits");
  pretend.say({ is: "moved", moved: [] });
  pretend.place(9);
  assert.equal(knob().text, later.text, "it has landed");
  assert.equal(knob().coming!(), undefined);
  waits(300);
  pretend.cut();
  await time.pass(1);
  assert.equal(knob().text, later.text, "nobody says any more what's heard");
});

test("how far a cable moves a setting shows what's heard too, until an edit lands", async () => {
  const filter = SONG.find((x) => x.kind === "node" && x.is === "filter")!.id as Id, macro = "n900" as Id, w = "w901" as Id;
  const { pretend, dawai } = await start({}, [...SONG, { id: macro, kind: "node", in: "song", is: "macro", name: "Energy", on: true }, { id: w, kind: "cable", from: macro, to: filter, into: "cutoff", amount: 12 }] as Whole["song"]);
  const link = () => dawai.known().music!.macros.flatMap((m) => m.links).find((l) => l.id === w)!, text = () => link().text, was = text();
  pretend.by("a2", { set: w, field: "amount", now: 1 });
  const later = text();
  assert.notEqual(later, was);
  pretend.place(9, 9, undefined, {}, { [w]: { amount: 12 } }, { [w]: { amount: { does: "waits", next: { change: 415, to: 1 } } } });
  assert.equal(text(), was);
  assert.equal(`up to ${link().coming!()?.text}`, later, "it's said after “to”");
  pretend.place(9);
  assert.equal(text(), later, "it has landed");
});

test("a tempo, and how far a macro moves it, show what's heard too, until an edit lands", async () => {
  const macro = "n900" as Id;
  const { pretend, dawai } = await start({}, [...SONG, { id: macro, kind: "node", in: "song", is: "macro", name: "Energy", on: true, tempo: 10 }] as Whole["song"]);
  const music = () => dawai.known().music!, bpm = () => music().tempos[0]!.bpm, link = () => music().macros.find((m) => m.id === macro)!.links[0]!.text, seconds = () => music().time.seconds(960 * 4);
  const [was, moves, long] = [bpm(), link(), seconds()];
  pretend.by("a2", { set: "b1", field: "bpm", now: was * 2 }, { set: macro, field: "tempo", now: 40 });
  assert.deepEqual([bpm(), seconds()], [was * 2, long / 2]);
  const later = link();
  assert.notEqual(later, moves);
  pretend.place(9, 9, undefined, {}, {}, {}, { b1: { bpm: { is: was, next: { change: 415, to: was * 2 } } }, [macro]: { tempo: { is: 10, next: { change: 415, to: 40 } } } });
  assert.deepEqual([bpm(), link(), seconds()], [was, moves, long], "where the song is goes by it too");
  pretend.place(9);
  assert.deepEqual([bpm(), link(), seconds()], [was * 2, later, long / 2], "it has landed");
});

test("where a ramp or a curve has a setting: a hand's value counts before it, and nothing old after a break", async () => {
  const { pretend, time, dawai } = await start(), n = SONG.find((x) => x.kind === "node" && x.is === "filter")!.id as Id, at = () => dawai.moving(n, "cutoff"), ramp = { does: "ramp", by: "a2", on: false } as const, says = () => pretend.place(9, 9, undefined, {}, { [n]: { cutoff: 812.3 } }, { [n]: { cutoff: ramp } }), who = () => dawai.mover(n, "cutoff");
  assert.equal(at(), undefined);
  pretend.place(9, 9, undefined, {}, { [n]: { cutoff: 812.3 } });
  assert.deepEqual([at(), who()], [812.3, undefined], "dawai doesn’t say what, so nobody does");
  says();
  assert.deepEqual(who(), ramp);
  assert.equal(at(), 812.3, "also while it's paused");
  // The two connections can be out of step: what's told on the second is from before the hand came.
  const by = { set: n, field: "set.cutoff", by: "p1", does: "hand", on: true, back: "curve" } as const;
  pretend.say({ is: "moved", moved: [{ ...by, now: 500 }] });
  says();
  assert.deepEqual([at(), who()], [undefined, undefined], "a hand has it");
  pretend.say({ is: "moved", moved: [] });
  assert.equal(at(), 812.3);
  pretend.holding = true;
  void dawai.edit([{ set: n, field: "set.cutoff", now: 900 }]);
  assert.equal(at(), undefined, "nor over a request that has no answer yet");
  pretend.cut();
  await time.pass(1);
  assert.equal(at(), undefined);
});

test("the tempo changes while it plays: it goes on from where it is", async () => {
  const { pretend, time, dawai } = await start();
  await dawai.ask("play", {});
  await time.pass(1000);
  const was = dawai.beat();
  pretend.by("a2", { set: "b1", field: "bpm", now: 61 });
  assert.ok(Math.abs(dawai.beat() - was) < 1e-9);
  await time.pass(1000);
  assert.ok(Math.abs(dawai.beat() - was - 61 / 60) < 1e-6);
});

test("a moved tempo: the place goes on by it, also round the loop, until it's given back", async () => {
  const { pretend, time, dawai } = await start();
  const says = (place: Playing) => { pretend.playback = { ...pretend.playback, playing: true, turn: 2, place }; pretend.say({ is: "playback", playback: pretend.playback }); };
  const near = (at: number, running: number, why: string) => assert.ok(Math.abs(dawai.beat() - at) < 1e-6 && Math.abs(dawai.running() - running) < 1e-6, `${why}: ${dawai.beat()}, ${dawai.running()}`);
  pretend.looping({ now: { from: 8, to: 12, on: true, by: "p1", switched_by: "p1" } });
  says({ at: 10, running: 30, back: { at: 8, running: 32 }, tempo: 30 });
  await time.pass(2000); near(11, 31, "half a beat a second");
  pretend.by("a2", { set: "b1", field: "bpm", now: 61 });
  await time.pass(4000); near(9, 33, "back on time, and the song's own tempo counts for nothing");
  await time.pass(8000); near(9, 37, "and once more");
  says({ at: 9, running: 37, back: { at: 8, running: 40 } });
  await time.pass(1000); near(9 + 61 / 60, 37 + 61 / 60, "the song's own again");
});

test("a change with its answer names the new things, as in the example", async () => {
  const { pretend, dawai } = await start({ holding: true }), changed = example<Changed>("dawai-change");
  void dawai.edit([CLIP, note("?note", "?1")]);
  pretend.say({ ...changed, answer: { ask: 1, ids: { "?1": "c60", "?note": "x61" } } });
  assert.deepEqual(dawai.known().music!.tracks[0]!.placed.map((p) => [p.clip.id, p.clip.notes.length]), [["c32", 0], ["c60", 1]]);
});

test("some bars go round: the place goes back on time, also when dawai says nothing for long, and goes on once it's off", async () => {
  const { pretend, time, dawai } = await start(), { music } = dawai.known(), beats = (n: number) => (music!.time.seconds(n * 960) - music!.time.seconds(0)) * 1000;
  pretend.looping({ now: { from: 8, to: 12, on: true, by: "p1", switched_by: "p1" } });
  pretend.playback = { ...pretend.playback, playing: true, turn: 2, place: { at: 10, running: 30, back: { at: 8, running: 32 } } };
  pretend.say({ is: "playback", playback: pretend.playback });
  const near = (at: number, running: number, why: string) => assert.ok(Math.abs(dawai.beat() - at) < 0.01 && Math.abs(dawai.running() - running) < 0.01, `${why}: ${dawai.beat()}, ${dawai.running()}`);
  near(10, 30, "at first");
  await time.pass(beats(1)); near(11, 31, "on the way");
  await time.pass(beats(2)); near(9, 33, "gone back");
  await time.pass(beats(8)); near(9, 41, "and twice more");
  pretend.place(9.05, 41.05); // a little further than the window thinks
  near(9, 41, "it slides there");
  await time.pass(1000);
  pretend.looping({ now: { ...pretend.loop.now!, on: false } });
  pretend.place(11, 43);
  await time.pass(1000 + beats(4));
  assert.ok(dawai.beat() > 15, `on past its end: ${dawai.beat()}`);
});

test("who loops what is known: what someone did is told once, and that it went off by itself isn't", async () => {
  const { pretend, dawai } = await start(), now = { from: 8, to: 12, on: true, by: "a2", switched_by: "a2" }, told = () => dawai.known().looped.map((l) => [l.who, l.on, l.from]);
  pretend.looping({ now });
  pretend.looping({ now, waiting: { number: 9, from: 0, to: 4, who: "p1" } });
  assert.deepEqual(told(), [["a2", true, 8]]);
  pretend.looping({ now: { ...now, from: 0, to: 4, by: "p1" } });
  pretend.looping({ now: { from: 0, to: 4, by: "p1", on: false } }); // the song went elsewhere
  assert.deepEqual(told(), [["p1", true, 0], ["a2", true, 8]]);
  pretend.looping({ now: { from: 0, to: 4, by: "p1", on: true, switched_by: "a2" } });
  pretend.looping({ now: { from: 0, to: 4, by: "p1", on: false, switched_by: "a2" } });
  assert.deepEqual(told().slice(0, 2), [["a2", false, 0], ["a2", true, 0]]);
});

test("a clip on Master is shown until it's cleared, also when the message right after it never came", async () => {
  const { pretend, dawai } = await start(), shows = () => dawai.known().clipped;
  let told = 0;
  dawai.watch(() => told++);
  pretend.place(0, 0, 0);
  assert.deepEqual([shows(), told], [false, 0]);
  pretend.clipped = 2; // it clipped twice, and only a later message gets here, about the song before the last jump
  pretend.place(1, 1, -1);
  assert.deepEqual([shows(), told], [true, 1]);
  dawai.clearClipped();
  pretend.place(2);
  assert.deepEqual([shows(), told], [false, 2], "and the screen isn't told at each message");
  pretend.clipped = 3;
  pretend.place(3);
  assert.equal(shows(), true, "again after it's cleared");
});

test("a track over 0 dB has the highest it has been since the song last started", async () => {
  const { pretend, dawai } = await start(), peaks = () => dawai.known().peaks;
  const play = (playing: boolean) => pretend.say({ is: "playback", playback: { ...dawai.known().playback, playing } });
  play(true);
  pretend.place(0, 0, 0, { t1: [0.5, 1], main: [2, 2] });
  assert.deepEqual(peaks(), {}, "0 dB itself isn't over, and Master says Clipped instead");
  pretend.place(1, 1, 0, { t1: [1.274, 0.5] });
  pretend.place(2, 2, 0, { t1: [1.1, 0.5] });
  play(false);
  assert.deepEqual(peaks(), { t1: "peaks at +2.1 dB" });
  play(true);
  assert.deepEqual(peaks(), {});
});

test("a hand on the tempo: what has it and what's heard, also while the song stands still, and no step is kept for later", async () => {
  const { pretend, time, dawai, asks, state } = await start();
  void dawai.ask("turn_tempo", { now: 90 });
  await settled();
  assert.deepEqual([dawai.known().tempoTaken, dawai.tempo(), dawai.known().playback.playing], [{ by: "p1", does: "hand", on: true }, 90, false]);
  const at = dawai.beat();
  pretend.place(at + 4);
  assert.equal(dawai.beat(), at, "a place moves nothing while the song stands still");
  void dawai.ask("give_tempo_back", {});
  await settled();
  assert.deepEqual([dawai.known().tempoTaken, dawai.tempo()], [undefined, undefined]);
  // A step that got there after the hand had let go would leave it on the tempo for good.
  pretend.cut(true);
  await settled();
  assert.equal(state(), "on", "not long enough to say so");
  const before = asks().length;
  assert.equal(await outcome(dawai.ask("turn_tempo", { now: 80 })), "not made");
  pretend.down = false;
  await time.pass(2000);
  assert.equal(asks().length, before);
});

test("an agent whose call takes a moment is shown as working for a second, and then as what it is", async () => {
  const { pretend, time, dawai } = await start(), shown = () => dawai.known().people.map((p) => p.is);
  type Is = "working" | "here" | "quiet" | undefined;
  const says = (...is: Is[]) => pretend.say({ is: "people", people: is.map((is, i) => ({ id: `a${i + 2}`, name: `Agent ${i}`, person: false, ...(is && { is }) })) });
  says("working", "quiet");
  says("here", "quiet");
  assert.deepEqual(shown(), ["working", "quiet"]);
  await time.pass(600);
  // Another one begins meanwhile, which doesn't make the first one's second any longer.
  says("here", "working");
  says("here", "here");
  await time.pass(399);
  assert.deepEqual(shown(), ["working", "working"]);
  await time.pass(1);
  assert.deepEqual(shown(), ["here", "working"]);
  await time.pass(600);
  assert.deepEqual(shown(), ["here", "here"]);
  // One that takes longer is over at once, and a new call has a second of its own.
  says("working", "here");
  await time.pass(5000);
  assert.deepEqual(shown(), ["working", "here"]);
  says("here", "here");
  assert.deepEqual(shown(), ["here", "here"]);
  says("working", "here");
  says(undefined, "here");
  assert.deepEqual(shown(), ["working", "here"]);
  await time.pass(1000);
  assert.deepEqual(shown(), [undefined, "here"]);
});

test("what's chosen is told once it stays, and never by a window that has just opened", async () => {
  const { pretend, time, dawai, asks } = await start(), told = () => pretend.chosen.map((c) => c.ids.join());
  await time.pass(1000);
  assert.deepEqual(told(), [], "nobody has chosen anything");
  for (let i = 1; i <= 10; i++) { dawai.choose({ ids: [`c${i}`] }); await time.pass(50); }
  assert.deepEqual(told(), []);
  await time.pass(300);
  assert.deepEqual(told(), ["c10"], "ten in quick succession are one");
  dawai.choose({ ids: ["c1"] });
  dawai.choose({ ids: ["c10"] });
  await time.pass(1000);
  assert.deepEqual(told(), ["c10"], "it's what it was");
  assert.deepEqual(asks(), [], "and no request");
  pretend.cut();
  await time.pass(2000);
  assert.deepEqual(told(), ["c10", "c10"], "dawai forgot it with the connection");
  pretend.opens("Another");
  await time.pass(3000);
  assert.deepEqual(told(), ["c10", "c10"], "in another song the same id is something else");
  pretend.takes = pretend.takes.filter((t) => t !== "chosen");
  pretend.cut();
  await time.pass(2000);
  dawai.choose({ ids: ["c1"] });
  await time.pass(1000);
  assert.equal(told().length, 2, "one that doesn't know it would end the connection");
});

test("volume: of a drag only the newest step goes once dawai has answered, and what it says is known", async () => {
  const { pretend, dawai, asks } = await start({ holding: true });
  assert.deepEqual(dawai.known().volume, { db: -24 });
  const steps = [-20, -15, -10, -5].map((to) => dawai.ask("volume", { to }));
  assert.deepEqual(asks().map((a) => (a as Asks["volume"]).to), [-20]);
  pretend.answer(1);
  await settled();
  pretend.answer(1);
  assert.deepEqual([await Promise.all(steps.map(outcome)), asks().map((a) => (a as Asks["volume"]).to)], [["done", "done", "done", "done"], [-20, -5]]);
  assert.deepEqual(dawai.known().volume, { db: -5, moved: true });
});

test("volume: no step goes later than the hand was there, whenever the connection broke, and then it's what dawai says", async () => {
  // Cut before the first got there, or after it did, with a newer one waiting. And one asked for in between.
  for (const deaf of [true, false]) {
    const { pretend, time, dawai, asks } = await start({ holding: true, deaf }), first = dawai.ask("volume", { to: -12 }), last = dawai.ask("volume", { to: 0 });
    pretend.cut();
    await settled();
    const between = dawai.ask("volume", { to: 0 });
    assert.deepEqual([await outcome(last), await outcome(between)], ["not made", "not made"]);
    Object.assign(pretend, { deaf: false, holding: false });
    await time.pass(3000);
    pretend.answer(); // the one that got there
    assert.equal(dawai.known().state, "on");
    assert.equal(await outcome(first), deaf ? "not made" : "done");
    assert.ok(!asks().some((a) => (a as Asks["volume"]).to === 0), "nothing louder is sent once it's back");
    assert.deepEqual(dawai.known().volume, pretend.volume);
  }
});

test("volume: connecting, coming back and closing ask for nothing", async () => {
  const { pretend, time, dawai, asks } = await start();
  pretend.cut();
  await time.pass(3000);
  dawai.close();
  await time.pass(3000);
  assert.deepEqual(asks(), []);
});

test("here: once as it connects if the person is at the window, then no more than every 30 seconds, and never kept for later", async () => {
  const { pretend, time, dawai, asks } = await start();
  assert.equal(pretend.here, 0, "nobody is at it");
  dawai.isAttended = () => true;
  pretend.cut();
  await settled();
  dawai.here();
  await time.pass(3000);
  assert.equal(pretend.here, 1, "at each new connection, and not once more for the press while it was gone");
  for (let i = 0; i < 26; i++) { await time.pass(1000); dawai.here(); }
  assert.equal(pretend.here, 1);
  await time.pass(60_000);
  assert.equal(pretend.here, 1, "nothing is said by a clock");
  dawai.here();
  dawai.here();
  assert.equal(pretend.here, 2);
  pretend.cut();
  await time.pass(3000);
  assert.equal(pretend.here, 3, "whatever was said before: it may be another dawai");
  dawai.isAttended = () => false;
  pretend.cut();
  await time.pass(3000);
  assert.equal(pretend.here, 3);
  assert.deepEqual(asks(), [], "it's no request");
  pretend.takes = pretend.takes.filter((t) => t !== "here");
  pretend.cut();
  await time.pass(3000);
  dawai.here();
  assert.equal(pretend.here, 3, "one that doesn't know it would end the connection");
});

test("after a “Save as” this window didn't ask for, it hears the open song's new number", async () => {
  const { pretend, dawai } = await start();
  pretend.say({ is: "song_number", song_number: 41 });
  assert.equal(dawai.known().song, 41);
});

test("a “Save as” is heard of by every window but the one that asked for it", async () => {
  const { pretend, dawai } = await start({ holding: true });
  void dawai.ask("save_as", { name: "Dusk" });
  await settled();
  pretend.holding = false;
  pretend.answer();
  await settled();
  assert.deepEqual([dawai.known().savedAs, dawai.known().music!.name], [undefined, "Dusk"]);
  // Somebody else's, also while this one waits for an answer of its own, and this person's from another window.
  pretend.holding = true;
  void dawai.ask("save_as", { name: "Never" });
  pretend.goesOn("a2", "Rain 2");
  assert.deepEqual([dawai.known().savedAs?.by, dawai.known().savedAs?.before.name], ["a2", "Dusk"]);
});

test("this person’s “Save as” from another window is heard of too", async () => {
  const { pretend, dawai } = await start();
  pretend.goesOn("p1", "Rain 2");
  await settled();
  assert.equal(dawai.known().savedAs?.name, "Rain 2");
});

test("an opening of a version is heard of by every window but the one that asked for it", async () => {
  const { pretend, dawai, time } = await start({ holding: true });
  void dawai.ask("open_version", { version: 2 });
  await settled();
  pretend.opensVersion("p1", { version: 2 }, []);
  assert.equal(dawai.known().versionOpened, undefined);
  pretend.opensVersion("a2", { version: 3, name: "Slower" }, []);
  assert.equal(dawai.known().versionOpened?.name, "Slower");
  pretend.holding = false;
  pretend.opens("Another");
  await time.pass(10_000);
  assert.equal(dawai.known().versionOpened, undefined, "its number is something else in another song");
});

test("an opening that waits says what’s to come, and any other change keeps its own words", () => {
  const waiting = { number: 7, who: "a2", title: "opened “Slower”", tracks: [], cue: false, asked: "bar", held: true, needs: [], loading: [] };
  const lines = comingOf([waiting, { ...waiting, number: 8, title: "added Rain" }], new Map(), { time: [] as never }, 0, 0, [], undefined, { is: "version_opened", change: 7, by: "a2", version: 3, name: "Slower" });
  assert.deepEqual(lines.map((c) => c.text), ["Open “Slower”", "added Rain"]);
});
