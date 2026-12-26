// What a person does to the boxes in a track's sound, as requests to dawai, and what the notices say of it. dawai works out the
// cables and what a copy is called.
import { channels, type Act } from "../views/model.ts";
import { curly, sentence, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";
import { firstAmount } from "./units.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");

export const removed = (name: string, inside: number, lostTrigger: readonly string[], still: readonly string[]) =>
  `Removed ${name}${inside ? ` and the ${inside === 1 ? "box" : `${inside} boxes`} in it` : ""}.`
  + (lostTrigger.length ? ` ${and(lostTrigger)} lost ${lostTrigger.length === 1 ? "its" : "their"} trigger.` : "")
  + (still.length ? ` ${and(still)} now ${still.length === 1 ? "moves" : "move"} nothing.` : "");

export function boxActs({ dawai, change, tell, named, notice }: With): Pick<Act, "box" | "sendSound"> {
  const { song } = dawai;
  const inside = (box: string): number => song.naming(box as Ref, "node").filter((n) => n.in === box).reduce((sum, n) => sum + 1 + inside(n.id), 0);
  /** The track a box is in, however deep. */
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) { const t = song.is(n.in as Ref, "track"); if (t) return t; }
    return undefined;
  };
  return {
    sendSound: async (from, to, was) => {
      const n = song.is(from as Ref, "node"), name = named(from);
      // The end of a track is its own mute.
      const there = song.is(to.into as Ref, "node") ?? song.naming(to.into as Ref, "node").find((x) => x.in === to.into && x.own && x.is === "mute");
      const is = there && dawai.known().nodes.find((x) => x.id === there.is);
      if (!n || name === undefined || !there) return;
      const s = typeof to.setting === "number" ? is?.settings[to.setting] : is?.settings.find((x) => x.id === to.setting);
      if (to.setting !== undefined && !s?.amount) return { refused: "This can be set, but not moved." };
      const into = s?.id ?? is?.inputs[0] ?? "sound";
      const cables = song.naming(n.id, "cable").filter((w) => w.from === n.id), already = cables.find((w) => w.to === there.id && w.into === into);
      if (already) return { link: already.id };
      const old = cables.find((w) => w.id === was);
      /** Another way that sound is heard by already. */
      const other = cables.some((w) => w.into !== "trigger" && !dawai.known().nodes.find((x) => x.id === song.is(w.to, "node")?.is)?.settings.some((x) => x.id === w.into));
      const cable: Step = { make: { id: "?cable", kind: "cable", from: n.id, to: there.id, into, ...(s?.amount && { amount: firstAmount({ unit: s.unit, moves: s.moves, ...s.amount }) }) } };
      // In one edit, so nothing is silent or doubled in between.
      const o = await change([...(old ? [{ remove: old.id as Ref }] : []), cable]);
      // Only what's wrong, such as which way a circle goes: how to mend it is written for agents.
      if (o.is === "refused") return { refused: sentence(o.why.wrong).trim() };
      if (o.is !== "done") return void tell(o, { name, done: "connected", doing: "connecting" });
      const link = o.ids?.["?cable"];
      if (!link) return;
      // A box on the track itself is "in" its track, and the end of that isn’t a way out of it.
      const out = !there.own && to.into === n.in, where = there.own ? "the mixer" : (named(to.into) ?? "it");
      const says = s ? `${name} moves ${where === "the mixer" ? s.name.toLowerCase() : `${where} ${s.name.toLowerCase()}`}.`
        : other && !old ? `${name} goes ${out ? "out of" : "to"} ${where} as well, so it may be louder.`
        : `${name} goes ${out ? "out of" : "to"} ${where}.`;
      notice("sent sound", curly(says), o.number, { name });
      return { link };
    },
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
