// Runs all the screen tests, for checks/full/look and `npm run screens`. `node --test` starts the files by name. Then three of
// the longest come last, and everything else has to wait for them: that took a quarter longer.
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { run } from "node:test";
import { spec, type TestEvent } from "node:test/reporters";
import { fileURLToPath } from "node:url";
import { serve } from "./open.ts";
import times from "./times.ts";

/** Those that take longest, the longest first. When this isn't true any more, nothing is missed and it only takes longer: the
 *  note at the end says how long each took. */
const FIRST = ["states", "more-states", "views", "doing", "speed", "notes", "window", "pretend", "trouble", "still", "clips", "gallery", "connect", "saving", "loop"];

/** So many files at once, each with a browser of its own that has up to five pages open. A check should leave 4 GB of Docker's
 *  14 free (#867). Measured on 24 December 2026, each by itself: nine files took 7.6 GB and 46 s, five 5.3 GB and 52 s, four
 *  4.8 GB and 60 s, three 4.2 GB and 78 s. Before a check nearly 12 GB are free, so there's room for five. Back to four if a
 *  full check leaves less than 4 GB, or if a screen test runs out of time in the first five groups after this. */
const AT_ONCE = 5;

const here = fileURLToPath(new URL(".", import.meta.url)), end = ".test.ts";
const all = readdirSync(here).filter((file) => file.endsWith(end)).map((file) => file.slice(0, -end.length)).sort();
const gone = FIRST.filter((name) => !all.includes(name));
if (gone.length) throw new Error(`There's no ${gone.join(", ")}${end} any more. Take it out of FIRST in gallery/run.ts.`);
const files = [...FIRST, ...all.filter((name) => !FIRST.includes(name))].map((name) => here + name + end);

const built = process.env.DAWAI_GALLERY, server = built ? await serve(built) : undefined;
if (server) process.env.DAWAI_GALLERY_AT = server.resolvedUrls!.local[0]!; // every file's own process gets it

// The files use much the same code, Playwright above all: the first ones keep it compiled for the rest.
const compiled = mkdtempSync(join(tmpdir(), "dawai-compiled-"));
process.env.NODE_COMPILE_CACHE = compiled;

// One for each processor. By itself Node leaves one free, but a good part of a file is waiting for the page.
const events: AsyncIterable<TestEvent> = run({ files, concurrency: Math.max(2, Math.min(AT_ONCE, availableParallelism())) }), seen: TestEvent[] = [];
process.exitCode = 1; // until all of it has passed
async function* kept() {
  for await (const event of events) {
    seen.push(event);
    yield event;
  }
}
for await (const text of Readable.from(kept()).compose(new spec())) process.stdout.write(text);
for await (const text of times(seen)) process.stdout.write(text);
// One whose file ends early fails too, and so does the whole if a file said nothing at all.
const done = new Set(seen.flatMap((event) => (event.type === "test:summary" && event.data.file ? [event.data.file] : [])));
if (files.every((file) => done.has(file)) && !seen.some((event) => event.type === "test:fail")) process.exitCode = 0;
await server?.close();
rmSync(compiled, { recursive: true });
