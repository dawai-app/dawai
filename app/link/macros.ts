// What a person does to a macro's list, as requests to dawai, and what the notices say of it.
import type { Act, MoveTarget } from "../views/model.ts";
import { curly, reason, sentence, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import { nameOf } from "./shown.ts";
import { firstAmount } from "./units.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice; window: Pick<Window, "gesture"> }

let made = 0; // for a name of its own for each new macro's group

export const deletedMacro = (name: string, moves: number) => `Deleted ${name}.${moves ? ` It moved ${moves === 1 ? "1 thing" : `${moves} things`}.` : ""}`;

/** The box and the setting that a `MoveTarget` stands for, if the song has them. */
export function settingAt(dawai: Dawai, to: MoveTarget) {
  const { song } = dawai;
  const node = "box" in to ? song.is(to.box as Ref, "node") : song.naming(to.track as Ref, "node").find((n) => n.in === to.track && n.own && n.is === "level");
  const all = dawai.known().nodes.find((n) => n.id === node?.is)?.settings, s = typeof to.setting === "number" ? all?.[to.setting] : all?.find((x) => x.id === to.setting);
  return node && s ? { node, s } : undefined;
}

export function macroActs({ dawai, change, tell, notice, window: { gesture } }: With): Pick<Act, "addMacro" | "connectMacro" | "setAmount" | "unlink" | "removeMacro" | "lostMacro" | "laneOf"> {
  const { song } = dawai;
  /** A macro with the next free number, and the group that takes it and its name back in one. */
  const newMacro = () => {
    const names = new Set(song.all("node").filter((n) => n.is === "macro").map((n) => n.name));
    let n = 1;
    while (names.has(`Macro ${n}`)) n++;
    const name = `Macro ${n}`, make: Step = { make: { id: "?macro", kind: "node", in: "song" as Ref, is: "macro", name, on: true } };
    return { name, make, group: `add macro ${gesture()} ${++made}` };
  };
  /** Of one connection. Why not stands under its row. */
  const link = async (id: string, step: Step, done: string, doing: string) => {
    const w = song.is(id as Ref, "cable"), from = w && song.is(w.from, "node");
    if (!from) return;
    const o = await change([step]);
    if (o.is === "refused") return reason(o.why);
    tell(o, { name: from.name, done, doing });
  };
  return {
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
    connectMacro: async (macro, to, quiet) => {
      const at = settingAt(dawai, to), by = macro === undefined ? undefined : song.is(macro as Ref, "node");
      if (!at || (macro !== undefined && !by)) return;
      const { node, s } = at;
      if (!s.amount) return { refused: "This can be set, but not moved." };
      const there = by && song.naming(by.id, "cable").find((w) => w.from === by.id && w.to === node.id && w.into === s.id);
      if (by && there) return { macro: by.id, link: there.id };
      const fresh = by ? undefined : newMacro(), name = !by ? fresh!.name : by.is === "macro" ? by.name : nameOf(by, dawai.known().nodes.find((n) => n.id === by.is));
      const cable: Step = { make: { id: "?cable", kind: "cable", from: by?.id ?? ("?macro" as Ref), to: node.id, into: s.id, amount: firstAmount({ unit: s.unit, moves: s.moves, ...s.amount }) } };
      const o = await change(fresh ? [fresh.make, cable] : [cable], fresh?.group);
      // Only what's wrong, such as which way a loop goes: how to mend it is written for agents.
      if (o.is === "refused" && quiet) return { refused: sentence(o.why.wrong).trim() };
      if (o.is !== "done") return void tell(o, { name, done: "connected", doing: "connecting" });
      const id = by?.id ?? o.ids?.["?macro"], link = o.ids?.["?cable"];
      if (!id || !link) return;
      // An LFO or envelope has no list that words what it moves. It's on the same track, so the box says enough.
      const box = by && by.is !== "macro" ? dawai.known().music?.tracks.flatMap((t) => t.nodes).find((n) => n.id === node.id)?.name : undefined;
      const says = box ? `${box} ${s.name.toLowerCase()}` : dawai.known().music?.macros.find((m) => m.id === id)?.links.find((l) => l.id === link)?.says;
      notice("connected macro", curly(`${name} moves ${says ?? "it"}.`), o.number, { name });
      return { macro: id, link, ...(fresh && { group: fresh.group }) };
    },
    setAmount: (id, amount) => link(id, { set: id as Ref, field: "amount", now: amount }, "changed", "changing"),
    unlink: (id) => link(id, { remove: id as Ref }, "changed", "changing"),
    removeMacro: async (id, name, moves) => {
      if (!song.is(id as Ref, "node")) return;
      const o = await change([{ remove: id as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "deleted", doing: "deleting" });
      notice("deleted macro", curly(deletedMacro(name, moves)), o.number, { name });
    },
    lostMacro: (id, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id);
      // Your own, or nobody knows: nothing to say.
      if (by && by.who !== you) notice("lost macro", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”.`), by.number, { back: "Undo theirs" });
    },
  };
}
