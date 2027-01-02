// Why an undo or a redo couldn't be done, and where to see what's in the way. dawai says both: nothing is worked out here.
import type { Way } from "../views/model.ts";
import type { Dawai, Happened } from "./dawai.ts";
import type { Ref, Refused } from "./messages.ts";
import { peopleOf, placeOf, Shapes } from "./now.ts";
import type { Id } from "./records.ts";
import { signs } from "./units.ts";

/** dawai's `fix` can name a change by its number, which nobody sees. So it's left out where there's a button to it instead. */
export const sayable = (why: Refused) => (why.causes?.some((c) => c.number !== undefined) ? { wrong: why.wrong } : why);

/** What to do about an undo or a redo that a later change is in the way of, where there's a button to its line. Said away
 *  from History, it says where to go, since Cmd Z would take back the person's newest change, which by then is the undo of
 *  the other one. `then`: what the button on the refused change's line does. Without it, it's said on that line. */
export const todo = ({ why }: Refused, ways: readonly Way[], then?: "Undo" | "Redo") =>
  why === "already_undone" || !ways.some((w) => w.line !== undefined) ? ""
    : then ? ` In History, undo that first, then ${then === "Redo" ? "redo " : ""}this one.` : " Undo that first.";

/** What's said of a change in What's happened, after the name of whoever did it. */
export const lineOf = (h: Happened) => signs(h.together ?? h.change.called ?? h.change.title);
/** The lines that a change is about: its own, or that of what it undid or brought back. */
export const linesWith = (happened: readonly Happened[], n: number) => happened.filter((h) => h.change.edit === n || h.redone === n || h.undone?.by === n);

/** One way to each change that's in the way, and to each thing in the song that's there without one. None for what the window
 *  has no line or thing for. */
export function waysTo({ causes = [] }: Refused, dawai: Dawai): Way[] {
  const { happened, people, you, music, history } = dawai.known(), who = peopleOf({ people, you }, new Shapes()); // only for the names
  const seen = new Set<number | string>();
  return causes.flatMap((c): Way[] => {
    const key = c.number ?? c.id;
    if (key === undefined || seen.has(key)) return [];
    seen.add(key);
    const person = c.who === undefined ? undefined : who.get(c.who), by = person ? `, by ${person.shape === 0 ? "you" : person.name}` : "";
    const name = c.name && signs(c.name);
    if (c.number !== undefined) {
      const n = c.number;
      // Its line is of the change itself, of its redo or its undo, or else of the group that it's one of.
      const h = linesWith(happened, n)[0]
        ?? happened.find(({ change: g }) => g.group && g.who === c.who && g.group.first <= n && n <= g.edit);
      const title = h && lineOf(h);
      if (h) return [{ text: `${name || title}${by}`, line: String(h.change.edit) }];
      // One from before the oldest line can be asked for.
      return history.more && n < (happened.at(-1)?.change.edit ?? 0) ? [{ text: `${name || "An earlier change"}${by}`, line: String(n) }] : [];
    }
    let thing = dawai.song.get(c.id as Ref);
    const clip = thing?.kind === "clip" ? thing.id : undefined;
    while (thing && thing.kind !== "track") thing = "in" in thing && thing.in ? dawai.song.get(thing.in as Ref) : undefined;
    const at = thing && music && placeOf({ tracks: [thing.id as Id], clips: clip ? [clip as Id] : [] }, music);
    return at ? [{ text: `${name || thing!.name}${by}`, at }] : [];
  });
}
