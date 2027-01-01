// Ramps from the window: which settings can have one, starting and stopping it, and the rows of those under way.
import type { Person } from "../look/index.ts";
import type { Act, Change } from "../views/model.ts";
import type { Music } from "./shown.ts";
import { reason, type telling } from "./act.ts";
import type { Dawai, Known } from "./dawai.ts";
import { settingAt } from "./macros.ts";
import type { NextBar, Ref } from "./messages.ts";
import type { Id } from "./records.ts";
import { countTo } from "./now.ts";
import { asNumber, isPan, inFull, panWords, readStanding, written } from "./units.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; tell: ReturnType<typeof telling> }

/** What an id such as "n4 cutoff" stands for, if it's a setting that has something between two values. */
function rampable(dawai: Dawai, node: string, setting: string) {
  const at = settingAt(dawai, { box: node, setting });
  return at && at.s.moves !== "never" && !["switch", "choice", "sample", "text"].includes(at.s.unit) ? at : undefined;
}

const nameOf = (dawai: Dawai, node: Ref, setting: string) => dawai.named(node, setting);
/** The track a node is on, also from inside a Notes box there. A macro is on none. */
const trackOf = (dawai: Dawai, id: Ref): string | undefined => {
  const node = dawai.song.is(id, "node");
  if (!node || node.in === "song") return undefined;
  return dawai.song.is(node.in, "node") ? trackOf(dawai, node.in) : node.in;
};

export function rampActs({ dawai, ask, tell }: With): Pick<Act, "rampOf" | "ramp"> & { stopRamp: (row: string) => void } {
  /** Where it's heard: what moves it, a hand, or what the song has. */
  const now = ({ node, s }: NonNullable<ReturnType<typeof rampable>>) => dawai.moving(node.id, s.id)
    ?? asNumber(s, dawai.known().moved.find((m) => m.set === node.id && m.field === `set.${s.id}`)?.now ?? node.set?.[s.id] ?? s.start) ?? 0;
  return {
    rampOf: (to) => {
      const found = settingAt(dawai, to), at = found && rampable(dawai, found.node.id, found.s.id);
      if (!at) return undefined;
      const { node, s } = at;
      return { id: `${node.id} ${s.id}`, name: nameOf(dawai, node.id, s.id), text: inFull(s, now(at)), ...(s.unit === "percent" && { percent: true as const }) };
    },
    ramp: async (id, to, over) => {
      const [node, setting] = id.split(" ") as [string, string], at = rampable(dawai, node, setting);
      if (!at) return;
      const { s } = at, set = at.node.id as Id, field = `set.${s.id}`, name = nameOf(dawai, set, s.id);
      // A pan is said in its words, "30 % left", which its side is also read from. `inFull` has it as "−30 %". In full, or
      // what rounds to where it is would be refused.
      const says = (x: number) => (isPan(s) ? panWords(x) : inFull(s, x));
      const is = readStanding(s, to, says(now(at)));
      if ("wrong" in is) return { field: "to", refused: s.unit === "percent" && !isPan(s) ? `Use ${s.low ?? 0} to ${s.high ?? 100}.` : `${is.wrong.replace(/^From /, "Use ")}.` };
      const bars = /^\s*(\d+)\s*(bars?)?\s*$/.exec(over)?.[1];
      if (!bars || !Number(bars)) return { field: "over", refused: "Use whole bars, 1 or more." };
      const { moved, taken, people, you } = dawai.known();
      const hand = [...moved, ...taken.filter((t) => t.does === "hand")].find((h) => h.set === set && h.field === field && "on" in h && h.on && h.by !== you);
      if (hand) return { field: "to", refused: `${people.find((p) => p.id === hand.by)?.name ?? "Someone"} has hold of ${name}. Try again when they let go.` };
      const mover = dawai.mover(set, s.id);
      if (!(mover && (mover.does !== "ramp" || mover.on)) && says(now(at)) === says(is.value)) return { field: "to", refused: `${name} is already at ${says(is.value)}.` };
      const o = await ask("ramp", { set, field, to: is.value, bars: Number(bars) });
      if (o.is === "refused") return { field: "to", refused: reason(o.why) };
      tell(o, { name, done: "faded", doing: "fading" });
    },
    stopRamp: (row) => {
      const [, node, setting] = row.split(" ") as [string, string, string?];
      const what = setting === undefined ? { tempo: true as const } : { set: node as Id, field: `set.${setting}` };
      const name = setting === undefined ? "The tempo’s fade" : `The fade on ${nameOf(dawai, node as Id, setting)}`;
      void ask("stop_ramp", what).then((o) => tell(o, { name, done: "stopped", doing: "stopping" }));
    },
  };
}

/** The ramps under way, as Upcoming changes has them: with the bars left and Stop. One that has arrived isn't there. */
export function rampsOf(dawai: Dawai, { taken, tempoTaken }: Pick<Known, "taken" | "tempoTaken">, who: ReadonlyMap<string, Person>, music: Pick<Music, "time">, beat: number, running: number, bars: readonly NextBar[]): Change[] {
  // `about` names its track. Not `track`, which would mark that lane where the ramp lands.
  const row = (id: string, by: string, ends: number, text: string, track?: string): Change => ({ id, who: who.get(by) ?? { name: "Someone", shape: 1 }, text, bar: 0, long: Math.max(1, countTo(ends, music, beat, running, bars)), ...(track && { about: [track] }) });
  const all = taken.flatMap((t): Change[] => {
    if (t.does !== "ramp" || t.ends <= running + 0.001) return [];
    const setting = t.field.slice("set.".length), name = nameOf(dawai, t.set, setting), at = rampable(dawai, t.set, setting), mover = dawai.mover(t.set, setting);
    const to = at && mover?.does === "ramp" && mover.on ? written(at.s, mover.to) : undefined;
    return [row(`ramp ${t.set} ${setting}`, t.by, t.ends, to === undefined ? `Fade on ${name}` : `${name} to ${to}`, trackOf(dawai, t.set))];
  });
  if (tempoTaken?.does === "ramp" && tempoTaken.ends > running + 0.001) all.push(row("ramp tempo", tempoTaken.by, tempoTaken.ends, `Tempo to ${tempoTaken.to}`));
  return all;
}
