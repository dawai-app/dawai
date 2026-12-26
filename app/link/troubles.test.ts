import assert from "node:assert/strict";
import { test } from "node:test";
import { inWords } from "./troubles.ts";

const now = new Date(2026, 11, 26, 9), after = (year: number, month: number, day: number) => inWords({ what: "end_lost", after: new Date(year, month - 1, day, 14, 32).getTime() }, [], now);

test("what's missing comes first, from when it is if that's known", () => {
  const rest = " can’t be read, and is missing. The rest is here. What couldn’t be read is kept in the song’s folder.";
  assert.equal(after(2026, 12, 22), `What was done after 14:32 on 22 December${rest}`);
  assert.equal(after(2025, 12, 22), `What was done after 14:32 on 22 December 2025${rest}`);
  assert.equal(after(2026, 12, 26), `What was done after 14:32 today${rest}`);
  assert.match(inWords({ what: "end_lost" }, [], now)!, /^The last changes to this song can’t be read, and are missing\. The rest is here\./);
});

test("it never says that all of a song is here while its last changes are missing", () => {
  const oldest = { what: "oldest_lost" } as const;
  assert.match(inWords(oldest, [oldest])!, /^This song is all here\./);
  assert.doesNotMatch(inWords(oldest, [oldest, { what: "end_lost" }])!, /all here/);
});

test("one from a newer dawai is left alone", () => {
  assert.equal(inWords({ what: "eaten" } as never, []), undefined);
});
