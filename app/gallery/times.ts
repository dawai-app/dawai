// For checks/full/look: after the screen tests, how long each file took and which tests took longest. Each test's own time is in
// what `npm run screens` prints. Files run side by side, so the check takes at least as long as the longest one.
import { basename } from "node:path";
import type { TestEvent } from "node:test/reporters";

const MOST = 10;
const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`;

/** The longest first. */
const longest = (all: ReadonlyMap<string, number>, most = all.size) =>
  [...all].sort(([, a], [, b]) => b - a).slice(0, most).map(([name, ms]) => `${name} ${seconds(ms)}`).join("; ");

export default async function* times(events: AsyncIterable<TestEvent> | Iterable<TestEvent>) {
  let ran = 0;
  const files = new Map<string, number>(), tests = new Map<string, number>();
  for await (const { type, data } of events) {
    if (type === "test:summary" && data.file) files.set(basename(data.file), data.duration_ms);
    if (type === "test:pass" && !data.skip && !data.todo) ran++;
    // Only the outer ones: a test inside another counts in it already.
    if (type === "test:pass" && data.nesting === 0) tests.set(`“${data.name}”`, data.details.duration_ms);
  }
  const sum = [...files.values()].reduce((a, b) => a + b, 0);
  yield `Note: ${ran} screen tests passed, those inside another counted too. Each file by itself, ${seconds(sum)} together: ${longest(files)}.\nNote: the tests that took longest: ${longest(tests, MOST)}.\n`;
}
