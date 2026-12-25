// Which tracks the stems form says will get a file.
import assert from "node:assert/strict";
import { test } from "node:test";
import { stemsOf } from "./exports.ts";

test("a muted, silent or unconnected track gets no file, and one that goes to another track is in that one's", () => {
  const track = (id: string, name: string, more: object = {}) => ({ id, name, placed: [{}], ...more });
  const tracks = [track("t1", "Drums"), track("t2", "Hats", { muted: true }), track("t3", "Perc"), track("t4", "Room", { placed: [] }), track("t5", "Empty", { placed: [] }), track("t6", "Loose")];
  const nodes: Record<string, { in: string }> = { n1: { in: "t1" }, n2: { in: "n1" }, n3: { in: "t3" } };
  const cables = [["n2", "main"], ["t2", "main"], ["n3", "t4"], ["t4", "main"], ["t5", "main"], ["n1", "n2"]].map(([from, to]) => ({ from, to }));
  const song = { all: () => cables, is: (id: string, kind: string) => (kind === "node" ? nodes[id] : tracks.find((t) => t.id === id)) };
  assert.deepEqual(stemsOf({ song, known: () => ({ music: { tracks } }) } as unknown as Parameters<typeof stemsOf>[0]), {
    files: 2, // Drums, and Room with what Perc sends it
    without: [{ name: "Hats", why: "muted" }, { name: "Perc", why: "in", into: ["Room"] }, { name: "Empty", why: "silent" }, { name: "Loose", why: "nowhere" }],
  });
});
