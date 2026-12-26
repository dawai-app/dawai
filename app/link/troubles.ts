// What's wrong with a song that's open all the same, such as a part of its history that can't be read, and what the window says of it.
import { useLayoutEffect, useRef, type Dispatch, type SetStateAction } from "react";
import { onDay } from "../views/days.ts";
import type { Said } from "../views/model.ts";
import type { Known } from "./dawai.ts";
import type { Trouble } from "./messages.ts";

const KEPT = "What couldn’t be read is kept in the song’s folder.";
/** The most serious first. */
const ORDER: readonly Trouble["what"][] = ["end_lost", "history_lost", "oldest_lost", "cant_tell_who_has_it", "nearly_full", "not_remembered"];

/** For a person: chief-designer-1 settled the words (#441). Nothing for one from a newer dawai. */
export function inWords(trouble: Trouble, all: readonly Trouble[], now = new Date()): string | undefined {
  switch (trouble.what) {
    case "end_lost": {
      const { after } = trouble, at = after !== undefined && new Date(after).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
      return `${at ? `What was done after ${at} ${onDay(after!, now)} can’t be read, and is missing.` : "The last changes to this song can’t be read, and are missing."} The rest is here. ${KEPT}`;
    }
    case "history_lost": return `This song’s history can’t be read. It has opened as it was last saved whole, so the last changes may be missing, and nothing done before can be undone. ${KEPT}`;
    case "oldest_lost": return all.some((t) => t.what === "end_lost") // then it isn't all here
      ? "This song’s oldest changes can’t be undone any more, because that part of its history can’t be read."
      : "This song is all here. But its oldest changes can’t be undone any more, because that part of its history can’t be read.";
    case "cant_tell_who_has_it": return "This disk can’t tell whether a song is open somewhere else. Don’t open it in two dawais at once, or one of them loses changes.";
    case "nearly_full": return "The disk may be nearly full. Your song is still saved. Make some room soon.";
    case "not_remembered": return "Next time, dawai may open another song than this one, because it couldn’t note down which was open.";
    default: return undefined;
  }
}

const idOf = (what: string) => `trouble ${what}`, rank = (id: string) => ORDER.findIndex((what) => idOf(what) === id);

/** Only three notices that stay are shown, the newest. So the two most serious of these come last, with room for one other: the
 *  one about what's missing is never the one that's left out. Close one, and the next is there. */
export function inTurn(said: Said[]): Said[] {
  const mine = said.filter((m) => rank(m.id) >= 0);
  return mine.length ? [...said.filter((m) => rank(m.id) < 0), ...mine.slice(0, 2)] : said;
}

/** A notice for each that stays until it's closed, the most serious first. Closed, it's only said again if dawai says it anew:
 *  with another run, or once it was over. A nearly full disk is the only one that can be over, and then its notice goes. */
export function useTroubles({ run, troubles }: Known, setSaid: Dispatch<SetStateAction<Said[]>>) {
  const told = useRef<{ run?: string; what: ReadonlySet<string> }>({ what: new Set() });
  useLayoutEffect(() => {
    if (!run) return;
    const before = told.current.run === run ? told.current.what : new Set<string>();
    told.current = { run, what: new Set(troubles.map((t) => t.what)) };
    const isOver = !told.current.what.has("nearly_full");
    const fresh = troubles.flatMap((t): Said[] => { const text = before.has(t.what) ? undefined : inWords(t, troubles); return text ? [{ id: idOf(t.what), text, stays: true }] : []; });
    if (!isOver && !fresh.length) return;
    setSaid((all) => fresh.reduce((said, m) => {
      const rest = said.filter((o) => o.id !== m.id), at = rest.findIndex((o) => rank(o.id) > rank(m.id));
      return at < 0 ? [...rest, m] : rest.toSpliced(at, 0, m);
    }, isOver && all.some((m) => m.id === idOf("nearly_full")) ? all.filter((m) => m.id !== idOf("nearly_full")) : all));
  }, [run, troubles]);
}
