// The notes of a loop as they're heard. No drawing here, so tests can read it without a browser.
import type { Note } from "./draw.tsx";

const cut = new WeakMap<Note[], { every: number; notes: Note[] }>();
/** The notes of a loop that long, as they're heard: each ends where the loop does, and none starts after it. It's the same
 *  list until the notes or the loop change. */
export function heard(notes: Note[], every: number) {
  const was = cut.get(notes);
  if (was?.every === every) return was.notes;
  const fits = notes.every((n) => n.at + n.long <= every);
  const now = fits ? notes : notes.filter((n) => n.at < every).map((n) => (n.at + n.long <= every ? n : { ...n, long: every - n.at }));
  cut.set(notes, { every, notes: now });
  return now;
}
