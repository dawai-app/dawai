// What a person does to the boxes in a track's sound, as requests to dawai, and what the notices say of it. dawai works out the
// cables and what a copy is called.
import type { Place } from "../views/graph/places.ts";
import { channels, type Act, type Said } from "../views/model.ts";
import { curly, sentence, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import { brokeOf, withPlay } from "./failed.ts";
import type { Ref, Step } from "./messages.ts";
import type { Of } from "./held.ts";
import type { Id } from "./records.ts";
import { inSentence } from "./shown.ts";
import { firstAmount } from "./units.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; say: (m: Said) => void; change: Dawai["edit"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");

export const removed = (name: string, inside: number, lostTrigger: readonly string[], still: readonly string[]) =>
  `Removed ${name}${inside ? ` and the ${inside === 1 ? "device" : `${inside} devices`} in it` : ""}.`
  + (lostTrigger.length ? ` ${and(lostTrigger)} lost ${lostTrigger.length === 1 ? "its" : "their"} sidechain.` : "")
  + (still.length ? ` ${and(still)} now ${still.length === 1 ? "moves" : "move"} nothing.` : "");

/** A cable that's gone because a box went into a Notes box or out of one, in words: `who` sent something to `what`. */
export const lostWay = (who: string, what: string, into: string, setting: string | undefined) => {
  return into === "trigger" ? `${what} lost its sidechain.` : setting ? `${who} no longer moves ${what} ${inSentence(setting)}.` : `${who} no longer goes into ${what}.`;
};

/** What's said of a device that's on another track now, or nothing: only what couldn't have been expected. `by`: how many dB
 *  it was turned down. `lost`: what didn't come along. */
export const arrived = (name: string, now: string, track: string, by: number, lost: readonly string[]) => {
  const renamed = now !== name, quieter = by >= 1 ? Math.round(by) : 0;
  if (!renamed && !quieter && !lost.length) return undefined;
  const first = `${name} is on ${track} now` + (renamed ? `, as ${now}` : "") + (quieter ? `, ${quieter} dB quieter so it isn’t suddenly loud` : "") + ".";
  return [first, ...lost].join(" ");
};

/** What's said once a box is another: what it had that the new one has no place for, by the settings' names. */
export const changed = (name: string, is: string, gone: readonly string[], moved: readonly string[], more: boolean) =>
  `${name} is ${/^([aeio]|FM|LFO)/.test(is) ? "an" : "a"} ${is} now.`
  + (gone.length > 2 ? ` ${gone.length} settings are gone.`
    : gone.length ? ` ${moved.length ? `${gone.join(", ")} and what moved ${moved.length < gone.length ? and(moved) : gone.length > 1 ? "them" : "it"}` : and(gone)} ${gone.length > 1 || moved.length ? "are" : "is"} gone.` : "")
  + (more ? " Some of what was connected is gone." : "");

/** Right before `to.before`, or last in what `to.on` names, on the track the device is on. */
export function stepsTo(dawai: Dawai, device: string, track: string, to: Place): Step[] {
  const { song } = dawai;
  const id = device as Id, { music } = dawai.known(), shown = music && channels(music).find((t) => t.id === track);
  const after = (other: string): Step => ({ do: "move_node", id, after: other as Id });
  const part = (is: string) => song.naming(track as Ref, "node").find((x) => x.in === track && x.own && x.is === is);
  const level = part("level")?.id;
  const late = (x: { id: string; inside?: string }) => !x.inside && shown!.late !== undefined && shown!.nodes.findIndex((y) => y.id === x.id) >= shown!.late;
  const row = (shown?.nodes ?? []).filter((x) => x.id !== id && x.inside !== id && !x.loose && (x.inside ?? track) === to.on && late(x) === !!to.late);
  const next = row.findIndex((x) => x.id === to.before), there = row[next], before = row[next - 1];
  if (there) {
    // What several sounds go into, or none, can't be named by what comes before: the two change places instead.
    if (before && !there.fed?.length && !there.apart) return [after(before.id)];
    if (!there.takes) return [after(there.id)];
    if (to.late && !before && level) return [after(level)];
    return [after(there.id), { do: "move_node", id: there.id as Id, after: id }];
  }
  if (to.late) return level || row.length ? [after(row.at(-1)?.id ?? level!)] : [{ do: "move_node", id, in: to.on as Id }];
  // On Master "last" would take a limiter past the level, so it's named by what goes into the level's mute now.
  if (track === "main" && to.on === track) {
    const mute = part("mute")?.id, into = mute ? song.naming(mute, "cable").filter((w) => w.to === mute && (w.into ?? "sound") === "sound") : [];
    if (into.length === 1 && into[0]!.from !== id) return [after(into[0]!.from)];
  }
  return [{ do: "move_node", id, in: to.on as Id }];
}

/** The same for a rack that's just been added at the end of a track's sound: right before `to.before`, or at the end. Only
 *  what comes before a place can be named for a rack, so where there's nothing, what stands there moves after it. */
export function rackStepsTo(dawai: Dawai, rack: string, track: string, to: Place): Step[] {
  const { song } = dawai, id = rack as Id, { music } = dawai.known(), shown = music && channels(music).find((t) => t.id === track);
  const after = (other: string): Step => ({ do: "move_rack", id, after: other as Id });
  const part = (is: string) => song.naming(track as Ref, "node").find((x) => x.in === track && x.own && x.is === is);
  const level = part("level")?.id;
  const late = (x: { id: string }) => shown!.late !== undefined && shown!.nodes.findIndex((y) => y.id === x.id) >= shown!.late;
  const row = (shown?.nodes ?? []).filter((x) => !x.inside && !x.loose && late(x) === !!to.late);
  const next = row.findIndex((x) => x.id === to.before), there = row[next], before = row[next - 1];
  if (there) {
    if (before && !there.fed?.length && !there.apart) return [after(before.rack ?? before.id)];
    if (to.late && !before && level) return [after(level)];
    const first = (there.rack ?? there.id) as Id;
    return [after(first), there.rack ? { do: "move_rack", id: first, after: id } : { do: "move_node", id: first, after: id }];
  }
  if (to.late) return [after(row.at(-1)?.rack ?? row.at(-1)?.id ?? level!)];
  if (track === "main") {
    const mute = part("mute")?.id, into = mute ? song.naming(mute, "cable").filter((w) => w.to === mute && (w.into ?? "sound") === "sound") : [];
    if (into.length === 1) return [after(song.is(into[0]!.from as Ref, "node")?.rack ?? into[0]!.from)];
  }
  return [];
}

export function boxActs({ dawai, ask, change, tell, named, notice, say }: With): Pick<Act, "box" | "rack" | "group" | "sendSound" | "boxIs" | "swapNode" | "moveBox"> {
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
  /** What to say of each cable of these, if it's gone after a move. What's gone can't be looked at afterwards. */
  const waysOf = (ids: readonly Ref[]) => {
    const { nodes } = dawai.known(), type = (id: string) => nodes.find((x) => x.id === song.is(id as Ref, "node")?.is);
    return new Map(ids.flatMap((id) => song.naming(id, "cable")).map((w) => {
      const setting = type(w.to)?.settings.find((s) => s.id === w.into)?.name;
      return [w.id as string, lostWay(named(w.from) ?? "", named(w.to) ?? "", w.into ?? "sound", setting)];
    }));
  };
  /** The box that's asked for, and every box the steps move: with two that change places, it may be the other one. */
  const movedBy = (id: Id, steps: readonly Step[]) => [...new Set([id, ...steps.flatMap((s) => ("do" in s && s.do === "move_node" ? [s.id] : []))])];
  const lostOf = (ways: ReadonlyMap<string, string>, cleared: readonly { id: string }[] = []) => [...new Set(cleared.flatMap((c) => ways.get(c.id) ?? []))];
  /** A move in a track's sound. It's said only when something didn't come along, such as a rack's knob. */
  const moved = async (id: Id, name: string, steps: Step[]) => {
    const ways = waysOf(movedBy(id, steps)), o = await change(steps);
    tell(o, { name, done: "moved", doing: "moving" });
    if (o.is !== "done") return false;
    const lost = lostOf(ways, o.outcome?.cleared);
    if (lost.length) notice("moved box", curly([`Moved ${name}.`, ...lost].join(" ")), o.number, { name });
    return true;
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
  const across = async (n: Of<"node">, name: string, into: string | undefined, at?: Step[]) => {
    const { nodes } = dawai.known(), type = (id: string) => nodes.find((x) => x.id === song.is(id as Ref, "node")?.is);
    const here = type(n.id), track = trackOf(n.id);
    if (!track) return;
    // Out of a box, an effect goes right after it, and so on that box's sound alone. A control has no place in the sound.
    const step: Step = into !== undefined ? { do: "move_node", id: n.id as Id, in: into as Id }
      : here?.gives === "control" ? { do: "move_node", id: n.id as Id, in: track.id as Id }
      : { do: "move_node", id: n.id as Id, after: n.in as Id };
    const box = named(into ?? n.in);
    const ways = waysOf(movedBy(n.id as Id, at ?? [step]));
    const effect = !!here && here.gives === "sound" && here.inputs.includes("sound");
    const others = song.naming(track.id as Ref, "node").some((x) => x.in === track.id && x.id !== into && !x.own && (type(x.id)?.holds || (type(x.id)?.gives === "sound" && !type(x.id)?.inputs.includes("sound"))));
    const fewer = into !== undefined && effect && others && !onlyFrom(n.id, into);
    const o = await change(at ?? [step]);
    if (o.is !== "done") return void tell(o, { name, done: "moved", doing: "moving" });
    const lost = lostOf(ways, o.outcome?.cleared);
    // A source that plays no notes, such as Noise, is only held back by its box.
    const always = into === undefined && here?.gives === "sound" && !here.inputs.includes("sound");
    const says = [`Moved ${name} ${into !== undefined ? "into" : "out of"} ${box}.`, ...(fewer ? [`Only ${box} goes through it now.`] : []), ...(always ? ["It sounds all the time now, not only with notes."] : []), ...lost];
    notice("moved box", curly(says.join(" ")), o.number, { name });
    return true;
  };
  /** To the end of another track's sound, and what's said of it: only what couldn't have been expected. */
  const toTrack = async (n: Of<"node">, name: string, track: string) => {
    const all = [n];
    for (const x of all) all.push(...song.naming(x.id, "node").filter((y) => y.in === x.id));
    const ways = waysOf(all.map((x) => x.id));
    const clips = new Map(all.flatMap((x) => song.naming(x.id, "curve")).flatMap((c) => (c.in ? [[c.id as string, c.in as string] as const] : [])));
    const o = await change([{ do: "move_node", id: n.id as Id, in: track as Id }]);
    if (o.is !== "done") return tell(o, { name, done: "moved", doing: "moving" }), false;
    const by = o.outcome?.turned_down?.find((x) => x.id === n.id)?.by ?? 0, now = named(n.id) ?? name, cleared = o.outcome?.cleared ?? [];
    const lost = lostOf(ways, cleared), gone = new Set(cleared.flatMap((c) => clips.get(c.id) ?? [])).size;
    if (gone) lost.unshift(`Its automation in ${gone} ${gone === 1 ? "clip" : "clips"} was removed.`); // its own first, then what no longer moves it
    const says = arrived(name, now, named(track) ?? "the other track", by, lost);
    if (says) notice("moved box", curly(says), o.number, { name: now });
    return true;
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
      const says = s ? `${name} moves ${where === "the mixer" ? inSentence(s.name) : `${where} ${inSentence(s.name)}`}.`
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
    moveBox: async (box, to) => {
      const n = song.is(box as Ref, "node"), name = named(box), track = n && trackOf(n.id);
      if (!n || name === undefined || !track) return false;
      const there = song.is(to.on as Ref, "track") ?? trackOf(to.on);
      if (!there) return false;
      if (there.id !== track.id) return toTrack(n, name, there.id);
      const steps = stepsTo(dawai, n.id, track.id, to), from = song.is(n.in as Ref, "node")?.id;
      // Into a Notes box or out of one, it says what the menu's move says.
      if (to.on !== (from ?? track.id)) return (await across(n, name, to.on === track.id ? undefined : to.on, steps)) === true;
      return moved(n.id as Id, name, steps);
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
      if (does === "out") return void (await across(n, name, undefined));
      if (does.startsWith("into ")) return void (await across(n, name, does.slice(5)));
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
        await moved(id, name, [step]);
      }
    },
    group: async (devices) => {
      const all = devices.filter((id) => song.is(id as Ref, "node")) as Id[];
      if (!all.length) return void say({ id: "select first", text: "Select devices first: Shift-click them." });
      // One device is named. A long name is cut, so that the notice's Undo stays in sight.
      const one = all.length === 1 ? named(all[0]!) : undefined, what = one === undefined ? `${all.length} devices` : one.length > 30 ? `${one.slice(0, 29).trimEnd()}…` : one;
      const o = await change([{ do: "group", as: "?rack", nodes: all }]);
      if (o.is !== "done") return void tell(o, { name: "The rack", done: "made", doing: "making", bare: true });
      const rack = o.ids?.["?rack"];
      notice("grouped", curly(`${what} grouped into a rack.`), o.number, { name: (rack && song.is(rack as Ref, "rack")?.name) ?? "Rack" });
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
      if (does === "switch") {
        const on = r.on === false, o = await change([{ do: "switch_rack", id, on }]);
        return void tell(o, { name, done: on ? "switched on" : "switched off", doing: "switching" });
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
