// What a person does in a track's graph, beyond what boxes.ts has, as requests to dawai.
import type { GraphActs, TrackActs, channels } from "../views/model.ts";
import { curly, reason, type Notice, type telling } from "./act.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";

interface With {
  dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice;
  named: (id: string) => string | undefined;
  rename: (id: string, name: string, group?: string) => Promise<string | undefined>;
  turn: (id: string, which: number, at: number, called?: string, exact?: number) => Promise<Outcome> | undefined;
  sounds: () => ReturnType<typeof channels>;
}

export function graphActs({ dawai, change, tell, notice, named, rename, turn, sounds }: With): Pick<GraphActs, "setting" | "renameBox" | "listen"> & Required<Pick<TrackActs, "addNode">> {
  const { song } = dawai;
  return {
    setting: (track, node, setting, value, control, exact) => {
      const t = sounds().find((x) => x.id === track), n = t?.[control ? "controls" : "nodes"][node];
      if (n) turn(n.id, setting, value, undefined, exact);
    },
    renameBox: (_, box, name) => rename(box, name),
    listen: async (box, from, tap) => {
      if (!song.is(box as Ref, "node")) return;
      const there = song.naming(box as Ref, "cable").filter((w) => w.to === box && w.into === "trigger");
      // Only a track's sound can be taken at another place, and it stays where it was taken.
      const of = from !== undefined && song.is(from as Ref, "track") ? (tap ?? there.find((w) => song.is(w.from, "track"))?.tap ?? "raw") : undefined;
      if (from === undefined && !there.length) return;
      // The cable that's there stays, so it goes as a value does: undo gives back what was heard while an agent's change waits. It's
      // sent also if the song has it like that already, because that can be what waits. If not, dawai does nothing.
      const only = there.length === 1 ? there[0]!.id as Ref : undefined;
      const steps: Step[] = from === undefined || !only
        ? [...there.map((w): Step => ({ remove: w.id as Ref })), ...(from === undefined ? [] : [{ make: { id: "?cable", kind: "cable", from: from as Ref, to: box as Ref, into: "trigger", ...(of && { tap: of }) } } satisfies Step])]
        : [{ set: only, field: "from", now: from as Id }, { set: only, field: "tap", ...(of && { now: of }) }];
      const o = await change(steps);
      // Why not stands beside the box.
      if (o.is === "refused") return reason(o.why);
      tell(o, { name: named(box) ?? "Device", done: "changed", doing: "changing" });
    },
    addNode: async (is, name, place, where) => {
      const o = await change([{ do: "add_node", as: "?node", is, ...("in" in place ? { in: place.in as Ref } : { after: place.after as Ref }) }]);
      if (o.is === "refused") return { wrong: curly(reason(o.why)) };
      if (o.is !== "done") return void tell(o, { name, done: "added", doing: "adding" });
      notice("added box", curly(`Added ${name} to ${where}.`), o.number, { name });
      return { id: o.ids?.["?node"] };
    },
  };
}
