// Racks in the window: what dawai's records come to on screen, and what their menu asks for.
import assert from "node:assert/strict";
import { test } from "node:test";
import { channels, type Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import type { Id } from "./records.ts";
import { NODES, racked } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start() {
  const ids = racked(), pretend = new Pretend(ids.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").map(({ ask: _, ...a }) => a);
  const music = () => dawai.known().music!, track = (id: Id) => channels(music()).find((t) => t.id === id)!;
  return { pretend, dawai, act, asked, said, music, track, ids };
}

test("a rack has its devices and its knobs, and only the song's macros are pinned", async () => {
  const { music, track, ids } = await start();
  assert.deepEqual(music().macros.map((m) => m.name), ["Energy"]);
  assert.deepEqual(music().racks!.map((r) => [r.name, r.track, r.knobs.map((k) => [k.name, k.text, k.links.length])]), [["Kit glue", ids.drums, []], ["Growl", ids.bass, [["Dirt", "52 %", 1], ["Space", "35 %", 0]]]]);
  assert.deepEqual(track(ids.bass).nodes.map((n) => [n.name, n.rack]), [["Saw", undefined], ["Filter", undefined], ["EQ", ids.growl], ["Echo", ids.growl], ["Duck", undefined]]);
  // What's in a Notes box is in the box's rack.
  assert.deepEqual(track(ids.drums).nodes.map((n) => [n.name, n.rack]), [["Kit", ids.glue], ["Kick", ids.glue], ["Press", ids.glue]]);
  assert.equal(track(ids.bass).nodes[2]!.settings[0]!.movedBy, "Dirt");
});

test("a rack is removed with all that's in it, duplicated and renamed", async () => {
  const { pretend, act, asked, said, ids } = await start(), gone = (id: Id) => ({ gone: pretend.song.get(id)! });
  pretend.acts = { did: [ids.box, ids.press, ids.glue].map(gone) };
  await act.rack!(ids.glue, "remove");
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "take_out_rack", id: ids.glue }] });
  assert.equal(said.at(-1)!.text, "Removed Kit glue and the 3 devices in it.");
  pretend.acts = { did: [{ made: { id: "k900", kind: "rack", in: ids.bass, name: "Growl 2" } }], ids: { "?copy": "k900" }, outcome: { turned_down: [{ id: "k900", by: 6 }] } };
  assert.equal(await act.rack!(ids.growl, "duplicate"), "k900");
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "copy_rack", as: "?copy", id: ids.growl }] });
  assert.equal(said.at(-1)!.text, "Duplicated Growl as Growl 2. The copy was turned down 6 dB.");
  await act.renameRack!(ids.growl, "Snarl");
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ set: ids.growl, field: "name", now: "Snarl" }] });
});

test("what stays of an old rack for another track is said, and the new sound doesn't go through it", async () => {
  const { pretend, act, said, ids } = await start(), made = { made: { id: "k901" as Id, kind: "rack" as const, in: ids.drums, name: "Boom" } };
  pretend.acts = { did: [{ gone: pretend.song.get(ids.box)! }, made], ids: { "?new": "k901" } };
  await act.addSound!({ saved: 1, name: "Boom", sort: "instrument" }, ids.drums, true);
  assert.equal(said.at(-1)!.text, "Drums now plays Boom. Press stays, as another track goes through it.");
});

test("a copy of a rack's device stays in the rack", async () => {
  const { pretend, act, asked, ids } = await start();
  const copied = async (track: Id, node: Id) => {
    pretend.acts = { did: [], ids: {} };
    await act.box(track, node, "duplicate");
    return (asked().at(-1) as { steps: { in?: Id }[] }).steps[0]!.in;
  };
  // The last effect's copy would land after the rack. Any other effect's is between two of its own already.
  assert.deepEqual([await copied(ids.bass, ids.echo), await copied(ids.bass, ids.eq), await copied(ids.bass, ids.filter)], [ids.growl, undefined, undefined]);
  assert.equal(await copied(ids.drums, ids.box), ids.glue);
});

test("a device that's moved out of its rack says which knob lost it", async () => {
  const { pretend, act, said, ids } = await start(), cable = [...pretend.song.values()].find((x) => x.kind === "cable" && x.from === ids.dirt)!;
  pretend.acts = { did: [{ gone: cable }], outcome: { cleared: [{ id: cable.id }] } };
  await act.box(ids.bass, ids.eq, "earlier");
  assert.equal(said.at(-1)!.text, "Moved EQ. Dirt no longer moves EQ bass.");
});

test("a rack's new knob takes its name from the first thing it's mapped to", async () => {
  const { pretend, act, asked, said, music, ids } = await start(), knob = "n901" as Id;
  pretend.acts = { did: [{ made: { id: knob, kind: "node", in: ids.bass, is: "macro", name: "Knob 1", on: true, rack: ids.growl } }], ids: { "?knob": knob } };
  assert.equal(await act.addKnob(ids.growl), knob);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "add_macro", as: "?knob", in: ids.growl, name: "Knob 1" }] });
  await act.connectMacro(knob, { box: ids.filter, setting: "cutoff" });
  assert.deepEqual((asked().at(-1) as { steps: object[] }).steps.at(-1), { set: knob, field: "name", now: "Cutoff" });
  assert.match(said.at(-1)!.text, /^Cutoff moves .*cutoff\.$/i);
  // It has its name now: the next thing doesn't change it.
  await act.connectMacro(knob, { box: ids.eq, setting: "bass" });
  assert.equal((asked().at(-1) as { steps: object[] }).steps.length, 1);
  assert.equal(music().racks!.find((r) => r.id === ids.growl)!.knobs.find((k) => k.id === knob)!.name, "Cutoff");
});

test("a name that's taken on the track gets a number", async () => {
  const { pretend, act, asked, ids } = await start(), knob = "n901" as Id;
  await act.renameRack!(ids.growl, "cutoff");
  pretend.acts = { did: [{ made: { id: knob, kind: "node", in: ids.bass, is: "macro", name: "Knob 2", on: true, rack: ids.growl } }], ids: { "?knob": knob } };
  await act.addKnob(ids.growl);
  await act.connectMacro(knob, { box: ids.filter, setting: "cutoff" });
  assert.deepEqual((asked().at(-1) as { steps: object[] }).steps.at(-1), { set: knob, field: "name", now: "Cutoff 2" });
});

test("devices are grouped into a rack, a Notes box's as the whole box", async () => {
  const { pretend, act, asked, said, ids } = await start();
  pretend.acts = { did: [{ made: { id: "k900", kind: "rack", in: ids.bass, name: "Rack" } }], ids: { "?rack": "k900" } };
  assert.equal(await act.group!([ids.saw, ids.filter]), "k900");
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "group", as: "?rack", nodes: [ids.saw, ids.filter] }] });
  assert.equal(said.at(-1)!.text, "2 devices grouped into a rack.");
  await act.group!([ids.filter]);
  assert.equal(said.at(-1)!.text, "Filter grouped into a rack.");
  const before = asked().length;
  await act.group!([]);
  assert.equal(asked().length, before);
  assert.equal(said.at(-1)!.text, "Select devices first: Shift-click them.");
});

test("ungrouping says which knobs aren't pinned any more, and a knob that's left stands on the track", async () => {
  const { pretend, dawai, act, said, music, track, ids } = await start();
  pretend.by("a1", { set: ids.dirt, field: "pinned", now: true });
  await settled();
  assert.deepEqual(music().macros.map((m) => m.name).sort(), ["Dirt", "Energy"]);
  const cleared = (id: Id, field: string, was: unknown) => ({ set: id, field, was, now: undefined });
  const gone = (id: Id) => ({ gone: pretend.song.get(id)! });
  pretend.acts = { did: [cleared(ids.dirt, "pinned", true), ...[ids.dirt, ids.eq, ids.echo].map((id) => cleared(id, "rack", ids.growl)), gone(ids.space), gone(ids.growl)] as never };
  assert.equal(await act.rack!(ids.growl, "ungroup"), ids.eq);
  assert.equal(said.at(-1)!.text, "Ungrouped Growl. Dirt isn’t pinned any more.");
  await settled();
  assert.ok(dawai.known().happened.some((h) => h.change.title === "ungrouped Growl"), "History's words are dawai's own, not a count");
  assert.deepEqual(music().macros.map((m) => m.name), ["Energy"]);
  assert.deepEqual(track(ids.bass).controls.map((k) => [k.name, k.is, k.settings.length, k.moves && track(ids.bass).nodes[k.moves.node]!.name]), [["Dirt", "macro", 1, "EQ"]]);
});
