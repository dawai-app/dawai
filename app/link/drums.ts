// What a person does to a Notes box's drum rows, as requests to dawai, and what the notices say of it. The rows are lines
// of the box's list, so these are plain steps. Only moving one to another note is dawai's own, which takes its hits along.
import type { Act } from "../views/model.ts";
import { curly, sentence, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice }

export const removedDrum = (name: string, hits: number, heard: boolean) =>
  `Removed ${name}.${hits ? ` Its ${hits === 1 ? "hit is" : `${hits} hits are`} kept${heard ? `, and still ${hits === 1 ? "plays" : "play"}` : ", but silent"}.` : ""}`;

export function drumActs({ dawai, change, tell, notice }: With): Pick<Act, "addDrum" | "setDrum" | "moveDrum" | "removeDrum"> {
  const { song } = dawai;
  const lines = (box: Ref, list: string) => song.naming(box, "entry").filter((e) => e.list === list);
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) if (song.is(n.in as Ref, "track")) return n.in as Ref;
    return undefined;
  };
  /** Every node on a track, also those in its boxes. */
  const nodes = (holder: Ref): Ref[] => song.naming(holder, "node").filter((n) => n.in === holder).flatMap((n) => [n.id as Ref, ...nodes(n.id as Ref)]);
  const noteOf = (row: { set?: Record<string, unknown> }) => Number(row.set?.note ?? 36);
  return {
    addDrum: async (box, note, name) => {
      const orders = lines(box as Ref, "rows").map((e) => e.order ?? 0);
      const step: Step = { make: { id: "?row", kind: "entry", in: box as Ref, list: "rows", order: Math.max(0, ...orders) + 1, set: { name, note } } };
      const o = await change([step]);
      if (o.is !== "done") return void tell(o, { name, done: "added", doing: "adding" });
      return o.ids?.["?row"];
    },
    setDrum: (row, field, value) => {
      const e = song.is(row as Ref, "entry"), name = String(e?.set?.name ?? "The drum");
      if (!e) return;
      void change([{ set: row as Id, field: `set.${field}`, now: value }]).then((o) => tell(o, { name, done: "changed", doing: "changing" }));
    },
    moveDrum: async (row, to) => {
      const e = song.is(row as Ref, "entry"), track = e && trackOf(e.in as string);
      if (!e || !track) return;
      const from = noteOf(e), name = String(e.set?.name ?? "The drum");
      if (to === from) return;
      // All that's on the drum's note goes along: the rows, and a box or a recording that plays only that note.
      const settings: { id: Ref; field: string }[] = [];
      for (const id of nodes(track)) {
        const n = song.is(id, "node")!;
        const only = (set: Record<string, unknown> | undefined) => Number(set?.lowest ?? 0) === from && Number(set?.highest ?? 127) === from;
        if (only(n.set)) settings.push({ id, field: "set.lowest" }, { id, field: "set.highest" });
        for (const x of lines(id, "rows")) if (noteOf(x) === from) settings.push({ id: x.id as Ref, field: "set.note" });
        for (const x of lines(id, "samples")) if (only(x.set)) settings.push({ id: x.id as Ref, field: "set.lowest" }, { id: x.id as Ref, field: "set.highest" });
      }
      const o = await change([{ do: "move_row", settings, to }]);
      // Only what's wrong: how to mend it is written for agents.
      if (o.is === "refused") return sentence(o.why.wrong).trim();
      tell(o, { name, done: "moved", doing: "moving" });
    },
    removeDrum: async (row) => {
      const e = song.is(row as Ref, "entry"), track = e && trackOf(e.in as string);
      if (!e || !track) return;
      const name = String(e.set?.name ?? "The drum"), note = noteOf(e), all = nodes(track);
      // A note that another row still names keeps its row in Steps, so nothing is said of its hits.
      const named = all.some((id) => lines(id, "rows").some((x) => x.id !== row && noteOf(x) === note));
      const hits = named ? 0 : song.naming(track, "clip").filter((c) => c.in === track).reduce((sum, c) => sum + song.naming(c.id as Ref, "note").filter((n) => n.pitch === note).length, 0);
      const heard = all.some((id) => { const n = song.is(id, "node")!; return n.is === "notes" && Number(n.set?.lowest ?? 0) <= note && Number(n.set?.highest ?? 127) >= note; });
      const o = await change([{ remove: row as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      notice("removed drum", curly(removedDrum(name, hits, heard)), o.number, { name });
    },
  };
}
