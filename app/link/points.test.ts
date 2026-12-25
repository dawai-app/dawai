// Copying points of automation and putting them down: what's asked of dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES, Writing } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));
const TICK = 1 / 960;
type Stretch = { do: string; from: number; until: number; within?: number; points: { at: number; value: number; then: string }[] };

/** A cutoff line with a jump on the bass, and on the lead a filter and a level without one. */
async function start() {
  const w = new Writing(), bass = w.track("Bass", 1), lead = w.track("Lead", 2);
  const filter = w.node(bass.track, "filter"), other = w.node(lead.track, "filter");
  const curve = w.add("curve", "v", { node: filter, setting: "cutoff" });
  const ids = [[8, 1600, "line"], [12, 200, "hold"], [12 + TICK, 3000, "line"]].map(([at, value, then]) => w.add("point", "p", { in: curve, at, value, then }));
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.flatMap((m) => (m.is === "edit" ? [(m as Extract<Ask, { is: "edit" }>).steps] : []));
  const copied = act.takePoints({ id: `${filter} cutoff` }, [ids[2]!, ids[0]!, ids[1]!])!;
  return { pretend, act, said, asked, copied, filter, other, level: lead.level, ids, curve };
}

test("into the same setting on another track values stay exact and a jump stays a jump; into another setting the points keep their height", async () => {
  const { pretend, act, asked, copied, other, level } = await start();
  pretend.acts = { did: [] };
  await act.pastePoints({ id: `${other} cutoff` }, copied, 32);
  pretend.acts = { did: [] };
  await act.pastePoints({ id: `${level} pan` }, copied, 32);
  const [[same], [into]] = asked() as unknown as [[Stretch], [Stretch]];
  assert.deepEqual([same!.do, same!.from, same!.until, "within" in same!], ["replace_stretch", 32, 36 + 2 * TICK, false]);
  assert.deepEqual(same!.points, [{ at: 32, value: 1600, then: "line" }, { at: 36, value: 200, then: "hold" }, { at: 36 + TICK, value: 3000, then: "line" }]);
  // 1600 Hz of 20 Hz to 20 kHz is 0.634 of the way, which on a pan of -100 to 100 is 27.
  assert.deepEqual(into!.points.map((p) => [p.at, Math.round(p.value)]), [[32, 27], [36, -33], [36 + TICK, 45]]);
});

test("one point is put by itself, the new ones are found by where they are, and nothing to paste says so", async () => {
  const { pretend, act, asked, said, copied, filter, ids, curve } = await start();
  pretend.acts = { did: [{ made: { id: "p900", kind: "point", in: curve, at: 20, value: 1600, then: "line" } as never }] };
  assert.deepEqual(await act.pastePoints({ id: `${filter} cutoff` }, act.takePoints({ id: `${filter} cutoff` }, [ids[0]!])!, 20), ["p900"]);
  assert.deepEqual(asked(), [[{ do: "put_points", node: filter, setting: "cutoff", points: [{ at: 20, value: 1600, then: "line" }] }]]);
  await act.pastePoints({ id: `${filter} cutoff` }, { ...copied, points: [] }, 4);
  assert.deepEqual([asked().length, said.at(-1)!.text], [1, "Nothing was pasted. The points would be past the clip’s end."]);
});
