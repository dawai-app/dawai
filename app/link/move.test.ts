import assert from "node:assert/strict";
import { test } from "node:test";
import { arrived } from "./boxes.ts";

test("what's said of a device on another track: only what couldn't have been expected", () => {
  const quiet = "quieter so it isn’t suddenly loud.";
  assert.equal(arrived("Clap", "Clap", "Bass", 6.2, []), `Clap is on Bass now, 6 dB ${quiet}`);
  assert.equal(arrived("Clap", "Clap 2", "Bass", 6, []), `Clap is on Bass now, as Clap 2, 6 dB ${quiet}`);
  assert.equal(arrived("Filter", "Filter 2", "Bass", 0, []), "Filter is on Bass now, as Filter 2.");
  assert.equal(arrived("Filter", "Filter", "Bass", 0.9, []), undefined);
  assert.equal(arrived("Filter", "Filter", "Bass", 0, ["Envelope no longer moves Filter cutoff."]), "Filter is on Bass now. Envelope no longer moves Filter cutoff.");
});
