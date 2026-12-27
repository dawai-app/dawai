// What a person does to the boxes in a track's sound, as requests to dawai, and what the notices say of it. dawai works out the
// cables and what a copy is called.
import { channels, type Act, type Said } from "../views/model.ts";
import { curly, sentence, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import { brokeOf, withPlay } from "./failed.ts";
import type { Ref, Step } from "./messages.ts";
import type { Of } from "./held.ts";
import type { Id } from "./records.ts";
import { firstAmount } from "./units.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; say: (m: Said) => void; change: Dawai["edit"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");

export const removed = (name: string, inside: number, lostTrigger: readonly string[], still: readonly string[]) =>
  `Removed ${name}${inside ? ` and the ${inside === 1 ? "device" : `${inside} devices`} in it` : ""}.`
  + (lostTrigger.length ? ` ${and(lostTrigger)} lost ${lostTrigger.length === 1 ? "its" : "their"} trigger.` : "")
  + (still.length ? ` ${and(still)} now ${still.length === 1 ? "moves" : "move"} nothing.` : "");

/** A cable that's gone because a box went into a Notes box or out of one, in words: `who` sent something to `what`. */
export const lostWay = (who: string, what: string, into: string, setting: string | undefined) => {
  return into === "trigger" ? `${who} no longer triggers ${what}.` : setting ? `${who} no longer moves ${what} ${setting.toLowerCase()}.` : `${who} no longer goes into ${what}.`;
};

/** What's said once a box is another: what it had that the new one has no place for, by the settings' names. */
export const changed = (name: string, is: string, gone: readonly string[], moved: readonly string[], more: boolean) =>
  `${name} is ${/^([aeio]|FM|LFO)/.test(is) ? "an" : "a"} ${is} now.`
  + (gone.length > 2 ? ` ${gone.length} settings are gone.`
    : gone.length ? ` ${moved.length ? `${gone.join(", ")} and what moved ${moved.length < gone.length ? and(moved) : gone.length > 1 ? "them" : "it"}` : and(gone)} ${gone.length > 1 || moved.length ? "are" : "is"} gone.` : "")
  + (more ? " Some of what was connected is gone." : "");

export function boxActs({ dawai, ask, change, tell, named, notice, say }: With): Pick<Act, "box" | "rack" | "group" | "sendSound" | "boxIs" | "swapNode"> {
  const { song } = dawai;
  const inside = (box: string): number => song.naming(box as Ref, "node").filter((n) => n.in === box).reduce((sum, n) => sum + 1 + inside(n.id), 0);
  /** The track a box is in, however deep. */
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) { const t = song.is(n.in as Ref, "track"); if (t) return t; }
    return undefined;
  };
  /** Whether only this Notes box's own sound goes into the node, however far back. */
  const onlyFrom = (node: string, box: string, seen = new Set<string>()): boolean => {
    const cables = song.naming(node as Ref, "cable").filter((w) => w.to === node && (w.into ?? "sound") === "sound");
    return cables.length > 0 && cables.every((w) => w.from === box || (!seen.has(w.from) && !!song.is(w.from as Ref, "node") && onlyFrom(w.from, box, seen.add(w.from))));
  };
  /** Each cable of a node, as what's said if it's cleared. What's gone can't be looked at afterwards, so this comes first. */
  const waysOf = (n: Of<"node">, name: string) => {
    const { nodes } = dawai.known(), type = (id: string) => nodes.find((x) => x.id === song.is(id as Ref, "node")?.is);
    return new Map(song.naming(n.id, "cable").map((w) => {
      const out = w.from === n.id, there = out ? w.to : w.from;
      const setting = type(w.to)?.settings.find((s) => s.id === w.into)?.name;
      const [who, what] = out ? [name, named(there) ?? ""] : [named(there) ?? "", name];
      return [w.id as string, lostWay(who, what, w.into ?? "sound", setting)];
    }));
  };
  /** A copy of a source or a Notes box in a rack stays in it, and so does one of the last effect. Any other effect's copy goes
   *  right after it, which is in the rack already. */
  const rackFor = (n: Of<"node">, track: string): Id | undefined => {
    if (n.rack === undefined) return undefined;
    const { music, nodes } = dawai.known(), is = nodes.find((x) => x.id === n.is);
    const effect = !!is && !is.holds && is.gives === "sound" && is.inputs.includes("sound");
    const last = (music && channels(music))?.find((t) => t.id === track)?.nodes.findLast((x) => x.rack === n.rack && !x.inside);
    return effect && last?.id !== n.id ? undefined : (n.rack as Id);
  };
  /** Into the Notes box `into`, or without one out of the box it's in. */
  const across = async (n: Of<"node">, name: string, into: string | undefined) => {
    const { nodes } = dawai.known(), type = (id: string) => nodes.find((x) => x.id === song.is(id as Ref, "node")?.is);
    const here = type(n.id), track = trackOf(n.id);
    if (!track) return;
    // Out of a box, an effect goes right after it, and so on that box's sound alone. A control has no place in the sound.
    const step: Step = into !== undefined ? { do: "move_node", id: n.id as Id, in: into as Id }
      : here?.gives === "control" ? { do: "move_node", id: n.id as Id, in: track.id as Id }
      : { do: "move_node", id: n.id as Id, after: n.in as Id };
    const box = named(into ?? n.in), cables = waysOf(n, name);
    const effect = !!here && here.gives === "sound" && here.inputs.includes("sound");
    const others = song.naming(track.id as Ref, "node").some((x) => x.in === track.id && x.id !== into && !x.own && (type(x.id)?.holds || (type(x.id)?.gives === "sound" && !type(x.id)?.inputs.includes("sound"))));
    const fewer = into !== undefined && effect && others && !onlyFrom(n.id, into);
    const o = await change([step]);
    if (o.is !== "done") return void tell(o, { name, done: "moved", doing: "moving" });
    const lost = (o.outcome?.cleared ?? []).flatMap((c) => cables.get(c.id) ?? []);
    // A source that plays no notes, such as Noise, is only held back by its box.
    const always = into === undefined && here?.gives === "sound" && !here.inputs.includes("sound");
    const says = [`Moved ${name} ${into !== undefined ? "into" : "out of"} ${box}.`, ...(fewer ? [`Only ${box} goes through it now.`] : []), ...(always ? ["It sounds all the time now, not only with notes."] : []), ...lost];
    notice("moved box", curly(says.join(" ")), o.number, { name });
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
    boxIs: (box) => {
      const n = song.is(box as Ref, "node"), is = n && !n.own && n.is !== "feed" ? dawai.known().nodes.find((x) => x.id === n.is) : undefined;
      if (!is || is.holds) return undefined;
      return { is: is.id, kind: is.gives === "control" ? "control" : is.inputs.includes("sound") ? "effect" : "source", ...(song.is(n!.in as Ref, "node") && { inside: n!.in }) };
    },
    swapNode: async (box, to) => {
      const n = song.is(box as Ref, "node"), name = named(box), { nodes } = dawai.known();
      if (!n || name === undefined) return;
      const was = nodes.find((x) => x.id === n.is), is = nodes.find((x) => x.id === to)?.name ?? to;
      // What dawai says it cleared is gone by then, so what each was is looked at first: the setting it moved, if any.
      const settings = new Set(was?.settings.map((s) => s.id));
      const moved = new Map<string, string | undefined>([
        ...song.naming(n.id, "cable").map((w) => [w.id as string, w.to === n.id && settings.has(w.into ?? "") ? w.into : undefined] as const),
        ...song.naming(n.id, "curve").map((c) => [c.id as string, c.setting] as const),
        ...song.naming(n.id, "player").map((p) => [p.id as string, p.setting] as const),
      ]);
      const o = await change([{ do: "swap_node", id: n.id as Id, is: to }]);
      if (o.is === "refused") return { wrong: sentence(o.why.wrong).trim() };
      if (o.is !== "done") return void tell(o, { name, done: "changed", doing: "changing" });
      const cleared = o.outcome?.cleared ?? [], gone = new Set<string>(), movers = new Set<string>();
      let more = false;
      for (const one of cleared) {
        const setting = one.id === n.id ? one.setting : moved.get(one.id);
        if (setting === undefined) more = true;
        else {
          const called = was?.settings.find((s) => s.id === setting)?.name ?? setting;
          gone.add(called);
          if (one.id !== n.id) movers.add(called);
        }
      }
      notice("changed box", curly(changed(name, is, [...gone], [...movers], more)), o.number, { name });
      return {};
    },
    box: async (track, box, does) => {
      if (does === "restart") {
        const broke = brokeOf(dawai, box as Id), { playing } = dawai.known().playback;
        if (!broke) return;
        // When it works, the notice goes and the box looks as ever. If it fails again, both say so.
        const o = await ask("restart", { node: broke.id });
        return o.is === "done" ? void (!playing && say(withPlay(broke.name))) : tell(o, { name: broke.name, done: "restarted", doing: "restarting" });
      }
      const n = song.is(box as Ref, "node"), name = named(box);
      if (!n || name === undefined) return;
      const id = n.id as Id;
      if (does === "out") return across(n, name, undefined);
      if (does.startsWith("into ")) return across(n, name, does.slice(5));
      if (does === "switch") return void (await change([{ set: n.id, field: "on", now: !n.on }]).then((o) => tell(o, { name, done: n.on ? "switched off" : "switched on", doing: "switching" })));
      if (does === "remove") {
        // What's in it is gone once it is.
        const held = inside(box), o = await change([{ do: "take_out", id }]);
        if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
        const lost = [...new Set((o.outcome?.lost_trigger ?? []).flatMap((x) => trackOf(x)?.name ?? []))];
        const still = (o.outcome?.move_nothing ?? []).flatMap((x) => (song.is(x as Ref, "node") ? named(x) ?? [] : []));
        notice("removed box", curly(removed(name, held, lost, still)), o.number, { name });
      } else if (does === "duplicate") {
        const rack = rackFor(n, track), o = await change([{ do: "copy_node", as: "?copy", id, ...(rack && { in: rack }) }]);
        if (o.is !== "done") return tell(o, { name, done: "duplicated", doing: "duplicating" });
        const copy = o.ids?.["?copy"], is = dawai.known().nodes.find((x) => x.id === n.is);
        // Beside the first one, both are heard.
        const effect = !!is && !is.holds && is.gives === "sound" && is.inputs.includes("sound");
        notice("duplicated box", curly(effect ? `Duplicated ${name} as ${(copy && named(copy)) ?? ""}.` : `Copied ${name}. Both play, so it’s louder.`), o.number, { name });
        return copy;
      } else if (does === "earlier" || does === "later") {
        const { music } = dawai.known(), order = (music && channels(music))?.find((t) => t.id === track)?.nodes.find((x) => x.id === box)?.order;
        const other = order?.[does] as Id | undefined, past = order?.past?.[does] as Id | undefined;
        if (!other) return;
        // Either way the two change places. Past Master's level it's the box itself that moves.
        const step: Step = past ? { do: "move_node", id, after: past } : does === "later" ? { do: "move_node", id, after: other } : { do: "move_node", id: other, after: id };
        // Out of its rack, it loses what the rack's knobs moved of it.
        const cables = waysOf(n, name), o = await change([step]);
        const lost = o.is === "done" ? (o.outcome?.cleared ?? []).flatMap((c) => cables.get(c.id) ?? []) : [];
        if (o.is === "done" && lost.length) notice("moved box", curly([`Moved ${name}.`, ...lost].join(" ")), o.number, { name });
        else tell(o, { name, done: "moved", doing: "moving" });
      }
    },
    group: async (devices) => {
      const all = devices.filter((id) => song.is(id as Ref, "node")) as Id[];
      if (!all.length) return void say({ id: "select first", text: "Select devices first: Shift-click them." });
      const o = await change([{ do: "group", as: "?rack", nodes: all }]);
      if (o.is !== "done") return void tell(o, { name: "The rack", done: "made", doing: "making", bare: true });
      const rack = o.ids?.["?rack"];
      notice("grouped", `${all.length === 1 ? "1 device" : `${all.length} devices`} grouped into a rack.`, o.number, { name: (rack && song.is(rack as Ref, "rack")?.name) ?? "Rack" });
      return rack;
    },
    rack: async (rack, does) => {
      const r = song.is(rack as Ref, "rack");
      if (!r) return;
      const id = r.id as Id, name = r.name, { nodes } = dawai.known(), in_ = song.naming(r.id, "node").filter((n) => n.rack === r.id && n.is !== "macro");
      if (does === "ungroup") {
        const { music } = dawai.known(), first = music && channels(music).flatMap((t) => [...t.nodes, ...t.controls]).find((n) => n.rack === r.id)?.id;
        // Only a rack's knob can be pinned, so ungrouping takes a pin away.
        const pinned = song.naming(r.id, "node").filter((n) => n.rack === r.id && n.pinned).map((n) => n.name);
        const o = await change([{ do: "ungroup", id }]);
        if (o.is !== "done") return tell(o, { name, done: "ungrouped", doing: "ungrouping" });
        const lost = pinned.length ? ` ${and(pinned)} ${pinned.length === 1 ? "isn't" : "aren't"} pinned any more.` : "";
        notice("ungrouped", curly(`Ungrouped ${name}.${lost}`), o.number, { name });
        return first;
      }
      if (does === "remove") {
        const held = in_.reduce((sum, n) => sum + 1 + inside(n.id), 0), o = await change([{ do: "take_out_rack", id }]);
        if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
        const lost = [...new Set((o.outcome?.lost_trigger ?? []).flatMap((x) => trackOf(x)?.name ?? []))];
        const still = (o.outcome?.move_nothing ?? []).flatMap((x) => (song.is(x as Ref, "node") ? named(x) ?? [] : []));
        return void notice("removed box", curly(removed(name, held, lost, still)), o.number, { name });
      }
      const o = await change([{ do: "copy_rack", as: "?copy", id }]);
      if (o.is !== "done") return tell(o, { name, done: "duplicated", doing: "duplicating" });
      const copy = o.ids?.["?copy"], lower = o.outcome?.turned_down?.find((x) => x.id === copy)?.by;
      // A copy of a source plays beside the first one.
      const plays = in_.some((n) => { const is = nodes.find((x) => x.id === n.is); return !!is && (is.holds || (is.gives === "sound" && !is.inputs.includes("sound"))); });
      const says = plays ? `Copied ${name}. Both play, so it’s louder.` : `Duplicated ${name} as ${(copy && song.is(copy as Ref, "rack")?.name) ?? ""}.`;
      notice("duplicated box", curly(lower ? `${says} The copy was turned down ${lower} dB.` : says), o.number, { name });
      return copy;
    },
  };
}
