// Measuring the song for the person: the requests, and whether the song has changed since what was measured.
import type { Act, Measures, Measurements } from "../views/model.ts";
import type { Dawai, Known } from "./dawai.ts";

/** The newest change's number, also an undo's or a redo's. One that was still waiting when a measurement was asked for has a
 *  number no later than its `after`, so it doesn't count when it lands. */
function newestOf(happened: Known["happened"]) {
  // A new aim, or another text about the song, is a change, but it sounds no different.
  const silent = ({ did }: Known["happened"][number]["change"]) => !!did?.length && did.every((f) => "set" in f && f.set === "song" && ["aim", "about"].includes(f.field));
  return happened.filter((h) => !silent(h.change)).reduce((n, h) => Math.max(n, h.change.edit, h.undone?.by ?? 0, h.redone ?? 0), 0);
}

export function measurementsOf({ measuring, takes, songs, run, happened }: Pick<Known, "measuring" | "takes" | "songs" | "run" | "happened">): Measurements | undefined {
  if (!takes.has("measure")) return undefined;
  return { of: `${songs} ${run}`, newest: newestOf(happened), ...(measuring && { now: measuring }) };
}

export function measureActs({ dawai, ask, say, reason }: { dawai: Dawai; ask: Dawai["ask"]; say: (why: string) => void; reason: (why: { wrong: string; fix?: string }) => string }): Pick<Act, keyof Measures> {
  return {
    measure: (what) => ask("measure", { what }).then((o) =>
      o.is === "refused" ? reason(o.why) : o.is === "done" || o.is === "gone" ? undefined : "The connection to dawai broke, so that may not have happened."),
    cancelMeasure: (measuring) => void ask("cancel_measure", { measuring }).then((o) => { if (o.is === "refused") say(reason(o.why)); }),
  };
}
