// What the notices say of tracks that are deleted or duplicated.
import assert from "node:assert/strict";
import { test } from "node:test";
import { deleted, duplicated } from "./tracks.ts";

test("the notices: only the parts that are true", () => {
  assert.equal(deleted("Kick", 0, [], []), "Deleted Kick.");
  assert.equal(deleted("Kick", 1, ["Bass"], []), "Deleted Kick and its clip. Bass lost its trigger.");
  assert.equal(deleted("Kick", 6, ["Bass", "Chords"], ["Hats"]), "Deleted Kick and its 6 clips. Bass and Chords lost their trigger. Hats now goes nowhere, so it’s silent.");
  assert.equal(duplicated("Bass", "Bass 2", []), "Duplicated Bass as Bass 2.");
  assert.equal(duplicated("Bass", "Bass 2", ["Hat variations"]), "Duplicated Bass as Bass 2. Its player, Hat variations, wasn’t copied.");
  assert.equal(duplicated("Bass", "Bass 2", ["One", "Two"]), "Duplicated Bass as Bass 2. Its 2 players weren’t copied.");
});
