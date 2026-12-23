// What the window says about saving: Cmd S, a save that fails, and what was kept when dawai starts again by itself.
import { useCallback, useEffect, useRef, useState } from "react";
import { LAST_LOST, kept, type Said, type Saved } from "../views/model.ts";
import { curly, reason } from "./act.ts";
import type { Dawai, Known } from "./dawai.ts";
import type { Saving } from "./messages.ts";

export const savedAs = (s: Saving): Saved => (s.saving === "failing" ? { failing: curly(s.why) } : s.saving);

const HERE = ["on", "lost", "away"]; // in any other state the message in the window says what's lost
const NO_ANSWER = "dawai didn’t answer, so this window can’t tell whether your song was saved.";

/** `saveAsked`: one more each time "Not saved" is to show why. `onWhyNotSaved`: it has, so the message saying the same goes. */
export function useSaving(dawai: Dawai, known: Known, say: (m: Said) => void, unsay: (id: string) => void) {
  const [asked, ask] = useState(0), waiting = useRef(false); // for the answer to Cmd S
  const { state, saving, restarted } = known, failing = HERE.includes(state) && saving.saving === "failing";

  useEffect(() => {
    if (!failing) return unsay("not saved");
    const { saving } = dawai.known();
    if (!waiting.current && saving.saving === "failing") say({ id: "not saved", text: `Your last changes couldn’t be saved. ${curly(saving.why)}`, stays: true }); // Cmd S opens the panel, which says it too
  }, [failing]);

  useEffect(() => {
    if (state === "stopped" || state === "fault" || state === "other") unsay("save");
    else if (waiting.current && state !== "on") say({ id: "save", text: NO_ANSWER, stays: true });
  }, [state]);

  useEffect(() => {
    const before = known.before && savedAs(known.before);
    if (restarted) say({ id: "restarted", stays: true, text: `dawai stopped and started again. ${kept(before ?? "never", "Your song was saved.", "Everything you and agents did before that wasn’t saved, and is gone.", LAST_LOST)}` });
  }, [restarted]);

  useEffect(() => {
    const save = async () => {
      const { saving, takes } = dawai.known();
      if (saving.saving === "never") return say({ id: "save", text: "dawai can’t save yet. When dawai stops, everything you and agents did here is gone." });
      if (!takes.has("save")) return saving.saving === "failing" ? ask((n) => n + 1) : say({ id: "save", text: "Your song is saved. dawai saves it as you go." });
      if (waiting.current) return;
      waiting.current = true;
      const what = await dawai.ask("save", {});
      waiting.current = false;
      if (what.is === "done") say({ id: "save", text: "Saved. dawai also saves by itself as you go." });
      else if (what.is === "gone") unsay("save"); // dawai has stopped, or started again, and that's said
      else if (what.is !== "refused") say({ id: "save", text: NO_ANSWER, stays: true });
      else {
        unsay("save");
        if (dawai.known().saving.saving === "failing") ask((n) => n + 1);
        else say({ id: "not saved", text: `Your last changes couldn’t be saved. ${reason(what.why)}`, stays: true });
      }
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
