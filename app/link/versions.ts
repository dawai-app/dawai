// A song's versions: Cmd S and "New version" make one the same way and say the same, and what opening one says.
import { useEffect } from "react";
import { versionCalled, versionName, type Said } from "../views/model.ts";
import { curly, noticing, reason, telling } from "./act.ts";
import type { Dawai, Known, Outcome } from "./dawai.ts";
import type { AtVersion } from "./messages.ts";

const NO_ANSWER = "dawai didn’t answer, so this window can’t tell whether the version was made.";
/** The one on its way, for each window, and whether it's been asked again since. */
const asking = new WeakMap<Dawai, { again: boolean }>();

const called = (dawai: Dawai, version: number) => versionCalled({ version, name: dawai.known().versions?.versions.find((v) => v.version === version)?.name });

const WHY: Record<Extract<AtVersion, { why: string }>["why"], string> = { not_there: "It isn’t there now.", newer: "It’s from a newer dawai.", damaged: "It’s damaged.", failed: "It couldn’t be read." };
/** What's said after a song was opened at one of its versions. */
export function openedAt(dawai: Dawai, at: AtVersion): Said {
  const name = called(dawai, at.version);
  if ("why" in at) return { id: "version", stays: true, text: `${name} can’t be opened. This is the latest work. ${WHY[at.why]}` };
  return { id: "version", text: `Opened ${name}.${at.made_version === undefined ? "" : ` The latest work is “${versionLabel(dawai, at.made_version)}”.`}` };
}
const versionLabel = (dawai: Dawai, version: number) => versionName(dawai.known().versions?.versions.find((v) => v.version === version) ?? { version });

/** Makes a version of the song as it is now, and says what came of it. Asked again meanwhile, it asks once more after,
 *  for what's changed since. `failing`: the song can't be saved, and that's shown instead of the notice here. */
export async function makeVersion(dawai: Dawai, say: (m: Said) => void, unsay: ((id: string) => void) | undefined, failing?: () => void) {
  const was = asking.get(dawai);
  if (was) return void (was.again = true);
  const mine = { again: false }, { songs } = dawai;
  asking.set(dawai, mine);
  let what: Outcome, made: number | undefined;
  do {
    mine.again = false;
    what = await dawai.ask("new_version", {});
    if (what.is === "done" && !what.same) made = what.version;
  } while (mine.again && what.is !== "gone" && dawai.songs === songs);
  asking.delete(dawai);
  if (what.is === "gone" || dawai.songs !== songs) return; // dawai has stopped, or another song is open, and that's said
  if (what.is === "done") {
    unsay?.("not saved");
    say({ id: "save", text: made !== undefined ? `Made ${called(dawai, made)}.` : `Nothing has changed since ${called(dawai, what.version!)}.` });
  } else if (what.is !== "refused") say({ id: "save", text: NO_ANSWER, stays: true });
  else if (failing && dawai.known().saving?.saving === "failing") failing();
  else say({ id: "save", text: `No version was made. ${reason(what.why)}`, stays: true });
}

/** Why a request about a version didn't happen, or nothing if it did. */
export const notDone = (o: Outcome) => (o.is === "refused" ? curly(reason(o.why)) : o.is === "unknown" || o.is === "not made" ? "The connection to dawai broke, so that may not have happened." : undefined);

/** What's said after one has been opened that left work behind, which was made the version `made` first. */
export const opened = (dawai: Dawai, name: string, made: number) => `Opened “${name}”. Your latest work is “${versionName(dawai.known().versions?.versions.find((v) => v.version === made) ?? { version: made })}”.`;

/** Says so when somebody else, or this person in another window, has opened a version, with the way back. It goes once that
 *  change is undone, as any notice about a change. Each has an id of its own, so each has its full time. */
export function useVersionOpened(dawai: Dawai, { versionOpened: done }: Known, who: ReadonlyMap<string, { name: string }>, say: (m: Said) => void, unsay: (id: string) => void) {
  useEffect(() => {
    if (!done) return;
    const { by, change, made_version: made } = done, notice = noticing(dawai, (is, more) => dawai.ask(is, more), telling(say, dawai), { say, unsay });
    const kept = made === undefined ? "" : ` The latest work is “${versionLabel(dawai, made)}”.`;
    notice(`version opened ${change}`, `${who.get(by)?.name ?? "An agent"} opened ${versionCalled(done)}.${kept}`, change);
  }, [done]);
}
