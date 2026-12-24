// What a meter shows: up with a louder sound at once, and down slowly, so that short hits don't flicker. By time and not by
// frames, so it looks the same on every screen. Times are in milliseconds, levels 0 to 1 of the meter's whole length.

/** How long the bar and the thin line at the loudest moment take to fall the whole length, and how long the line stays first. */
const BAR = 800, LINE = 1400, STAYS = 900;
/** With longer than this between two frames, such as in a hidden window, nobody saw it fall: it shows what's true now. */
const GAP = 250;

export interface Shown {
  bar: number;
  peak: number;
  until: number; // the thin line stays until then
  at: number; // when this was
}

/** Nothing has been shown, so the next shows what it reads. */
export const EMPTY: Shown = { bar: 0, peak: 0, until: 0, at: -Infinity };

/** For a meter that nobody can read any more, such as after the connection is lost: it's empty at once. */
export const gone = () => 0;

/** What's shown at `now`, when the meter reads `v` and `was` was shown last. */
export function falls(was: Shown, v: number, now: number): Shown {
  const since = now - was.at;
  if (since > GAP) return { bar: v, peak: v, until: now + STAYS, at: now };
  const bar = Math.max(v, was.bar - since / BAR);
  if (v >= was.peak) return { bar, peak: v, until: now + STAYS, at: now };
  const past = Math.max(0, Math.min(since, now - was.until));
  return { bar, peak: Math.max(v, was.peak - past / LINE), until: was.until, at: now };
}
