// What a person does to the boxes in a track's sound, as requests to dawai, and what the notices say of it. dawai works out the
// cables and what a copy is called.
import { channels, type Act } from "../views/model.ts";
import { curly, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");

export const removed = (name: string, inside: number, lostTrigger: readonly string[], still: readonly string[]) =>
  `Removed ${name}${inside ? ` and the ${inside === 1 ? "box" : `${inside} boxes`} in it` : ""}.`
  + (lostTrigger.length ? ` ${and(lostTrigger)} lost ${lostTrigger.length === 1 ? "its" : "their"} trigger.` : "")
  + (still.length ? ` ${and(still)} now ${still.length === 1 ? "moves" : "move"} nothing.` : "");

export function boxActs({ dawai, change, tell, named, notice }: With): Pick<Act, "box"> {
  const { song } = dawai;
  const inside = (box: string): number => song.naming(box as Ref, "node").filter((n) => n.in === box).reduce((sum, n) => sum + 1 + inside(n.id), 0);
  /** The track a box is in, however deep. */
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) { const t = song.is(n.in as Ref, "track"); if (t) return t; }
    return undefined;
  };
  return {
    box: async (track, box, does) => {
      const n = song.is(box as Ref, "node"), name = named(box);
      if (!n || name === undefined) return;
      const id = n.id as Id;
      if (does === "switch") return void (await change([{ set: n.id, field: "on", now: !n.on }]).then((o) => tell(o, { name, done: n.on ? "switched off" : "switched on", doing: "switching" })));
      if (does === "remove") {
        // What's in it is gone once it is.
        const held = inside(box), o = await change([{ do: "take_out", id }]);
        if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
        const lost = [...new Set((o.outcome?.lost_trigger ?? []).flatMap((x) => trackOf(x)?.name ?? []))];
        const still = (o.outcome?.move_nothing ?? []).flatMap((x) => (song.is(x as Ref, "node") ? named(x) ?? [] : []));
        notice("removed box", curly(removed(name, held, lost, still)), o.number, { name });
      } else if (does === "duplicate") {
        const o = await change([{ do: "copy_node", as: "?copy", id }]);
        if (o.is !== "done") return tell(o, { name, done: "duplicated", doing: "duplicating" });
        const copy = o.ids?.["?copy"], is = dawai.known().nodes.find((x) => x.id === n.is);
        // Beside the first one, both are heard.
        const effect = !!is && !is.holds && is.gives === "sound" && is.inputs.includes("sound");
        notice("duplicated box", curly(effect ? `Duplicated ${name} as ${(copy && named(copy)) ?? ""}.` : `Copied ${name}. Both play, so it’s louder.`), o.number, { name });
        return copy;
      } else if (does === "earlier" || does === "later") {
        const { music } = dawai.known(), other = (music && channels(music))?.find((t) => t.id === track)?.nodes.find((x) => x.id === box)?.order?.[does] as Id | undefined;
        if (!other) return;
        // Either way the two change places.
        const step: Step = does === "later" ? { do: "move_node", id, after: other } : { do: "move_node", id: other, after: id };
        tell(await change([step]), { name, done: "moved", doing: "moving" });
      }
    },
  };
}
