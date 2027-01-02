// What the window says about saving: Cmd S, a save that fails, and what was kept when dawai starts again by itself.
import { useCallback, useEffect, useRef, useState } from "react";
import { LAST_LOST, kept, type Act, type Said, type Saved } from "../views/model.ts";
import { curly, reason } from "./act.ts";
import type { Dawai, Known, Outcome } from "./dawai.ts";
import type { Saving } from "./messages.ts";
import { makeVersion } from "./versions.ts";

export const savedAs = (s?: Saving): Saved => (!s ? "unsaid" : s.saving === "failing" ? { failing: curly(s.why) } : s.saving);

/** The end of a notice about a "Save as" that left something behind. */
export const leftBehind = (left: readonly string[]) => `Couldn’t be brought along: ${left.length > 1 ? `${left.slice(0, -1).join(", ")} and ${left.at(-1)}` : left[0]}.`;

/** Says so when somebody else, or this person in another window, has saved the song under another name: everyone goes on in
 *  the new one. */
export function useSavedAs({ savedAs: done }: Known, who: ReadonlyMap<string, { name: string }>, act: Act, say: (m: Said) => void, unsay: (id: string) => void) {
  useEffect(() => {
    if (!done) return;
    const { by, name, before, left_out: left } = done;
    const back = act.openSong && { actions: [{ name: `Open ${before.name}`, onPress: () => {
      unsay("saved as");
      void act.openSong!({ song: before.song }).then((no) => { if (no) act.notOpened?.(before.name, no); });
    } }] };
    const text = `${who.get(by)?.name ?? "An agent"} saved this song as “${name}”. You’re in “${name}” now. “${before.name}” is as it was.`;
    say({ id: "saved as", ...back, ...(left?.length ? { stays: true, text: `${text} ${leftBehind(left)}` } : { text }) });
  }, [done]);
}

const HERE = ["on", "lost", "away"]; // in any other state the message in the window says what's lost
const NO_ANSWER = "dawai didn’t answer, so this window can’t tell whether your song was saved.";

/** `saveAsked`: one more each time "Not saved" is to show why. `onWhyNotSaved`: it has, so the message saying the same goes. */
export function useSaving(dawai: Dawai, known: Known, say: (m: Said) => void, unsay: (id: string) => void) {
  const [asked, ask] = useState(0), waiting = useRef(false), again = useRef(false); // for the answer to Cmd S, and pressed since
  const { state, saving, restarted } = known, failing = HERE.includes(state) && saving?.saving === "failing";

  useEffect(() => {
    if (!failing) return unsay("not saved");
    const { saving } = dawai.known();
    if (!waiting.current && saving?.saving === "failing") say({ id: "not saved", text: `Your last changes couldn’t be saved. ${curly(saving.why)}`, stays: true }); // Cmd S opens the panel, which says it too
  }, [failing]);

  useEffect(() => {
    if (state === "stopped" || state === "fault" || state === "other") unsay("save");
    else if (waiting.current && state !== "on") say({ id: "save", text: NO_ANSWER, stays: true });
  }, [state]);

  useEffect(() => {
    if (restarted) say({ id: "restarted", stays: true, text: `dawai restarted. ${kept(savedAs(known.before), "Your song was saved, except perhaps your last changes.", "Everything you and agents did before that wasn’t saved, and is gone.", LAST_LOST)}`.trim() });
  }, [restarted]);

  useEffect(() => {
    const save = async () => {
      const { saving } = dawai.known();
      if (saving?.saving === "never") return say({ id: "save", text: "dawai can’t save yet. When dawai stops, everything you and agents did here is gone." });
      // With versions, Cmd S makes one. It's on the disk once it's answered, and so is all before it.
      if (dawai.known().takes.has("versions")) return void makeVersion(dawai, say, unsay, () => { unsay("save"); ask((n) => n + 1); });
      if (waiting.current) { again.current = true; return; } // something may have changed since the first
      waiting.current = true;
      let what: Outcome;
      do { again.current = false; what = await dawai.ask("save", {}); } while (again.current && what.is !== "gone");
      waiting.current = false;
      if (what.is === "done") {
        unsay("not saved");
        say({ id: "save", text: "Saved. dawai also saves by itself as you go." });
      } else if (what.is === "gone") unsay("save"); // dawai has stopped, or started again, and that's said
      else if (what.is !== "refused") say({ id: "save", text: NO_ANSWER, stays: true });
      else if (dawai.known().saving?.saving === "failing") {
        unsay("save");
        ask((n) => n + 1);
      } else say({ id: "save", text: `Not saved yet. ${reason(what.why)}` }); // such as a slow disk: dawai still tries, and says so if it fails
    };
    const key = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "s" || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
      e.preventDefault(); // or the browser saves this page
      if (!e.repeat && HERE.includes(dawai.known().state)) void save();
    };
    addEventListener("keydown", key, true); // before a field, which keeps its keys to itself
    return () => removeEventListener("keydown", key, true);
  }, [dawai, say, unsay]);

  return { saveAsked: asked, onWhyNotSaved: useCallback(() => unsay("not saved"), [unsay]) };
}
