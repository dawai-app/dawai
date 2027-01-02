// What a person does to tracks, as requests to dawai, and what the notices say of it. dawai works out the name, the colour and
// what goes with a track.
import type { FromFolder, FromRack, Given, TrackActs } from "../views/model.ts";
import { curly, reason, whole, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import { rackStepsTo, stepsTo } from "./boxes.ts";
import { startOf } from "../views/bars.ts";
import { TICKS_PER_QUARTER as TICKS } from "../time/map.ts";
import type { Place } from "../views/graph/places.ts";
import type { Ref, Step } from "./messages.ts";
import type { Of } from "./held.ts";
import type { Id, Thing } from "./records.ts";
import { noteNames } from "./units.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; rename: (id: string, name: string, group?: string) => Promise<string | undefined>; notice: Notice; window: Pick<Window, "gesture"> }

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");
/** "Bass and Chords lost their sidechain." */
const each = (names: readonly string[], one: string, more: string) => (names.length ? ` ${and(names)} ${names.length === 1 ? one : more}` : "");

export const deleted = (name: string, clips: number, lostTrigger: readonly string[], nowhere: readonly string[], whose = "its") =>
  `Removed ${name}${clips ? ` and ${whose} ${clips === 1 ? "clip" : `${clips} clips`}` : ""}.${each(lostTrigger, "lost its sidechain.", "lost their sidechain.")}${each(nowhere, "now goes nowhere, so it’s silent.", "now go nowhere, so they’re silent.")}`;

/** What a copy of a track or a clip says of the players it didn't get. */
export const notCopied = (players: readonly string[], clips = 1) => {
  const whose = clips > 1 ? "Their" : "Its";
  return players.length > 1 ? ` ${whose} ${players.length} players weren’t copied.` : players.length ? ` ${whose} player, ${players[0]}, wasn’t copied.` : "";
};
export const duplicated = (name: string, copy: string, players: readonly string[]) => `Duplicated ${name} as ${copy}.${notCopied(players)}`;

const stays = (names: readonly string[], who: string) => each(names.length > 2 ? [...names.slice(0, 2), `${names.length - 2} more`] : names, `stays, as ${who} through it.`, `stay, as ${who} through them.`);

/** What's said of a sound that took another's place. `effects`: how many are on the track still. `went`: the effects and controls
 *  that went with the old one. `lost`: the boxes that lost a sidechain, each with its track. `only`: the notes it plays, if the
 *  track has some it doesn't, and `all`: whether that's every one of them. `stayed`: the effects of an old rack that other
 *  tracks go through, `through` of them. The new sound doesn't, so they aren't among `effects`. */
export const used = (track: string, sound: string, { effects, went, stayed = [], through = 1, lost, only, all }: { effects: number; went: readonly string[]; stayed?: readonly string[]; through?: number; lost: readonly string[]; only: readonly string[]; all?: boolean }) =>
  `${track} now plays ${sound}${effects ? `, through the ${effects === 1 ? "effect" : "effects"} it had` : ""}.`
  + (went.length ? ` ${and(went)} went with the old sound.` : "") + stays(stayed, through > 1 ? "other tracks go" : "another track goes") + each(lost, "lost its sidechain.", "lost their sidechain.")
  + (only.length ? ` ${sound} only plays ${and(only)}, so ${all ? "" : "some of "}${track}’s notes are silent.` : "");

/** The name, or with the next free number if it's taken, as dawai's `free_name` does: after `Chop 2` that's `Chop 3`. */
export function freeName(name: string, taken: readonly string[]) {
  const plain = (n: string) => n.replace(/\u00a0/g, " ").trim().toLowerCase(), there = new Set(taken.map(plain));
  const [, start = name, last = "1"] = /^(.*) (\d{1,3})$/.exec(name) ?? [];
  let free = name;
  for (let n = Number(last) + 1; there.has(plain(free)); n++) free = `${start} ${n}`;
  return free;
}

/** What a sound file that makes a new track is called there, and its sample: they never share a name, so that "Chop" is the
 *  track. `taken`: the names of the song's tracks, rows, samples, players and macros. */
export function trackAndSample(file: string, taken: readonly string[]) {
  const track = freeName(file.slice(0, 180), taken); // there's room for " sample": a name has 200 characters at most
  return { track, sample: freeName(`${track} sample`, [...taken, track]) };
}

let added = 0; // for a name of its own for each new track's and drop's group
/** A recording that's this little over whole bars, in quarter notes, fits in them: its length is a count of samples, and
 *  that's rarely exact. */
const OVER = 0.02;

export function trackActs({ dawai, change, tell, rename, notice, window: { gesture } }: With): TrackActs {
  const { song } = dawai, nameOf = (id: string) => song.is(id as Ref, "track")?.name ?? "Track";
  /** The track a box is in, however deep. */
  const trackOf = (node: string) => {
    for (let n = song.is(node as Ref, "node"); n; n = song.is(n.in as Ref, "node")) { const t = song.is(n.in as Ref, "track"); if (t) return t; }
    return undefined;
  };
  /** A clip in `row` of the track's, as many whole bars as the recording needs at the song's tempo, that plays it once at
   *  the note it was recorded at. It's part of `group`, so one undo takes it and the recording back. Gives the change's
   *  number. With the row gone or filled meanwhile, there's none. */
  const putClip = async (sample: Ref, track: Ref, row: string, group: string) => {
    const s = song.is(sample, "sample"), { music } = dawai.known();
    if (!s || !music || (row !== "new" && (!song.is(row as Ref, "row") || song.naming(track, "clip").some((c) => c.in === track && c.row === row)))) return undefined;
    const beats = (s.frames / s.rate) * music.tempos[0]!.bpm / 60;
    let bars = 1;
    while (startOf(music, bars + 1) < beats - OVER) bars++;
    const long = startOf(music, bars + 1);
    const note = { at: 0, pitch: Math.round(s.root ?? 60), len: Math.min(Math.max(1, Math.round(beats * TICKS)) / TICKS, long), vel: 96 };
    const o = await change([{ do: "put_clip", as: "?clip", name: s.name, loop: long, from: 0, notes: [note], to: { in: track, row: row === "new" ? "new" : row as Ref } }], group);
    if (o.is === "done") return o.number;
    tell(o, { name: "The clip", done: "added", doing: "adding" });
    return undefined;
  };
  const infoOf = (is: string) => dawai.known().nodes.find((n) => n.id === is);
  const isEffect = (is: string) => { const i = infoOf(is); return !!i && is !== "feed" && !i.holds && i.gives === "sound" && i.inputs.includes("sound"); };
  /** What a change did that put another sound on a track, or a `saved` rack. What's gone is still in the change, with its name. */
  const did = (track: string, number?: number, saved?: boolean) => {
    const facts = dawai.known().happened.find((h) => h.change.edit === number)?.change.did ?? [];
    const on = (t: Thing) => (t.kind === "node" && t.in === track && !t.own ? [t] : []);
    const made = facts.flatMap((f) => ("made" in f ? on(f.made) : [])), gone = facts.flatMap((f) => ("gone" in f ? on(f.gone) : []));
    const makes = (is: string) => { const i = infoOf(is); return !!i && (i.holds || (i.gives === "sound" && !i.inputs.includes("sound"))); };
    // A sound's box can take some notes only, such as a drum's, which takes one. The track's other notes aren't heard.
    // As the song has each now: dawai makes a box first and sets its notes after.
    const ranges = made.filter((n) => makes(n.is)).map((n) => { const set = (song.is(n.id as Ref, "node") ?? n).set; return { low: Number(set?.lowest ?? 0), high: Number(set?.highest ?? 127) }; }).sort((a, b) => a.low - b.low);
    const notes = song.naming(track as Ref, "clip").filter((c) => c.in === track).flatMap((c) => song.naming(c.id, "note"));
    const silent = ranges.length ? notes.filter((n) => !ranges.some((r) => n.pitch >= r.low && n.pitch <= r.high)) : [];
    const spelled = (p: number) => `${noteNames(song.is("song", "song")?.key ?? "No key")[p % 12]}${Math.floor(p / 12) - 1}`;
    const effects = song.naming(track as Ref, "node").filter((n) => n.in === track && !n.own && isEffect(n.is) && !made.some((m) => m.id === n.id));
    // A saved rack takes the place of the old one, and dawai leaves only what another track goes through there.
    const stay = (n: Of<"node">) => !!saved && !!n.rack && gone.some((g) => g.kind === "node" && g.rack === n.rack);
    const stayed = effects.filter(stay), ins = [track, ...stayed.map((n) => n.id)];
    const senders = new Set(ins.flatMap((to) => song.naming(to as Ref, "cable").filter((w) => w.to === to && (w.into ?? "sound") === "sound").map((w) => song.is(w.from, "track")?.id ?? trackOf(w.from)?.id)).filter((from) => from && from !== track));
    return {
      effects: effects.filter((n) => !stay(n)).length,
      stayed: stayed.map((n) => n.name),
      through: senders.size,
      went: gone.filter((n) => !makes(n.is)).map((n) => n.name),
      only: silent.length ? [...new Set(ranges.map((r) => (r.low === r.high ? spelled(r.low) : `${spelled(r.low)} to ${spelled(r.high)}`)))] : [],
      all: silent.length === notes.length,
    };
  };
  return {
    addTrack: async (after) => {
      // One group, with the name that's typed next, so one undo takes back the whole track.
      const group = `add track ${gesture()} ${++added}`, o = await change([{ do: "add_track", as: "?track", ...(after && { after: after as Ref }) }], group);
      tell(o, { name: "The new track", done: "added", doing: "adding" });
      const id = o.is === "done" ? o.ids?.["?track"] : undefined;
      return id ? { id, group } : undefined;
    },
    addSound: async (what: Given | FromFolder | FromRack, to?: string, instead?: boolean, place?: Place, row?: string) => {
      // One from a folder comes into the song in the same edit, unless the song has that file already.
      const brought = "file" in what && !what.same ? "?sample" : undefined;
      const given = "saved" in what ? { saved: what.saved } : "sound" in what ? what : { sample: ("file" in what ? what.same ?? "?sample" : what.sample) as Ref };
      // dawai puts an effect last, so one that's wanted elsewhere is moved there in the same edit. The end of a track is
      // where it is already, but not on Master, where a limiter goes after the level. A Notes box that's gone meanwhile
      // leaves it at the end.
      const elsewhere = place && to && (place.on === to || song.is(place.on as Ref, "node")) && (place.before !== undefined || place.on !== to || to === "main");
      // A recording's length is in the song only once it's there, so the clip is a second edit, undone with the first.
      const group = row === undefined ? undefined : `drop ${gesture()} ${++added}`;
      const steps: Step[] = [...(brought && "file" in what ? [{ do: "add_sample", as: brought, file: what.file } as const] : []), { do: "add_sound", as: "?new", ...given, ...(to && { to: to as Ref }), ...(to && instead && { instead: true as const }) }, ...(elsewhere ? ("saved" in what ? rackStepsTo : stepsTo)(dawai, "?new", to, place) : [])];
      // A new track would take its sample's name, and the sample is numbered when the file is read: so the track is made
      // first, with its name, and the sample is renamed once the track has its devices. A set after the track is made would
      // leave History with the name it was born with, which it shows once that's undone.
      const names = brought && !to && "file" in what ? trackAndSample(what.name, [...song.all("track"), ...song.all("row"), ...song.all("sample"), ...song.all("player"), ...song.naming("song", "node")].map((x) => x.name)) : undefined;
      const named: Step[] = names && "file" in what ? [{ do: "add_track", as: "?new", name: names.track }, { do: "add_sample", as: "?sample", file: what.file }, { do: "add_sound", sample: "?sample", to: "?new" }, { set: "?sample", field: "name", now: names.sample }] : steps;
      let o = await change(named, group);
      // A drop never fails over a name: the sound comes in with the names dawai gives.
      if (o.is === "refused" && names) o = await change(steps, group);
      // Why not stands under the row that was pressed.
      if (o.is === "refused") return { wrong: curly(reason(o.why)) };
      if (o.is !== "done") return void tell(o, { name: "The sound", done: "added", doing: "adding" });
      if ("saved" in what) {
        const rack = o.ids?.["?new"], made = rack ? song.is(rack as Ref, "rack") : undefined, name = made?.name ?? what.name, track = made?.in ?? to;
        const effect = what.sort !== "instrument", by = Math.round(o.outcome?.turned_down?.find((x) => x.id === rack)?.by ?? 0);
        const quieter = by >= 1 ? ` It’s ${by} dB quieter so it isn’t suddenly loud.` : "";
        const lost = (o.outcome?.lost_trigger ?? []).flatMap((x) => { const n = song.is(x as Ref, "node"), t = trackOf(x); return n && t ? [`${t.name}’s ${n.name}`] : []; });
        const says = to && instead ? used(nameOf(to), name, { ...did(to, o.number, true), lost }) : effect ? `Added ${name} to ${nameOf(to ?? "")}.` : to ? `${nameOf(to)} now plays ${name}.` : `Added the track ${nameOf(track ?? "")}.`;
        notice("added sound", curly(says + quieter), o.number);
        return { id: effect ? rack : to ?? track };
      }
      const id = o.ids?.["?new"], sound = "sound" in what ? dawai.known().sounds.find((s) => s.id === what.sound) : undefined;
      const name = "sound" in what ? sound?.name : "file" in what ? names?.track ?? song.is((what.same ?? o.ids?.["?sample"]) as Ref, "sample")?.name ?? what.name : song.is(what.sample as Ref, "sample")?.name;
      if (to && instead) {
        const lost = (o.outcome?.lost_trigger ?? []).flatMap((x) => { const n = song.is(x as Ref, "node"), t = trackOf(x); return n && t ? [`${t.name}’s ${n.name}`] : []; });
        notice("added sound", curly(used(nameOf(to), name ?? "it", { ...did(to, o.number), lost })), o.number);
        return { id };
      }
      // An effect's id is the new box's, which may have a number after its name.
      const says = sound?.sort === "effect" ? `Added ${song.is(id as Ref, "node")?.name ?? name} to ${nameOf(to ?? "")}.` : to ? `${nameOf(to)} now plays ${name}.` : `Added the track ${nameOf(id ?? "")}.`;
      const sample = "sample" in what ? what.sample : "file" in what ? what.same ?? o.ids?.["?sample"] : undefined;
      const clip = group && to && sample ? await putClip(sample as Ref, to as Ref, row!, group) : undefined;
      if (clip !== undefined) whole.set(dawai, (whole.get(dawai) ?? new Map()).set(clip, `added ${name} to ${nameOf(to!)}, with its clip`));
      notice("added sound", curly(says), clip ?? o.number);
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
    removeTracks: async (ids) => {
      // Without those that someone else has removed meanwhile.
      const there = ids.filter((id) => song.is(id as Ref, "track")), [first] = there;
      if (!first) return;
      const name = there.length === 1 ? nameOf(first) : `${there.length} tracks`;
      const clips = there.reduce((n, id) => n + song.naming(id as Ref, "clip").filter((c) => c.in === id).length, 0), o = await change(there.map((id) => ({ remove: id as Id })));
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      const lost = [...new Set((o.outcome?.lost_trigger ?? []).flatMap((x) => trackOf(x)?.name ?? []))];
      const nowhere = (o.outcome?.go_nowhere ?? []).filter((id) => !there.includes(id)).map(nameOf);
      notice("deleted track", curly(deleted(name, clips, lost, nowhere, there.length === 1 ? "its" : "their")), o.number);
    },
    lostTrack: (id, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id);
      // Your own, or nobody knows: nothing to say. Of a soloed one, `useLostSolo` says more.
      if (!by || by.who === you || dawai.known().lostSolo?.number === by.number) return;
      notice("lost track", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”.`), by.number, { back: "Undo theirs", folds: false });
    },
  };
}
