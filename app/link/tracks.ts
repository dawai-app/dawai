// What a person does to tracks, as requests to dawai, and what the notices say of it. dawai works out the name, the colour and
// what goes with a track.
import type { Given, TrackActs } from "../views/model.ts";
import { curly, reason, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref } from "./messages.ts";
import type { Id } from "./records.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; rename: (id: string, name: string, group?: string) => Promise<string | undefined>; notice: Notice; window: Pick<Window, "gesture"> }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");
/** "Bass and Chords lost their trigger." */
const each = (names: readonly string[], one: string, more: string) => (names.length ? ` ${and(names)} ${names.length === 1 ? one : more}` : "");

export const deleted = (name: string, clips: number, lostTrigger: readonly string[], nowhere: readonly string[]) =>
  `Deleted ${name}${clips ? ` and its ${clips === 1 ? "clip" : `${clips} clips`}` : ""}.${each(lostTrigger, "lost its trigger.", "lost their trigger.")}${each(nowhere, "now goes nowhere, so it’s silent.", "now go nowhere, so they’re silent.")}`;

/** What a copy of a track or a clip says of the players it didn't get. */
export const notCopied = (players: readonly string[], clips = 1) => {
  const whose = clips > 1 ? "Their" : "Its";
  return players.length > 1 ? ` ${whose} ${players.length} players weren’t copied.` : players.length ? ` ${whose} player, ${players[0]}, wasn’t copied.` : "";
};
export const duplicated = (name: string, copy: string, players: readonly string[]) => `Duplicated ${name} as ${copy}.${notCopied(players)}`;

let added = 0; // for a name of its own for each new track's group

export function trackActs({ dawai, change, tell, rename, notice, window: { gesture } }: With): TrackActs {
  const { song } = dawai, nameOf = (id: string) => song.is(id as Ref, "track")?.name ?? "Track";
  /** The track a box is in, however deep. */
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) { const t = song.is(n.in as Ref, "track"); if (t) return t; }
    return undefined;
  };
  return {
    addTrack: async (after) => {
      // One group, with the name that's typed next, so one undo takes back the whole track.
      const group = `add track ${gesture()} ${++added}`, o = await change([{ do: "add_track", as: "?track", ...(after && { after: after as Ref }) }], group);
      tell(o, { name: "The new track", done: "added", doing: "adding" });
      const id = o.is === "done" ? o.ids?.["?track"] : undefined;
      return id ? { id, group } : undefined;
    },
    addSound: async (what: Given, to?: string) => {
      const o = await change([{ do: "add_sound", as: "?new", ...("sound" in what ? what : { sample: what.sample as Ref }), ...(to && { to: to as Ref }) }]);
      // Why not stands under the row that was pressed.
      if (o.is === "refused") return { wrong: curly(reason(o.why)) };
      if (o.is !== "done") return void tell(o, { name: "The sound", done: "added", doing: "adding" });
      const id = o.ids?.["?new"], sound = "sound" in what ? dawai.known().sounds.find((s) => s.id === what.sound) : undefined;
      const name = "sound" in what ? sound?.name : song.is(what.sample as Ref, "sample")?.name;
      // An effect's id is the new box's, which may have a number after its name.
      const says = sound?.sort === "effect" ? `Added ${song.is(id as Ref, "node")?.name ?? name} to ${nameOf(to ?? "")}.` : to ? `${nameOf(to)} now plays ${name}.` : `Added the track ${nameOf(id ?? "")}.`;
      notice("added sound", curly(says), o.number);
      return { id };
    },
    renameTrack: (id, name, group) => rename(id, name, group),
    duplicateTrack: async (id) => {
      const name = nameOf(id), o = await change([{ do: "copy_track", as: "?copy", id: id as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "duplicated", doing: "duplicating" });
      // `left_out` also has cables, which nobody needs to hear about.
      const players = (o.outcome?.left_out ?? []).flatMap((x) => song.is(x as Ref, "player")?.name ?? []);
      notice("duplicated track", curly(duplicated(name, nameOf(o.ids?.["?copy"] ?? ""), players)), o.number);
    },
    moveTrack: async (id, place) => {
      const o = await change([{ do: "reorder", id: id as Ref, place: place === "first" ? place : { after: place.after as Ref } }]);
      tell(o, { name: nameOf(id), done: "moved", doing: "moving" });
    },
    removeTrack: async (id) => {
      const name = nameOf(id), clips = song.naming(id as Ref, "clip").filter((c) => c.in === id).length, o = await change([{ remove: id as Id }]);
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      const lost = [...new Set((o.outcome?.lost_trigger ?? []).flatMap((x) => trackOf(x)?.name ?? []))];
      notice("deleted track", curly(deleted(name, clips, lost, (o.outcome?.go_nowhere ?? []).map(nameOf))), o.number);
    },
    lostTrack: (id, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id);
      // Your own, or nobody knows: nothing to say. Of a soloed one, `useLostSolo` says more.
      if (!by || by.who === you || dawai.known().lostSolo?.number === by.number) return;
      notice("lost track", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”.`), by.number, { back: "Undo theirs" });
    },
  };
}
