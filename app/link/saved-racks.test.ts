import assert from "node:assert/strict";
import { test } from "node:test";
import { savedSays } from "./saved-racks.ts";

test("what's said of a saved rack names what couldn't come along, and counts more than two", () => {
  const kick = { is: "sidechain", name: "Kick" } as const, energy = { is: "control", name: "Energy" } as const;
  assert.equal(savedSays("Growl", undefined), "Saved Growl to the browser.");
  assert.equal(savedSays("Growl", undefined, [kick]), "Saved Growl to the browser, without its sidechain from Kick.");
  assert.equal(savedSays("Growl", undefined, [kick, energy]), "Saved Growl to the browser, without its sidechain from Kick and its connection to Energy.");
  assert.equal(savedSays("Growl", undefined, [kick, energy, kick]), "Saved Growl to the browser, without 3 connections to the rest of the song.");
  assert.equal(savedSays("Growl 2", "Growl"), "Saved as Growl 2. Growl was there already.");
});
