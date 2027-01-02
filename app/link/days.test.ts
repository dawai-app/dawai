import assert from "node:assert/strict";
import { test } from "node:test";
import { byDay, dayMade } from "../views/days.ts";

const now = new Date(2026, 11, 24, 0, 30), at = (year: number, month: number, day: number, hour = 12) => new Date(year, month - 1, day, hour).getTime();
const days = (...dates: (number | undefined)[]) => byDay(dates.map((date) => ({ date })), now).map((l) => l.day?.name);

test("a list says each day before today once, above its first line", () => {
  assert.deepEqual(days(at(2026, 12, 24, 0), at(2026, 12, 23, 23), at(2026, 12, 23, 1), at(2026, 12, 22), at(2026, 12, 22, 0), at(2025, 12, 31)), [undefined, "Yesterday", undefined, "Tuesday 22 December", undefined, "Wednesday 31 December 2025"]);
  assert.deepEqual(days(at(2026, 12, 24, 0), undefined), [undefined, undefined], "all from today looks as it always did");
  assert.deepEqual(byDay([], now), []);
});

test("one without a date, or later than the one above it, is of the same day", () => {
  assert.deepEqual(days(undefined, at(2026, 12, 25), at(2026, 12, 23), undefined, at(2026, 12, 24, 0), at(2026, 12, 23), at(2026, 12, 21)), [undefined, undefined, "Yesterday", undefined, undefined, undefined, "Monday 21 December"]);
});

test("yesterday is a day in the calendar, also where a day has 23 or 25 hours", () => {
  for (const [month, day] of [[3, 30], [10, 26]] as const) {
    assert.equal(byDay([{ date: at(2026, month, day - 1, 0) }], new Date(2026, month - 1, day, 23))[0]!.day?.name, "Yesterday");
  }
});

test("when something was made has its year only if that's more than ten months ago", () => {
  assert.deepEqual([at(2026, 12, 23), at(2026, 2, 24), at(2026, 2, 23), at(2025, 12, 28)].map((when) => dayMade(when, now)), ["Yesterday", "24 Feb", "23 Feb 2026", "28 Dec 2025"]);
  assert.equal(dayMade(at(2026, 12, 28), new Date(2027, 0, 2)), "28 Dec");
});
