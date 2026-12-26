// Measuring the song for the person: the requests, and whether the song has changed since what was measured.
import type { Act, Measures, Measurements } from "../views/model.ts";
import type { Dawai, Known } from "./dawai.ts";

/** A change that was still waiting then has a number no later than `after`, so it doesn't count when it lands. */
function changedSince(happened: Known["happened"], after: number) {
  return happened.some((h) => h.change.edit > after || (h.undone?.by ?? 0) > after || (h.redone ?? 0) > after);
}

export function measurementsOf({ measuring, takes, songs, run, happened }: Pick<Known, "measuring" | "takes" | "songs" | "run" | "happened">): Measurements | undefined {
  if (!takes.has("measure")) return undefined;
  return { of: `${songs} ${run}`, ...(measuring && { now: measuring, changed: changedSince(happened, measuring.after) }) };
}

export function measureActs({ dawai, ask, say, reason }: { dawai: Dawai; ask: Dawai["ask"]; say: (why: string) => void; reason: (why: { wrong: string; fix?: string }) => string }): Pick<Act, keyof Measures> {
  return {
    measure: (what) => ask("measure", { what }).then((o) =>
      o.is === "refused" ? reason(o.why) : o.is === "done" || o.is === "gone" ? undefined : "The connection to dawai broke, so that may not have happened."),
    cancelMeasure: (measuring) => void ask("cancel_measure", { measuring }).then((o) => { if (o.is === "refused") say(reason(o.why)); }),
  };
}
