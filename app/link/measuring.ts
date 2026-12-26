// Measuring the song for the person, and finding Push for its aim: the requests, and whether the song has changed since what was
// measured.
import type { Act, Measures, Measurements } from "../views/model.ts";
import type { Dawai, Known, Outcome } from "./dawai.ts";
import type { FindingPush } from "./messages.ts";

/** The newest change's number, also an undo's or a redo's. One that was still waiting when a measurement was asked for has a
 *  number no later than its `after`, so it doesn't count when it lands. */
function newestOf(happened: Known["happened"]) {
  // A new aim, or another text about the song, is a change, but it sounds no different.
  const silent = ({ did }: Known["happened"][number]["change"]) => !!did?.length && did.every((f) => "set" in f && f.set === "song" && ["aim", "about"].includes(f.field));
  return happened.filter((h) => !silent(h.change)).reduce((n, h) => Math.max(n, h.change.edit, h.undone?.by ?? 0, h.redone ?? 0), 0);
}

export function measurementsOf({ measuring, takes, songs, run, happened }: Pick<Known, "measuring" | "takes" | "songs" | "run" | "happened">): Measurements | undefined {
  if (!takes.has("measure")) return undefined;
  return { of: `${songs} ${run}`, newest: newestOf(happened), ...(measuring && (measuring.what === "push" ? { push: measuring } : { now: measuring })) };
}

const fixed = (n: number) => String(+n.toFixed(1)).replace("-", "−");
/** What setting it did. If the aim wasn't reached, how near it got. */
export function pushSays({ aim, found }: Extract<FindingPush, { how: "found" }>, isNew: boolean) {
  const loud = `${found.loudness.toFixed(1).replace("-", "−")} LUFS`, near = found.loudness.toFixed(1) === aim.toFixed(1) ? found.loudness.toFixed(2).replace("-", "−") + " LUFS" : loud;
  const push = `Push is ${found.push > 0 ? "+" : ""}${fixed(found.push)} dB now.`;
  if (found.reached) return isNew ? `${push} The song reaches ${loud}.` : `Push is right as it is. The song reaches ${loud}.`;
  if (found.end) return `With Push all the way ${found.end}, the song ${found.end === "up" ? "reaches" : "is still at"} ${near}, not ${fixed(aim)}.`;
  return `${isNew ? `${push} ` : ""}The nearest to ${fixed(aim)} that was found is ${near}.`;
}

export function measureActs({ dawai, ask, say, reason, notice, tell }: { dawai: Dawai; ask: Dawai["ask"]; say: (why: string) => void; reason: (why: { wrong: string; fix?: string }) => string; notice: (text: string, number: number | undefined, stays: boolean) => void; tell: (o: Outcome) => void }): Pick<Act, keyof Measures> {
  /** Once the one with this number has ended. Nothing if it isn't the one there is any more, or this song isn't. */
  const ended = (number: number) => new Promise<FindingPush | undefined>((done) => {
    const { songs, run } = dawai.known();
    let stop = () => {};
    const look = () => {
      const now = dawai.known(), is = now.measuring;
      const mine = now.songs === songs && now.run === run && is?.what === "push" && is.measuring === number ? is : undefined;
      if (mine && (mine.how === "waiting" || mine.how === "going")) return false;
      stop();
      done(mine);
      return true;
    };
    if (!look()) stop = dawai.watch(look);
  });
  const unset = (why: string) => say(`Push wasn’t set. ${why}`);
  const sets = async (number: number) => {
    const { songs, run } = dawai.known(), is = await ended(number), now = dawai.known();
    if (is?.how === "failed") return unset(`${is.why.charAt(0).toUpperCase()}${is.why.slice(1)}.`);
    if (!is && now.songs === songs && now.run === run && now.measuring) return unset("Something else was measured instead.");
    if (is?.how !== "found") return;
    const o = await ask("set_push", { measuring: number });
    // Cancel was pressed just as it was found.
    if (dawai.known().measuring?.how === "cancelled") return;
    if (o.is === "refused") unset(reason(o.why));
    else if (o.is === "done") notice(pushSays(is, o.number !== undefined), o.number, !is.found.reached);
    else tell(o);
  };
  return {
    ...(dawai.known().takes.has("set_push") && { setPush: async () => {
      const o = await ask("measure", { what: "push" });
      if (o.is === "refused") unset(reason(o.why));
      else if (o.is === "done" && o.measuring !== undefined) void sets(o.measuring);
      else tell(o);
    } }),
    measure: (what) => ask("measure", { what }).then((o) =>
      o.is === "refused" ? reason(o.why) : o.is === "done" || o.is === "gone" ? undefined : "The connection to dawai broke, so that may not have happened."),
    cancelMeasure: (measuring) => void ask("cancel_measure", { measuring }).then((o) => { if (o.is === "refused") say(reason(o.why)); }),
  };
}
