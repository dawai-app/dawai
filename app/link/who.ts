// Who did something, from what has happened.
import type { Known } from "./dawai.ts";

/** Who removed a thing, by their id, and the number to undo for having it back. Undoing what made it removes it too. Nothing if
 *  it's not known: of a group of changes only the newest is kept, and of those from before this window opened not what they did. */
export function removedBy(happened: Known["happened"], id: string): { who: string; number: number } | undefined {
  for (const { change, undone, redone } of happened) {
    for (const f of change.did ?? []) {
      if (undone ? "made" in f && f.made.id === id : "gone" in f && f.gone.id === id) return undone ? { who: undone.who, number: undone.by } : { who: change.who, number: redone ?? change.edit };
    }
  }
  return undefined;
}
