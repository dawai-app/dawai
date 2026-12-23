// For checks/full/look: after the screen tests, which files and which tests took longest. Each test's own time is in
// what `npm run screens` prints. Files run side by side, so the check takes at least as long as the longest one.
import { basename } from "node:path";
import type { TestEvent } from "node:test/reporters";

const MOST = 10;
const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`;

/** The longest first. */
const longest = (all: ReadonlyMap<string, number>) =>
  [...all].sort(([, a], [, b]) => b - a).slice(0, MOST).map(([name, ms]) => `${name} ${seconds(ms)}`).join("; ");

export default async function* times(events: AsyncIterable<TestEvent>) {
  const files = new Map<string, number>(), tests = new Map<string, number>();
  for await (const { type, data } of events) {
    if (type === "test:summary" && data.file) files.set(basename(data.file), data.duration_ms);
    // Only the outer ones: a test inside another counts in it already.
    if (type === "test:pass" && data.nesting === 0) tests.set(`“${data.name}”`, data.details.duration_ms);
  }
  yield `Note: the screen tests' files that took longest: ${longest(files)}.\nNote: the tests that took longest: ${longest(tests)}.\n`;
}
