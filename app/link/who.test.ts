import assert from "node:assert/strict";
import { test } from "node:test";
import type { Happened } from "./dawai.ts";
import type { Edit, Fact, Id } from "./records.ts";
import { removedBy } from "./who.ts";

const clip = (id: Id) => ({ id, kind: "clip", in: "t1", name: "Rolling", loop: 4, from: 0, at: 0, for: 4 }) as const;
const by = (edit: number, who: string, did: Fact[], more: Partial<Happened> = {}): Happened => ({ change: { edit, after: edit - 1, who, date: 0, bar: 1, title: "", lines: [], undoes: [], did } satisfies Edit, ...more });

test("who removed something, also by undoing what made it", () => {
  const removed = by(7, "a2", [{ gone: clip("c1") }]), made = [{ made: clip("c1") }];
  assert.deepEqual(removedBy([by(8, "p1", [{ gone: clip("c2") }]), removed], "c1"), { who: "a2", number: 7 });
  assert.equal(removedBy([removed], "c3"), undefined);
  // It was brought back, and then removed again by redoing it.
  assert.equal(removedBy([{ ...removed, undone: { by: 9, who: "p1" } }], "c1"), undefined);
  assert.deepEqual(removedBy([{ ...removed, redone: 10 }], "c1"), { who: "a2", number: 10 });
  // Whoever undid it, not who had made it.
  assert.deepEqual(removedBy([by(5, "p1", made, { undone: { by: 6, who: "a3" } })], "c1"), { who: "a3", number: 6 });
  assert.equal(removedBy([by(5, "p1", made)], "c1"), undefined);
});
