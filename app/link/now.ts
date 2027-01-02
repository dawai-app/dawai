// The rest of what the views need, besides the music itself: who's here, what's waiting and what has happened.
import { barAt, startOf, through } from "../views/bars.ts";
import { inWords } from "../views/loop.ts";
import { landsAt, type Ahead, type Change, type Changed, type Event, type Hand, type Here, type InSong, type Leaving, type LeftOut, versionCalled, type Lingering, type Looping, type Module, type MovedTempo, type Paged, type Player, type Song, type Track, type Way } from "../views/model.ts";
import type { On, Person } from "../look/index.ts";
import type { Lately } from "./changed.ts";
import type { Dawai, Known } from "./dawai.ts";
import { MOST } from "./history.ts";
import { onTheirWay } from "./going.ts";
import { backOnLine } from "./off.ts";
import { backOf, playingOf } from "./plays.ts";
import { turnedIt } from "./shown.ts";
import type { NextBar, NodeInfo, TempoTaken, Waiting, NotHeard, NotMoving, Ref, VersionOpened } from "./messages.ts";
import type { Edit, Id } from "./records.ts";
import type { Made, Music } from "./shown.ts";
import { TimeMap } from "../time/map.ts";
import { signs } from "./units.ts";

/** What goes with a refusal under a row: the waiting changes that need what was to be cancelled, or what's in the way of an
 *  undo. */
export interface More { needs?: string[]; ways?: Way[] }

/** Before there's a song, or without one. */
export const NO_MUSIC: Music = { name: "", bars: 0, time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]), tempos: [{ id: "b1", at: 0, bpm: 120, glides: false }], signatures: [{ id: "g1", at: 0, top: 4, bottom: 4 }], sections: [], tracks: [], macros: [] };

/** Which shape each agent has, by its id and by its name. People tell by it who did what, so whoever was seen first keeps theirs for
 *  as long as the window is open, also in the next song, where the same one can have another id. */
export class Shapes {
  private ids = new Map<string, number>();
  private names = new Map<string, number>();
  private last = 0;
  /** For all of those listed at once. */
  of(agents: readonly { id: string; name: string }[]): number[] {
    const taken = new Set(agents.map((a) => this.ids.get(a.id)));
    return agents.map(({ id, name }) => {
      const same = this.names.get(name), shape = this.ids.get(id) ?? (same && !taken.has(same) ? same : ++this.last);
      this.ids.set(id, shape);
      this.names.set(name, shape);
      taken.add(shape);
      return shape;
    });
  }
}

const modulesOf = (nodes: readonly NodeInfo[]) => nodes.flatMap(({ id, name, add, gives, inputs, once, notes, holds }): Module[] =>
  (add === undefined ? [] : [{ id, name, words: add, once, notes, holds, kind: gives === "control" ? "control" : inputs.includes("sound") ? "effect" : "source" }]));

/** You are the circle, and each agent has a shape of its own. */
export function peopleOf({ people, you }: Pick<Known, "people" | "you">, shapes: Shapes): ReadonlyMap<string, Person> {
  const all = shapes.of(people.filter((p) => p.id !== you)).values();
  return new Map(people.map((p) => [p.id, p.id === you ? { name: "You", shape: 0 } : { name: p.name, shape: all.next().value! }]));
}
/** Those that the top bar shows, and what each is doing. `who` doesn't say that, so a call doesn't change it. */
export const hereOf = ({ people, you }: Pick<Known, "people" | "you">, who: ReadonlyMap<string, Person>): Here[] => people.filter((p) => p.id === you || p.is).map((p) => ({ ...who.get(p.id)!, ...(p.id !== you && p.is && { is: p.is }), ...(p.old_key && { oldKey: true }) }));
export const SOMEONE: Person = { name: "Someone", shape: 1 };
/** In the middle of a sentence. */
const by = (p: Person) => (p.shape === 0 ? "you" : p.name);

/** Why there's no telling when something lands, or that it's about to. */
export const later = (w: Waiting) => (w.loading.length ? "once its sound has loaded" : w.needs.length ? "after what it needs" : w.held ? "any moment" : "when it can");

/** A waiting change in a sentence about another one: “added Rain”, by Pico. */
export const byName = (w: Waiting, by?: Person) => `“${signs(w.title)}”, by ${!by ? SOMEONE.name : by.shape === 0 ? "you" : by.name}`;

/** What it waits for, after "Waits for": the changes that have to land first, then the recordings that have to load. */
function waitsFor(w: Waiting, waiting: readonly Waiting[], who: ReadonlyMap<string, Person>, file: (name: string) => string) {
  const needs = waiting.filter((o) => w.needs.includes(o.number)).map((o) => byName(o, who.get(o.who)));
  const more = (all: string[]) => (all.length > 2 ? [all[0]!, `${all.length - 1} more`] : all).join(" and ");
  const files = w.loading.map(file);
  return [needs.length && more(needs), files.length && `${more(files)} to load`].filter(Boolean).join(", and ");
}

/** Why the song doesn't get to it, as things are now: “bar 70, after the end marker”. */
export const notReached = (w: Waiting) => (w.after_the_end ? "after the end marker" : w.not_while_looping ? "not while looping" : undefined);

/** How many of the next bars have begun by then. They're told in time, so the first one or two may have. */
export const begun = (bars: readonly NextBar[], running: number) => { const next = bars.findIndex((b) => b.running > running + 0.001); return next < 0 ? bars.length : next; };

/** The bars from here on as they'll be heard, or nothing if dawai hasn't said. */
export function aheadOf(bars: readonly NextBar[] | undefined, music: Pick<Music, "time">, beat: number, running: number): { into: number; bars: Ahead[] } | undefined {
  if (!bars) return undefined;
  const from = begun(bars, running), next = bars[from], here = barAt(music, beat), long = bars[from - 1]?.long ?? startOf(music, here + 1) - startOf(music, here);
  return { into: next ? Math.max(0, Math.min(1, 1 - (next.running - running) / long)) : through(music, beat), bars: bars.slice(from).map(({ bar, goes, waits }) => ({ bar, goes, waits })) };
}

/** How many bar lines from the one before `beat` until the running clock says `then`, as they'll be heard. */
export function countTo(then: number, music: Pick<Music, "time">, beat: number, running: number, bars: readonly NextBar[]) {
  const here = barAt(music, beat), last = bars.at(-1);
  if (!last || last.running <= running) return barAt(music, beat + Math.max(0, then - running)) - here;
  const by = begun(bars, then), past = by < bars.length ? 0 : barAt(music, startOf(music, last.bar) + then - last.running) - last.bar; // further than dawai has said
  return by - begun(bars, running) + past;
}

/** Until a ramp is there. */
export function leftOf(ends: number, music: Pick<Music, "time">, beat: number, running: number, bars: readonly NextBar[] = []) {
  const left = countTo(ends, music, beat, running, bars);
  return left > 1 ? `${left} bars left` : "1 bar left";
}

/** What's waiting, counted in bars from the one the song is in, as they'll be heard: `beat` in it, and `running` in all. The
 *  soonest first, then those nobody can say a bar for, and last those the song doesn't get to. `file`: what a recording is called. */
export function comingOf(waiting: readonly Waiting[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time">, beat: number, running: number, bars: readonly NextBar[] = [], file: (name: string) => string = (name) => name, opened?: VersionOpened): Change[] {
  const coming = new Set(onTheirWay(waiting));
  const all = waiting.map((w): Change => {
    // One that's undone isn't on its way, so nothing says what it waits for.
    const waits = !w.undone_by && waitsFor(w, waiting, who, file);
    const undone = w.undone_by && { undone: by(who.get(w.undone_by.who) ?? SOMEONE) };
    // A launch of a row, or a stop of everything, isn't about any track.
    const about = w.cue && w.tracks.length > 1 ? [] : w.tracks;
    const change = { id: String(w.number), who: who.get(w.who) ?? SOMEONE, text: opened && w.number === opened.change ? `Open ${versionCalled(opened)}` : signs(w.title), ...(w.tracks.length === 1 && { track: w.tracks[0] }), ...(about.length && { about }), ...(w.cue && { cue: true }), ...(waits && { waits }), ...undone, ...(!undone && !coming.has(w) && { undo: true as const }) };
    const never = notReached(w);
    if (never) return { ...change, bar: 0, when: `${w.asked}, ${never}` };
    // Its moment has come and only a recording is missing: it's at the next bar line until that has loaded.
    if (w.held && w.loading.length && !w.needs.length) return { ...change, bar: 1, loading: true };
    if (!w.lands || w.held) return { ...change, bar: 0, when: later(w) };
    const bar = Math.max(0, countTo(w.lands.running, music, beat, running, bars));
    // How long its ramp is, for the strip. It's at least a bar ahead until it has landed, or its Cancel would read Stop.
    const long = w.ramp_ends === undefined ? undefined : Math.max(1, countTo(w.ramp_ends, music, beat, running, bars) - bar);
    return { ...change, bar, ...(long && { long, bar: Math.max(1, bar) }), ...(w.loading.length && bar <= 1 && { loading: true }) };
  });
  const never = new Set(waiting.filter(notReached).map((w) => String(w.number)));
  const rank = (c: Change) => (never.has(c.id) ? Infinity : c.when === undefined ? landsAt(c) : c.when === "any moment" ? 0 : Number.MAX_VALUE);
  return all.sort((a, b) => (rank(a) === rank(b) ? 0 : rank(a) - rank(b)));
}

/** Whose it is only counts when it's someone else's. */
export function loopOf({ loop, takes }: Pick<Known, "loop" | "takes">, who: ReadonlyMap<string, Person>): Looping | undefined {
  if (!loop || !takes.has("loop")) return undefined;
  const { now, waiting } = loop, other = (id?: string) => { const p = id === undefined ? undefined : who.get(id) ?? SOMEONE; return p && p.shape !== 0 ? { by: p } : {}; };
  return {
    ...(now && { now: { from: now.from, to: now.to, on: now.on, ...(now.on && other(now.switched_by ?? now.by)) } }),
    ...(waiting && { waiting: { from: waiting.from, to: waiting.to, id: String(waiting.number), ...other(waiting.who) } }),
  };
}

/** What a change did, after the name of whoever did it. */
const saidOf = (c: Pick<Edit, "called" | "title">, together?: string) => signs(together ?? c.called ?? c.title);

/** The marks after the names of the tracks that were just changed, or on the knobs. `just`: from `justChanged`. */
export const marksOf = (just: ReadonlyMap<string, Lately>, who: ReadonlyMap<string, Person>): ReadonlyMap<string, Changed> => new Map([...just].map(([name, { change: c, together }]) => {
  const by = who.get(c.who) ?? SOMEONE;
  return [name, { by, what: `${by.name}: ${saidOf(c, together)}, bar ${c.bar}` }];
}));

/** The name after who did it, of the tracks that something is about: in the song as it is now, or as they were when removed. What
 *  nobody has a name for stays out. */
export function onOf(tracks: readonly string[], music: Pick<Music, "tracks">, gone: Known["gone"] = {}): On | undefined {
  const all = tracks.flatMap((id): On[] => {
    if (id === "main") return [{ name: "Master" }];
    const track = music.tracks.find((t) => t.id === id), name = track?.name ?? gone[id as Id];
    return name === undefined ? [] : [{ name, ...(track && { colour: track.colour }) }];
  });
  return all.length > 1 ? { name: `${all.length} tracks`, all: all.map((t) => t.name).join(", ") } : all[0];
}

/** Where a change is in Song: its clip, if that's on the timeline, and else its track. Nowhere if it's about several tracks, or
 *  its track or every clip it changed is gone. */
export function placeOf({ tracks, clips }: Pick<Known["happened"][number], "tracks" | "clips">, music: Pick<Music, "tracks">): InSong | undefined {
  const track = tracks?.length === 1 ? music.tracks.find((t) => t.id === tracks[0]) : undefined;
  if (!track) return undefined;
  if (!clips?.length) return { track: track.id };
  const there = (id: string) => track.placed.some((p) => p.clip.id === id), clip = clips.find(there);
  if (clip) return { track: track.id, clip };
  return track.clips.some((c) => c?.id && (clips as readonly string[]).includes(c.id)) ? { track: track.id } : undefined;
}

/** What opening a line shows of what was done. Of a group only the last change's lines are known, so they aren't shown. */
function linesOf({ edit, called, title, lines = [], group }: Known["happened"][number]["change"], together?: string): string[] {
  if (group && (together !== undefined || group.first !== edit)) return [];
  // dawai's title is left out when a line under it begins with the same words.
  return [...(called !== undefined && called !== title && !lines.some((l) => l.startsWith(title)) ? [title] : []), ...lines].map(signs);
}

/** Newest first. When an agent loops some bars, that's a line of its own, which can't be undone, and so is turning automation
 *  back on, whoever did it, and an agent saving a rack to the browser. */
export function happenedOf(all: Known["happened"], who: ReadonlyMap<string, Person>, refused: ReadonlyMap<string, string>, looped: Known["looped"] = [], music?: Pick<Music, "time" | "tracks">, keeps: Known["keeps"] = [], turnedOn: Known["turnedOn"] = [], gone: Known["gone"] = {}, more: ReadonlyMap<string, More> = new Map(), saved: Known["beside"] = []): Event[] {
  const loops = looped.map((l) => ({ ...l, person: who.get(l.who) ?? SOMEONE })).filter((l) => music && l.person.shape !== 0);
  const called = (id: string) => who.get(id) ?? SOMEONE, whose = (id: string) => (called(id).shape === 0 ? "Your" : `${called(id).name}’s`);
  const line = (id: string, after: number, by: Person, text: string, date?: number) => ({ after, event: { id, who: by, text, when: "", edit: false, ...(date !== undefined && { date }) } satisfies Event });
  const beside = [
    ...loops.map((l) => line(`loop ${l.id}`, l.after, l.person, `${l.on ? "" : "stopped "}${l.on ? "looped" : "looping"} ${inWords(music!, l)}`)),
    ...turnedOn.map((t) => line(`turned on ${t.id}`, t.after, called(t.who), backOnLine(t.ended.map((e) => ({ ...e, whose: whose(e.by) })), t.left.map((l) => ({ ...l, who: called(l.by).shape === 0 ? "You" : called(l.by).name })), t.track, t.more))),
    // What the agent was called then is for one who isn't among the people any more.
    ...saved.map((s) => line(`beside ${s.id}`, s.after, who.get(s.by) ?? { ...SOMEONE, ...(s.name && { name: s.name }) }, `saved the rack ${s.saved_rack} to the browser`, s.date)),
  ].sort((a, b) => b.after - a.after);
  const until = (edit: number) => beside.splice(0, beside.findLastIndex((l) => l.after >= edit) + 1).map((l): Event => l.event);
  const changeable = (edit: number) => { const k = keeps.find((k) => k.number === edit); return k && { keep: k.bars, ...(k.newest && { newest: k.newest }) }; };
  const about = ({ change, together, tracks = [], clips }: Known["happened"][number]) => {
    const on = music && onOf(tracks, music, gone), show = music && placeOf({ tracks, clips }, music), lines = linesOf(change, together);
    return { ...(on && { on }), ...(lines.length && { lines }), ...(show && { show }) };
  };
  const events = all.flatMap((h): Event[] => { const { change: c, undone, together } = h; return [...until(c.edit), {
    ...about(h), id: String(c.edit), who: who.get(c.who) ?? SOMEONE, text: saidOf(c, together), when: `bar ${c.bar}`, edit: true, date: c.date,
    ...(undone ? { undone: by(who.get(undone.who) ?? SOMEONE) } : changeable(c.edit)), ...(refused.has(`undo ${c.edit}`) && { refused: refused.get(`undo ${c.edit}`), ...(more.get(`undo ${c.edit}`) && { ways: more.get(`undo ${c.edit}`)!.ways }) }),
  }]; });
  return [...events, ...until(-Infinity)];
}

/** The settings that hands have moved, by their lanes. `read`: see `Dawai.hand`. */
export function handsOf(moved: Known["moved"], who: ReadonlyMap<string, Person>, read: Dawai["hand"]): ReadonlyMap<string, Hand> {
  return new Map(moved.flatMap((m): [string, Hand][] => {
    const at = read(m), person = who.get(m.by) ?? SOMEONE;
    const off = !m.on && m.back === "curve" && { off: true as const, ...(person.shape !== 0 && { since: turnedIt(person.name) }) };
    return at ? [[at.id, { who: person, on: m.on, value: at.value, text: at.text, ...(at.again && { again: at.again }), ...off }]] : [];
  }));
}

/** `running`: how much has been played in all, which says when a ramp is there. `macros`: for the name of the one that moved it. */
export function movedTempoOf(taken: TempoTaken, who: ReadonlyMap<string, Person>, running: () => number, macros: readonly { id: string; name: string }[] = []): MovedTempo {
  const macro = taken.does === "macro" ? macros.find((m) => m.id === taken.node)?.name : undefined;
  return { who: who.get(taken.by) ?? SOMEONE, ...(macro !== undefined && { macro }), ...(taken.does === "ramp" && { ramp: { to: taken.to, over: () => running() >= taken.ends } }) };
}

/** When a change lands: "bar 25", or what the list says where nobody can say one. */
function whenOf(w: Waiting, coming: readonly Change[], music: Pick<Music, "time">): string {
  const c = coming.find((x) => x.id === String(w.number));
  return c?.loading ? "when loaded" : w.lands && !w.held && !notReached(w) ? `bar ${barAt(music, w.lands.at)}` : c?.when ?? "soon";
}

/** Each track with what's new on it and can't be heard yet. One without anything new stays the same object. */
export function withNew(tracks: Track[], waiting: readonly Waiting[], coming: readonly Change[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time">): Track[] {
  const made = new Map(onTheirWay(waiting).flatMap((w) => w.makes?.map((id) => [id as string, w] as const) ?? []));
  if (!made.size) return tracks;
  return tracks.map((t) => {
    const whole = made.has(t.id), clips = new Set(t.clips.flatMap((c) => (c?.id !== undefined && (whole || made.has(c.id)) ? [c.id] : [])));
    const boxes = new Map([...t.nodes, ...t.controls].flatMap((n) => { const w = made.get(n.id); return w ? [[n.id, { who: who.get(w.who) ?? SOMEONE, text: whenOf(w, coming, music) }] as const] : []; }));
    // A new clip's notes aren't in the list by themselves: all of them are new.
    const notes = new Set([...t.clips, ...t.placed.map((p) => p.clip)].flatMap((c) => c ? c.notes.flatMap((n) => (n.id !== undefined && (whole || made.has(n.id) || (c.id !== undefined && made.has(c.id))) ? [n.id] : [])) : []));
    if (!whole && !clips.size && !notes.size && !boxes.size) return t;
    return { ...t, coming: { ...(whole && { whole }), clips, notes, boxes }, ...(whole && { placed: t.placed.map((p) => ({ ...p, waiting: true })) }) };
  });
}

/** The words for when what's removed goes. */
function leavingOf({ number, asked, more }: { number: number; asked: Waiting; more: boolean }, waiting: readonly Waiting[], coming: readonly Change[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time">): Leaving {
  // Just off the list, it still says what it said: see `#going` in dawai.ts.
  const w = waiting.find((x) => x.number === number) ?? asked, words = whenOf(w, coming, music);
  return { words: `Goes ${words.startsWith("bar ") ? "at " : ""}${words}`, who: who.get(w.who) ?? SOMEONE, change: String(number), more };
}

/** The tracks that are still heard. */
export function goingOf(known: Pick<Known, "going" | "waiting">, coming: readonly Change[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time">): Track[] {
  return known.going.map(({ before, track, ...g }) => ({ ...track, leaving: { ...leavingOf(g, known.waiting, coming, who, music), ...(before && { before }) } }));
}

/** Each track with the clips and boxes on it that are still heard. One whose place something in the song has taken isn't shown. A launched
 *  one plays on in its slot. */
export function lingeringOn(tracks: Track[], known: Pick<Known, "goingClips" | "goingBoxes" | "waiting" | "plays">, coming: readonly Change[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time" | "rows">): Track[] {
  if (!known.goingClips.length && !known.goingBoxes.length) return tracks;
  return tracks.map((t) => {
    // The newest first, as each is put back among those that are there.
    const boxes = known.goingBoxes.filter((g) => g.track === t.id).sort((a, b) => b.number - a.number)
      .map((g) => ({ node: g.node, before: g.before, after: g.after, leaving: leavingOf(g, known.waiting, coming, who, music) }));
    const lingering = known.goingClips.flatMap((g): Lingering[] => {
      if (g.track !== t.id) return [];
      const slot = g.row === undefined ? -1 : music.rows?.findIndex((r) => r.id === g.row) ?? -1;
      if (g.at ? t.placed.some((p) => p.from < g.at!.from + g.at!.beats && g.at!.from < p.from + p.beats) : slot < 0 || t.clips[slot]) return [];
      return [{ clip: g.clip, leaving: leavingOf(g, known.waiting, coming, who, music), ...(g.at ?? { slot }) }];
    });
    if (!lingering.length) return boxes.length ? { ...t, lingeringBoxes: boxes } : t;
    const on = known.plays.find((p) => p.track === t.id), playing = on && "clip" in on && !on.gone && lingering.find((l) => l.slot !== undefined && l.clip.id === on.clip);
    return { ...t, lingering, ...(boxes.length && { lingeringBoxes: boxes }), ...(playing && { launched: playing.slot! }) };
  });
}

/** The names that a player's row needs, from the song as it is. `held`: what the song holds for a setting that something has
 *  taken and that has no automation. */
export interface RowNames { setting: (set: Id, field: string) => string; track: (id: Id) => string; held: (set: Id, field: string) => string | undefined; you?: string }

export const rowNames = (dawai: Pick<Dawai, "called" | "song" | "held">): RowNames => ({
  setting: (set, field) => dawai.called(set, field.slice("set.".length))[0],
  track: (id) => dawai.song.is(id as Ref, "track")?.name ?? "a track",
  held: (set, field) => dawai.held(set, field.slice("set.".length)),
});

const some = (all: readonly string[]) => (all.length > 3 ? `${all.slice(0, 3).join(", ")} and ${all.length - 3} more` : all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all.at(-1)}` : all[0]!);

/** "Not heard on Bass. “Slow build”, by Moss, is newer." One sentence for each player that's heard instead. */
function notHeard(all: readonly NotHeard[], made: readonly Made[], players: Known["players"], names: RowNames): string {
  const instead = [...new Set(all.map((n) => n.instead))];
  return instead.map((id) => {
    const on = all.filter((n) => n.instead === id).map((n) => ("track" in n ? names.track(n.track) : names.setting(n.set, n.field)));
    const one = made.find((m) => m.id === id), name = one?.name ?? players.find((p) => p.player === id)?.name ?? "Another player";
    const whose = one?.by ? `, by ${one.by === names.you ? "you" : one.by},` : "";
    // Of two on the whole song the newer is heard. A clip's own and a setting's own come before those, however old.
    const newer = one && one.when !== "every loop" && !one.setting;
    return `Not heard on ${some(on)}. “${name}”${whose} ${newer ? "is newer" : "comes first"}.`;
  }).join(" ");
}

/** The settings it leaves alone, one sentence for each reason and person. `names` of several, for who points at it. */
function notMoving(all: readonly NotMoving[], who: ReadonlyMap<string, Person>, names: RowNames, gone: boolean): NonNullable<Player["still"]> {
  const key = (n: NotMoving) => `${n.by} ${!!n.held}`, groups = [...new Set(all.map(key))].map((k) => all.filter((n) => key(n) === k));
  const several: string[] = [];
  const text = groups.map((group) => {
    const { set, field, by: id, held } = group[0]!, one = group.length === 1, it = one ? "it" : "them";
    const person = who.get(id) ?? SOMEONE, whose = person.shape === 0 ? "You" : person.name;
    if (!one) several.push(...group.map((n) => names.setting(n.set, n.field)));
    const what = one ? names.setting(set, field) : `${group.length} settings`;
    if (!held) return `Not moving ${what}. ${whose} took ${it} back.`;
    const back = one ? names.held(set, field) : undefined;
    const how = !one ? "" : back === undefined ? " Re-enable its automation, then restart the player." : ` Press “Back to ${back}” there, then restart the player.`;
    return `Not moving ${what}. ${whose} moved ${it}.${how}`;
  }).join(" ");
  return { text, ...(several.length && { names: some(several) }), ...(!gone && all.some((n) => !n.held) && { again: true as const }) };
}

/** The list of players. One that waits to start is in what's about to land, not here. */
function playersOf(all: Known["players"], made: readonly Made[], who: ReadonlyMap<string, Person>, names: RowNames): Player[] {
  return all.flatMap(({ player, state, by, late, why, failed, name, track, not_heard, not_moving, took_back }): Player[] => {
    const in_song = made.find((m) => m.id === player);
    // One that's taken out of the song plays on until that lands, and has to be stoppable.
    const one = in_song ?? (name === undefined ? undefined : { what: track === undefined ? name : `${name} on ${track}`, when: "until it’s removed", by: "", setting: undefined });
    if (!one || state === "waiting") return [];
    const running = state === "running" || state === "starting";
    // Whoever started it, and when it's stopped whoever made it. The song has its maker by name, who may not be here now.
    const whose = by === undefined ? [...who.values()].find((p) => p.name === one.by) ?? { ...SOMEONE, ...(one.by && { name: one.by }) } : who.get(by) ?? SOMEONE;
    const took = took_back === undefined ? undefined : who.get(took_back) ?? SOMEONE;
    const note = late ? (one.setting ? "Late. Its settings stayed where they were." : "Late. The written notes played.")
      : took ? `Stopped: ${took.shape === 0 ? "you" : took.name} took its setting back.` : why;
    const when = state === "starting" ? "starting" : running ? one.when : failed ? "" : "Stopped";
    return [{ id: player, who: whose, text: one.what, when, running, ...(note && { note }), ...(not_heard && { unheard: notHeard(not_heard, made, all, names) }), ...(not_moving && { still: notMoving(not_moving, who, names, !in_song) }), ...(failed && { failed }), ...(!in_song && { gone: true as const }), ...(running && in_song?.onClip && { onClip: true as const }) }];
  });
}

/** Those that a file leaves out. dawai says which, and for which bars. */
function leftOutOf(all: Known["players"], made: readonly Made[]): LeftOut[] {
  return all.flatMap(({ player, left_out: out }) => {
    const one = out && made.find((m) => m.id === player);
    return one ? [{ name: one.name, ...(out !== true && { between: out }), ...(one.master && { master: one.master }) }] : [];
  });
}

/** The menu and the lines of History, if this dawai has older ones. */
function pagedOf(known: Known, who: ReadonlyMap<string, Person>, refused: ReadonlyMap<string, string>, more: ReadonlyMap<string, More>): { paged: Paged } | undefined {
  if (!known.takes.has("older")) return undefined;
  const h = known.history, theirs = h.theirs;
  const ids = new Set<string>([known.you, ...known.people.flatMap((p) => (p.is ? [p.id] : [])), ...known.happened.map((x) => x.change.who), ...known.looped.map((l) => l.who), ...known.turnedOn.map((t) => t.who), ...known.beside.map((b) => b.by), ...(h.who === undefined ? [] : [h.who]), ...(theirs ? [theirs.who] : [])]);
  const one = (id: string) => ({ id, name: id === known.you ? "You" : who.get(id)?.name ?? "Someone", ...(id === known.you && { you: true as const }) });
  const choices = [...ids].filter((id) => id && (who.has(id) || id === h.who)).map(one).sort((a, b) => Number(!!b.you) - Number(!!a.you) || a.name.localeCompare(b.name));
  // Two of one name would be one line in the menu.
  choices.forEach((c, i) => { const same = choices.slice(0, i).filter((x) => x.name.replace(/ \d+$/, "") === c.name).length; if (same) c.name = `${c.name} ${same + 1}`; });
  const lines = theirs ? theirs.lines : known.happened, moreThere = theirs ? theirs.more : !!h.more;
  return { paged: {
    choices, more: moreThere, ...(h.who !== undefined && { who: h.who }), ...(h.asking && { loading: h.asking.before === undefined ? "first" as const : "older" as const }),
    ...(theirs && { of: choices.find((c) => c.id === theirs.who) ?? one(theirs.who), theirs: linesOfHistory(known, who, refused, more, theirs.lines, moreThere, theirs.who) }),
    ...(h.failed && { failed: true as const }), ...(moreThere && lines.length >= MOST && { full: true as const }), ...(h.came && { came: h.came }),
  } };
}

/** History's lines from the changes, with those that are none among them. One from before the oldest change that's shown is left
 *  out while there are older ones, or it would stand below lines that are newer than it. `by`: only theirs. */
function linesOfHistory(known: Known, who: ReadonlyMap<string, Person>, refused: ReadonlyMap<string, string>, more: ReadonlyMap<string, More>, lines: Known["happened"], older: boolean, by?: string): Event[] {
  const oldest = older ? lines.at(-1)?.change.edit ?? Infinity : -Infinity;
  const stays = (after: number, id: string) => after >= oldest && (by === undefined || id === by);
  return happenedOf(lines, who, refused, known.looped.filter((l) => stays(l.after, l.who)), known.music, known.keeps, known.turnedOn.filter((t) => stays(t.after, t.who)), known.gone, more, (by === undefined ? known.beside : known.history.theirs!.beside).filter((b) => stays(b.after, b.by)));
}

export function songOf(known: Known, coming: Change[], refused: ReadonlyMap<string, string>, who: ReadonlyMap<string, Person>, loop?: Looping, more: ReadonlyMap<string, More> = new Map(), changed?: ReadonlyMap<string, Changed>, names: RowNames = { setting: () => "a setting", track: () => "a track", held: () => undefined }): Song {
  const music = known.music ?? NO_MUSIC, back = backOf(known, coming);
  const lingering = (tracks: Track[]) => lingeringOn(withNew(tracks, known.waiting, coming, who, music), known, coming, who, music);
  const going = lingering(playingOf(goingOf(known, coming, who, music), known, coming, who, changed));
  return {
    ...music, ...(going.length && { going }), ...(music.master && { master: lingering([music.master as Track])[0] }), tracks: lingering(playingOf(music.tracks, known, coming, who, changed)), people: hereOf(known, who), players: playersOf(known.players, music.made ?? [], who, { ...names, you: known.people.find((p) => p.id === known.you)?.name }), leftOut: leftOutOf(known.players, music.made ?? []), playerWaits: known.players.flatMap((p) => (p.state === "waiting" ? [p.player] : [])), noteTools: known.noteTools, sounds: known.sounds, modules: modulesOf(known.nodes), happened: linesOfHistory(known, who, refused, more, known.happened, !!known.history.more), ...pagedOf(known, who, refused, more), ...(loop && { loop }), ...(back && { back }), ...(known.recording && { recording: true as const }),
    coming: coming.map(({ about, ...c }): Change => { const on = about && onOf(about, music, known.gone); return { ...c, ...(on && { on }) }; }).map((c) => (refused.has(`cancel ${c.id}`) ? { ...c, refused: refused.get(`cancel ${c.id}`), needs: more.get(`cancel ${c.id}`)?.needs } : c)),
  };
}
