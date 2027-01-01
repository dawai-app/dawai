// What the notices say of tracks that are deleted or duplicated.
import assert from "node:assert/strict";
import { test } from "node:test";
import { deleted, duplicated, used } from "./tracks.ts";

test("the notices: only the parts that are true", () => {
  assert.equal(deleted("Kick", 0, [], []), "Removed Kick.");
  assert.equal(deleted("Kick", 1, ["Bass"], []), "Removed Kick and its clip. Bass lost its sidechain.");
  assert.equal(deleted("Kick", 6, ["Bass", "Chords"], ["Hats"]), "Removed Kick and its 6 clips. Bass and Chords lost their sidechain. Hats now goes nowhere, so it’s silent.");
  assert.equal(duplicated("Bass", "Bass 2", []), "Duplicated Bass as Bass 2.");
  assert.equal(duplicated("Bass", "Bass 2", ["Hat variations"]), "Duplicated Bass as Bass 2. Its player, Hat variations, wasn’t copied.");
  assert.equal(duplicated("Bass", "Bass 2", ["One", "Two"]), "Duplicated Bass as Bass 2. Its 2 players weren’t copied.");
});

test("another sound on a track: what it goes through, what went, and what isn't heard", () => {
  const plain = { effects: 0, went: [], lost: [], only: [] };
  assert.equal(used("Bass", "Saw", plain), "Bass now plays Saw.");
  assert.equal(used("Bass", "Saw", { ...plain, effects: 1 }), "Bass now plays Saw, through the effect it had.");
  assert.equal(used("Bass", "Saw", { ...plain, effects: 2, lost: ["Pad's Compressor"] }), "Bass now plays Saw, through the effects it had. Pad's Compressor lost its sidechain.");
  assert.equal(used("Bass", "Clap", { ...plain, went: ["Dirt", "Wobble"], only: ["D♯2"] }), "Bass now plays Clap. Dirt and Wobble went with the old sound. Clap only plays D♯2, so some of Bass’s notes are silent.");
  assert.equal(used("Bass", "Growl", { ...plain, effects: 1, stayed: ["Glue", "Dirt"] }), "Bass now plays Growl, through the effect it had. Glue and Dirt stay, as another track goes through them.");
  assert.equal(used("Bass", "Growl", { ...plain, stayed: ["Glue", "Dirt", "EQ", "Echo"], through: 2 }), "Bass now plays Growl. Glue, Dirt and 2 more stay, as other tracks go through them.");
  assert.equal(used("Bass", "Noise", { ...plain, only: ["D2"], all: true }), "Bass now plays Noise. Noise only plays D2, so Bass’s notes are silent.");
});
