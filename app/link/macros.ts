// What a person does to a macro's list, as requests to dawai, and what the notices say of it.
import { channels, type Act, type MoveTarget } from "../views/model.ts";
import { curly, reason, sentence, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Of } from "./held.ts";
import { ON_TEMPO, nameOf } from "./shown.ts";
import { FIRST_TEMPO, firstAmount } from "./units.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice; turn: (id: string, which: string, at: number, called?: string, exact?: number) => unknown; rename: (id: string, name: string, group?: string) => Promise<string | undefined>; window: Pick<Window, "gesture"> }

let made = 0; // for a name of its own for each new macro's group
const KNOB = /^Knob \d+$/; // a rack's knob that still has the name it was made with

export const deletedMacro = (name: string, moves: number) => `Removed ${name}.${moves ? ` It moved ${moves === 1 ? "1 thing" : `${moves} things`}.` : ""}`;

/** "Removed Energy, unpinned Dirt.", or with more of either "Removed 2 macros, unpinned 3 knobs." */
export function removedWords(removed: string[], unpinned: string[]) {
  const one = removed.length < 2 && unpinned.length < 2, of = (all: string[], noun: string) => (one ? all[0]! : all.length === 1 ? `1 ${noun}` : `${all.length} ${noun}s`);
  const words = [removed.length && `removed ${of(removed, "macro")}`, unpinned.length && `unpinned ${of(unpinned, "knob")}`].filter(Boolean).join(", ");
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}.`;
}

export const ONLY_MACROS = "Only a macro can move the tempo.";

/** The box and the setting that a `MoveTarget` stands for, if the song has them. */
export function settingAt(dawai: Dawai, to: MoveTarget) {
  const { song } = dawai;
  if ("tempo" in to) return undefined;
  const node = "box" in to ? song.is(to.box as Ref, "node") : song.naming(to.track as Ref, "node").find((n) => n.in === to.track && n.own && n.is === "level");
  const all = dawai.known().nodes.find((n) => n.id === node?.is)?.settings, s = typeof to.setting === "number" ? all?.[to.setting] : all?.find((x) => x.id === to.setting);
  return node && s ? { node, s } : undefined;
}

export function macroActs({ dawai, change, tell, notice, turn, rename, window: { gesture } }: With): Pick<Act, "macro" | "renameMacro" | "renameRack" | "addMacro" | "addKnob" | "connectMacro" | "setAmount" | "unlink" | "removeMacro" | "removeSeveral" | "lostMacro" | "alreadyConnected" | "laneOf" | "pin"> {
  const { song } = dawai;
  /** A macro with the next free number, and the group that takes it and its name back in one. */
  const newMacro = () => {
    const names = new Set(song.all("node").filter((n) => n.is === "macro").map((n) => n.name));
    let n = 1;
    while (names.has(`Macro ${n}`)) n++;
    const name = `Macro ${n}`, make: Step = { make: { id: "?macro", kind: "node", in: "song" as Ref, is: "macro", name, on: true } };
    return { name, make, group: `add macro ${gesture()} ${++made}` };
  };
  /** The name a rack's new knob takes from the first thing it's mapped to, or nothing if it has one of its own already. */
  const firstName = (by: Of<"node">, setting: string) => {
    if (by.rack === undefined || !KNOB.test(by.name) || song.naming(by.id, "cable").some((w) => w.from === by.id)) return undefined;
    // Everything on a track shares its names, also what's in a box there.
    const trackOf = (at: string): string => { const box = song.is(at as Ref, "node"); return box ? trackOf(box.in as string) : at; };
    const track = trackOf(by.in as string), there = [...song.all("node"), ...song.all("rack"), ...song.all("clip")];
    const taken = new Set(there.filter((x) => x.id !== by.id && trackOf(x.in as string) === track).map((x) => (x.name ?? "").trim().toLowerCase()));
    let name = setting;
    for (let n = 2; taken.has(name.toLowerCase()); n++) name = `${setting} ${n}`;
    return name;
  };
  /** The macro whose link to the tempo this is. */
  const onTempo = (id: string) => (id.startsWith(ON_TEMPO) ? song.is(id.slice(ON_TEMPO.length) as Ref, "node") : undefined);
  /** Connecting moves nothing yet: the tempo follows the macro's next turn. */
  const connectTempo = async (macro: string | undefined, quiet?: boolean) => {
    const by = macro === undefined ? undefined : song.is(macro as Ref, "node");
    if (macro !== undefined && !by) return;
    if (by && by.is !== "macro") return { refused: ONLY_MACROS };
    if (by && by.tempo !== undefined) return { macro: by.id, link: ON_TEMPO + by.id };
    const fresh = by ? undefined : newMacro(), name = by?.name ?? fresh!.name;
    const o = await change([...(fresh ? [fresh.make] : []), { set: by?.id ?? ("?macro" as Ref), field: "tempo", now: FIRST_TEMPO }], fresh?.group);
    if (o.is === "refused" && quiet) return { refused: sentence(o.why.wrong).trim() };
    if (o.is !== "done") return void tell(o, { name, done: "connected", doing: "connecting" });
    const id = by?.id ?? o.ids?.["?macro"];
    if (!id) return;
    notice("connected macro", curly(`${name} moves the tempo when it’s turned.`), o.number, { name });
    return { macro: id, link: ON_TEMPO + id, ...(fresh && { group: fresh.group }) };
  };
  /** Of one connection. Why not stands under its row. */
  const link = async (id: string, step: Step, done: string, doing: string) => {
    const w = song.is(id as Ref, "cable"), from = w ? song.is(w.from, "node") : onTempo(id);
    if (!from) return;
    const o = await change([step]);
    if (o.is === "refused") return reason(o.why);
    tell(o, { name: nameOf(from, dawai.known().nodes.find((n) => n.id === from.is)), done, doing });
  };
  return {
    macro: (id, value, exact) => void turn(id, "value", value, song.is(id as Ref, "node")?.name, exact),
    renameMacro: rename,
    renameRack: rename,
    pin: async (id, on) => {
      const knob = song.is(id as Ref, "node");
      if (!knob) return;
      const o = await change([{ set: knob.id, field: "pinned", ...(on && { now: true }) }]);
      if (o.is !== "done") return tell(o, { name: knob.name, done: on ? "pinned" : "unpinned", doing: on ? "pinning" : "unpinning" });
      notice("pinned knob", curly(`${on ? "Pinned" : "Unpinned"} ${knob.name}.`), o.number, { name: knob.name });
    },
    laneOf: (to) => {
      const at = settingAt(dawai, to), id = at && `${at.node.id} ${at.s.id}`;
      return id !== undefined && dawai.lane(id) ? id : undefined;
    },
    addMacro: async () => {
      const { name, make, group } = newMacro(), o = await change([make], group);
      tell(o, { name, done: "added", doing: "adding" });
      const id = o.is === "done" ? o.ids?.["?macro"] : undefined;
      return id ? { id, group } : undefined;
    },
    addKnob: async (rack) => {
      const o = await change([{ do: "add_macro", as: "?knob", in: rack as Ref, name: "Knob 1" }]);
      const id = o.is === "done" ? o.ids?.["?knob"] : undefined;
      tell(o, { name: (id && song.is(id, "node")?.name) || "Knob", done: "added", doing: "adding" });
      return id;
    },
    connectMacro: async (macro, to, quiet) => {
      if ("tempo" in to) return connectTempo(macro, quiet);
      const at = settingAt(dawai, to), by = macro === undefined ? undefined : song.is(macro as Ref, "node");
      if (!at || (macro !== undefined && !by)) return;
      const { node, s } = at;
      if (!s.amount) return { refused: "This can be set, but not moved." };
      const there = by && song.naming(by.id, "cable").find((w) => w.from === by.id && w.to === node.id && w.into === s.id);
      if (by && there) return { macro: by.id, link: there.id };
      const fresh = by ? undefined : newMacro(), called = by && by.is === "macro" ? firstName(by, s.name) : undefined;
      const name = called ?? (!by ? fresh!.name : by.is === "macro" ? by.name : nameOf(by, dawai.known().nodes.find((n) => n.id === by.is)));
      const cable: Step = { make: { id: "?cable", kind: "cable", from: by?.id ?? ("?macro" as Ref), to: node.id, into: s.id, amount: firstAmount({ unit: s.unit, moves: s.moves, ...s.amount }) } };
      const o = await change([...(fresh ? [fresh.make] : []), cable, ...(called ? [{ set: by!.id, field: "name", now: called } as Step] : [])], fresh?.group);
      // Only what's wrong, such as which way a loop goes: how to mend it is written for agents.
      if (o.is === "refused" && quiet) return { refused: sentence(o.why.wrong).trim() };
      if (o.is !== "done") return void tell(o, { name, done: "connected", doing: "connecting" });
      const id = by?.id ?? o.ids?.["?macro"], link = o.ids?.["?cable"];
      if (!id || !link) return;
      const music = dawai.known().music;
      const source = music && [...music.macros, ...(music.racks ?? []).flatMap((r) => r.knobs), ...channels(music).flatMap((t) => t.controls)].find((x) => x.id === id), says = source?.links?.find((l) => l.id === link)?.says;
      notice("connected macro", curly(`${name} moves ${says ?? "it"}.`), o.number, { name });
      return { macro: id, link, ...(fresh && { group: fresh.group }) };
    },
    setAmount: (id, amount) => { const by = onTempo(id); return link(id, by ? { set: by.id, field: "tempo", now: amount } : { set: id as Ref, field: "amount", now: amount }, "changed", "changing"); },
    unlink: (id) => { const by = onTempo(id); return link(id, by ? { set: by.id, field: "tempo" } : { remove: id as Ref }, "changed", "changing"); },
    removeMacro: async (id, name, moves) => {
      if (!song.is(id as Ref, "node")) return;
      const o = await change([{ remove: id as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      notice("deleted macro", curly(deletedMacro(name, moves)), o.number, { name });
    },
    alreadyConnected: () => notice("connected macro", "Already connected."),
    removeSeveral: async (knobs) => {
      // What someone else has taken meanwhile is left out.
      const there = knobs.filter((k) => song.is(k.id as Ref, "node")), gone = there.filter((k) => !k.rack), unpinned = there.filter((k) => k.rack);
      if (!there.length) return;
      const o = await change(there.map((k): Step => (k.rack ? { set: k.id as Ref, field: "pinned" } : { remove: k.id as Ref })));
      const name = `${there.length} knobs`;
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      notice(gone.length ? "deleted macro" : "pinned knob", curly(removedWords(gone.map((k) => k.name), unpinned.map((k) => k.name))), o.number, { name });
    },
    lostMacro: (id, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id);
      // Your own, or nobody knows: nothing to say.
      if (by && by.who !== you) notice("lost macro", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”.`), by.number, { back: "Undo theirs" });
    },
  };
}
