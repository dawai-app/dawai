// Runs all the screen tests, for checks/full/look and `npm run screens`. `node --test` starts the files by name. Then three of
// the longest come last, and everything else has to wait for them: that took a quarter longer.
import { readdirSync } from "node:fs";
import { availableParallelism } from "node:os";
import { Readable } from "node:stream";
import { run } from "node:test";
import { spec, type TestEvent } from "node:test/reporters";
import { fileURLToPath } from "node:url";
import { serve } from "./open.ts";
import times from "./times.ts";

/** Those that take longest, the longest first. When this isn't true any more, nothing is missed and it only takes longer: the
 *  note at the end says how long each took. */
const FIRST = ["views", "states", "more-states", "goes", "racks", "notes", "pretend", "doing", "speed", "moved-tempo", "lowmixer", "automation", "connect", "sounds", "trouble", "window"];

/** So many files at once, each with a browser of its own that has up to five pages open. A check should leave 4 GB of Docker's
 *  14 free (#867). Measured on 24 December 2026, each by itself: nine files took 7.6 GB and 46 s, five 5.3 GB and 52 s, four
 *  4.8 GB and 60 s, three 4.2 GB and 78 s. Before a check nearly 12 GB are free, so there's room for five. Back to four if a
 *  full check leaves less than 4 GB, or if a screen test runs out of time in the first five groups after this. */
const AT_ONCE = 5;

const here = fileURLToPath(new URL(".", import.meta.url)), end = ".test.ts";
const all = readdirSync(here, { recursive: true, encoding: "utf8" }).filter((file) => file.endsWith(end)).map((file) => file.slice(0, -end.length)).sort();
const gone = FIRST.filter((name) => !all.includes(name));
if (gone.length) throw new Error(`There's no ${gone.join(", ")}${end} any more. Take it out of FIRST in gallery/run.ts.`);
const order = [...FIRST, ...all.filter((name) => !FIRST.includes(name))];

/** On GitHub two computers run half of the files each: `./check` says which in SCREENS_HALF. They're dealt out like cards, 1 2 2 1,
 *  so both get as many of the longest, and a new file is in one of them by itself. */
const halves = [0, 1].map((half) => order.filter((_, i) => Number(i % 4 === 1 || i % 4 === 2) === half));
// Each computer sees that the two are every file once: one in neither would never run, and nobody would notice.
const dealt = halves.flat().sort(), wrong = all.filter((name) => dealt.filter((x) => x === name).length !== 1);
if (wrong.length || dealt.length !== all.length) throw new Error(`Not in exactly one half of the screen tests: ${wrong.join(", ")}. See gallery/run.ts.`);
const half = process.env.SCREENS_HALF;
if (half !== undefined && half !== "1" && half !== "2") throw new Error(`SCREENS_HALF is 1 or 2, not “${half}”.`);
const mine = half ? halves[Number(half) - 1]! : order;
if (!mine.length) throw new Error("There are no screen tests to run.");
const files = mine.map((name) => here + name + end);

const built = process.env.DAWAI_GALLERY, server = built ? await serve(built) : undefined;
if (server) process.env.DAWAI_GALLERY_AT = server.resolvedUrls!.local[0]!; // every file's own process gets it

// By itself Node leaves one processor free, so with two, as on GitHub, only one file would run at a time.
const events: AsyncIterable<TestEvent> = run({ files, concurrency: Math.max(2, Math.min(AT_ONCE, availableParallelism() - 1)) }), seen: TestEvent[] = [];
process.exitCode = 1; // until all of it has passed
async function* kept() {
  for await (const event of events) {
    seen.push(event);
    yield event;
  }
}
for await (const text of Readable.from(kept()).compose(new spec())) process.stdout.write(text);
for await (const text of times(seen)) process.stdout.write(text);
if (half) console.log(`Note: this was half ${half} of the screen tests, ${files.length} of ${all.length} files.`);
// One whose file ends early fails too, and so does the whole if a file said nothing at all.
const done = new Set(seen.flatMap((event) => (event.type === "test:summary" && event.data.file ? [event.data.file] : [])));
if (files.every((file) => done.has(file)) && !seen.some((event) => event.type === "test:fail")) process.exitCode = 0;
await server?.close();
