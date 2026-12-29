// What a person does to clips in Song, as requests to dawai, and what the notices say of it. dawai works out what makes way.
import { barAt, startOf } from "../views/bars.ts";
import { near } from "../views/snap.ts";
import { bandOf, inWords } from "../views/loop.ts";
import type { Bars, ClipActs, Copied, CopiedClip, Own, Put } from "../views/picked.ts";
import { settingName } from "./curves.ts";
import { curly, noticing, reason, type telling, type Window } from "./act.ts";
import { endWarning } from "./end.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Cause, Held, MadeUp, PutPoint, Ref, Refused, Step } from "./messages.ts";
import type { Id } from "./records.ts";
import { byOrder } from "./shown.ts";
import { notCopied } from "./tracks.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; ask: Dawai["ask"]; tell: ReturnType<typeof telling>; named: (node: string) => string | undefined; rename: (id: string, name: string) => Promise<string | void>; window: Pick<Window, "say" | "unsay" | "gesture"> }
type Done = Extract<Outcome, { is: "done" }>;

const and = (names: readonly string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "");

/** Which automation didn't come along, by its settings' names: "Its Filter: Cutoff automation didn’t fit and was left out." */
export const leftOut = (settings: readonly string[], clips: number) => {
  const all = [...new Set(settings)], whose = clips === 1 ? "Its" : "Their";
  return all.length > 3 ? `${whose} automation for ${all.length} settings didn’t fit and was left out.` : `${whose} ${and(all)} automation didn’t fit and was left out.`;
};
/** What deleting the clips in some bars leaves there. */
export const staying = ({ automation, fills }: Own) =>
  automation && fills ? "The song’s automation and stutters there stay." : automation ? "The song’s automation there stays." : fills ? "The stutters there stay." : undefined;

/** What didn't come along when bars were pasted. */
const notAlong = ({ automation, fills }: Own) =>
  automation && fills ? "The automation and stutters in those bars weren’t copied." : automation ? "The automation in those bars wasn’t copied." : fills ? "The stutters in those bars weren’t copied." : undefined;

/** Whether the same clips are in both, in whatever order dawai has them and what's in them. */
const sameClips = (a: readonly CopiedClip[], b: readonly CopiedClip[]) => {
  const sorted = (all: readonly unknown[]) => all.map((x) => JSON.stringify(x)).sort();
  const flat = (all: readonly CopiedClip[]) => JSON.stringify(sorted(all.map((c) => ({ ...c, notes: sorted(c.notes), curves: sorted(c.curves) }))));
  return flat(a) === flat(b);
};

let puts = 0; // for a name of its own for each copy's group

export function clipActs({ dawai, change, ask, tell, named, rename, window: { say, unsay, gesture } }: With): ClipActs {
  const { song } = dawai, nameOf = (id: string) => song.is(id as Ref, "clip")?.name ?? "Clip", trackOf = (id: string) => song.is(id as Ref, "track")?.name ?? "";
  /** Asks for it, and says so if it didn't happen. */
  const does = async (steps: Step[], names: readonly string[], done: string, doing: string): Promise<Done | undefined> => {
    const o = await change(steps);
    if (o.is === "done") return o;
    if (o.is === "refused" && names.length > 1) say({ id: `refused ${done} clips`, stays: true, text: `The ${names.length} clips weren’t ${done}. ${reason(o.why)}` });
    else tell(o, { name: names[0] ?? "Clip", done, doing });
    return undefined;
  };
  const notice = noticing(dawai, ask, tell, { say, unsay }), after = endWarning({ dawai, change, say, unsay });

  const settingOf = (node: string, setting: string) => {
    const n = song.is(node as Ref, "node"), name = dawai.known().nodes.find((x) => x.id === n?.is)?.settings.find((s) => s.id === setting)?.name ?? setting;
    return settingName(n?.own, named(node) ?? "A box", name);
  };
  /** The names of these clips' curves, by their ids. One that's left out is gone once dawai has answered. */
  const curvesOf = (ids: readonly string[]) => new Map(ids.flatMap((id) => song.naming(id as Ref, "curve").filter((c) => c.in === id).map((c) => [c.id as string, settingOf(c.node, c.setting)] as const)));
  /** "Moved to Lead. Its Filter: Cutoff automation didn’t fit and was left out." Nothing if all of it came along. */
  const sayLeftOut = (did: string, { number }: Done, tracks: readonly string[], clips: number, lost: readonly string[], more?: string) => {
    if (!lost.length) return;
    const [to] = tracks, one = new Set(tracks).size === 1 ? trackOf(to!) : undefined;
    notice("left out", `${did}${clips > 1 ? ` ${clips} clips` : ""}${one === undefined ? "" : ` to ${one}`}. ${leftOut(lost, clips)}${more ? ` ${more}` : ""}`, number);
  };
  const places = (to: readonly { id: string; track: string; at: number }[]) => to.map(({ id, track, at }) => ({ id: id as Ref, to: { in: track as Ref, at } }));

  const byTime = () => song.all("signature").sort((a, b) => a.at - b.at);
  /** A clip on the timeline keeps the signature the song has where it starts. */
  const signatureAt = (at: number) => { const s = byTime().findLast((x) => x.at <= at)!; return { top: s.top, bottom: s.bottom }; };
  /** As "Copy to Clips" does it: that's the clip's own in the grid, unless it's the song's first. */
  const unlikeFirst = (there: CopiedClip["there"]) => { const first = byTime()[0]!; return there && (there.top !== first.top || there.bottom !== first.bottom) ? there : undefined; };

  /** What a clip has in it, from so many beats after its start, and for so long. */
  const taken = (id: string, start: number, down: number, from = 0, until = Infinity): CopiedClip[] => {
    const c = song.is(id as Ref, "clip");
    if (!c || c.at === undefined) return [];
    const first = Math.max(0, from - c.at), long = Math.min(c.for, until - c.at) - first;
    return [{ track: c.in, down, after: c.at + first - start, name: c.name, loop: c.loop, from: first ? (c.from + first) % c.loop : c.from, long, there: signatureAt(c.at), ...inside(c.id) }];
  };
  const inside = (clip: Ref) => ({
    notes: song.naming(clip, "note").map(({ at, pitch, len, vel }) => ({ at, pitch, len, vel })),
    curves: song.naming(clip, "curve").filter((v) => v.in === clip).map((v) => ({ node: v.node, setting: v.setting, points: song.naming(v.id, "point").map(({ at, value, then }) => ({ at, value, then })).sort((a, b) => a.at - b.at) })),
  });
  /** The grid's rows, top first, and what's in the slot where one crosses a track. */
  const rows = () => song.all("row").sort(byOrder);
  const inSlot = (track: string, row: string | undefined) => (row === undefined ? undefined : song.naming(track as Ref, "clip").find((c) => c.in === track && c.row === row));
  /** A clip as it's put down again. In another song the same ids are other nodes, and a node that's gone since would have it all refused. */
  const curvesIn = (c: CopiedClip, from: number) => (from === dawai.songs && c.curves.length ? { curves: c.curves.filter((v) => song.is(v.node as Ref, "node")).map((v) => ({ node: v.node as Ref, setting: v.setting, points: v.points as PutPoint[] })) } : {});
  const replaced = (name: string, over: string, o: Done, more = "") => notice("grid", curly(`“${name}” replaced “${over}”.${more}`), o.number);
  /** Moves or copies one clip to a row of a track, or to a new row. */
  const toSlot = async (id: string, track: string, row: Ref | "new", copy?: boolean) => {
    const name = nameOf(id), over = row === "new" ? undefined : inSlot(track, row), curves = curvesOf([id]), to = { in: track as Ref, row };
    const o = await does([copy ? { do: "copy_clips", as: ["?copy0"], copies: [{ id: id as Ref, to }] } : { do: "move_clips", moves: [{ id: id as Ref, to }] }], [name], copy ? "copied" : "moved", copy ? "copying" : "moving");
    if (!o) return undefined;
    const lost = (o.outcome?.left_out ?? []).flatMap((x) => curves.get(x) ?? []);
    if (over && over.id !== id) replaced(name, over.name, o, lost.length ? ` ${leftOut(lost, 1)}` : "");
    else sayLeftOut(copy ? "Copied" : "Moved", o, [track], 1, lost);
    return o;
  };
  /** A clip's track and row in the grid, both from 0. */
  const cellOf = (c: { in: string; row?: string }) => [dawai.known().music?.tracks.findIndex((t) => t.id === c.in) ?? -1, rows().findIndex((r) => r.id === c.row)] as const;
  /** Several clips of the grid, so that they keep their places to each other wherever they're pasted. On a timeline they come
   *  a scene after another, each as long as its longest loop. */
  const takeSlots = (ids: readonly string[]): Copied | undefined => {
    const found = ids.flatMap((id) => { const c = song.is(id as Ref, "clip"); return c?.row === undefined ? [] : [{ c, at: cellOf(c) }]; });
    if (found.length !== ids.length) return undefined;
    found.sort((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]);
    const left = Math.min(...found.map((x) => x.at[0])), top = found[0]!.at[1], after = new Map<number, number>();
    let long = 0;
    for (const row of new Set(found.map((x) => x.at[1]))) {
      after.set(row, long);
      long += Math.max(...found.filter((x) => x.at[1] === row).map((x) => x.c.loop));
    }
    const clips = found.map(({ c, at: [track, row] }): CopiedClip => ({ track: c.in, down: track - left, rows: row - top, after: after.get(row)!, name: c.name, loop: c.loop, from: c.from, long: c.loop, ...(c.top !== undefined && { top: c.top, bottom: c.bottom }), ...inside(c.id) }));
    return { song: dawai.songs, long, clips };
  };
  /** A clip put in a slot of the grid, with all that was copied of it. */
  const putIn = (c: CopiedClip, from: number, to: { in: Ref; row: Ref | "new" }, as: MadeUp): Step => {
    const signature = c.top !== undefined ? { top: c.top, bottom: c.bottom } : unlikeFirst(c.there);
    return { do: "put_clip", as, name: c.name, loop: c.loop, from: c.from, notes: c.notes, ...curvesIn(c, from), ...signature, to };
  };
  const overWords = (over: readonly string[]) => (over.length > 3 ? `Replaced ${over.length} clips.` : `Replaced ${and(over.map((n) => `“${n}”`))}.`);
  /** Copies of grid clips pasted from one slot on, keeping their places to each other. */
  const pasteSeveral = async ({ clips, song: from }: Copied, track: string, slot: number) => {
    const tracks = dawai.known().music?.tracks.map((t) => t.id) ?? [], left = tracks.indexOf(track), all = rows();
    const there = clips.filter((c) => left >= 0 && left + c.down < tracks.length);
    if (!there.length) return;
    // Scenes that aren't there yet are made, in the same edit.
    const made = newRows(Math.max(...there.map((c) => slot + c.rows!)) + 1 - all.length);
    const rowAt = (i: number): Ref => all[i]?.id ?? (`?row${i - all.length}` as MadeUp);
    const over = there.flatMap((c) => inSlot(tracks[left + c.down]!, all[slot + c.rows!]?.id) ?? []);
    const as = there.map((_, i): MadeUp => `?clip${i}`);
    const o = await does([...made, ...there.map((c, i) => putIn(c, from, { in: tracks[left + c.down] as Ref, row: rowAt(slot + c.rows!) }, as[i]!))], there.map((c) => c.name), "pasted", "pasting");
    if (!o) return undefined;
    const lost = (o.outcome?.no_place ?? []).map((x) => settingOf(x.node, x.setting));
    const said = [
      there.length < clips.length && `Pasted ${there.length} of ${clips.length} clips. There’s no track after “${trackOf(tracks.at(-1)!)}” for the rest.`,
      over.length && overWords(over.map((c) => c.name)),
      lost.length && leftOut(lost, there.length),
    ].filter(Boolean).join(" ");
    if (said) notice("grid", curly(said), o.number);
    return as.flatMap((name) => o.ids?.[name] ?? []);
  };

  /** The clips with some of them in these bars. */
  const within = ({ tracks, from, to }: Bars) => tracks.map((t) => song.naming(t as Ref, "clip").filter((c) => c.in === t && c.at !== undefined && c.at < to && c.at + c.for > from));

  const isAll = ({ tracks }: Bars) => !!dawai.known().music?.tracks.every((t) => tracks.includes(t.id));
  /** What's in these bars of the song's own, which stays when the clips there go. */
  const songs = ({ tracks, from, to }: Bars): Own => {
    const found = { automation: false, fills: false };
    const look = (inside: Ref) => {
      for (const n of song.naming(inside, "node")) {
        if (n.in !== inside) continue;
        for (const v of song.naming(n.id, "curve")) {
          if (v.in || v.node !== n.id || !song.naming(v.id, "point").some((p) => p.at >= from && p.at < to)) continue;
          if (n.is === "stutter" && (v.setting === "hold" || v.setting === "slice")) found.fills = true; else found.automation = true;
        }
        look(n.id); // what's in a Notes box
      }
    };
    tracks.forEach((t) => look(t as Ref));
    return found;
  };

  /** The same for a copy, which also takes what only goes across the bars, and with every track what's on none. */
  const songsToCopy = (bars: Bars): Own => {
    const found = { automation: false, fills: false }, all = isAll(bars);
    for (const v of song.all("curve")) {
      let on = song.is(v.node, "node");
      if (v.in || !on) continue;
      const { is } = on;
      while (on && song.is(on.in, "node")) on = song.is(on.in, "node");
      if (!all && !bars.tracks.includes(on!.in)) continue;
      const points = song.naming(v.id, "point").sort((a, b) => a.at - b.at), before = points.findLast((p) => p.at < bars.from), after = points.some((p) => p.at >= bars.to);
      const isFill = is === "stutter" && (v.setting === "hold" || v.setting === "slice");
      const across = isFill ? v.setting === "hold" && (before ?? points[0])?.value === true : before?.then === "line" && after;
      if (across || points.some((p) => p.at >= bars.from && p.at < bars.to)) found[isFill ? "fills" : "automation"] = true;
    }
    return found;
  };

  /** The switches that are held for a moment, which dawai can't tell from the others: every Stutter's. */
  const fills = (): Held[] => song.all("node").filter((n) => n.is === "stutter").map((n) => ({ node: n.id, switch: "hold", with: ["slice"] }));

  /** A clip's track, and its place in that track's grid, from 0. */
  const slotOf = (id: string) => {
    const track = song.is(id as Ref, "clip")?.in;
    return dawai.known().music?.tracks.find((t) => t.id === track)?.clips.findIndex((c) => c?.id === id) ?? -1;
  };
  const playersLeft = ({ outcome }: Done, clips = 1) => notCopied((outcome?.left_out ?? []).flatMap((id) => song.is(id, "player")?.name ?? []), clips);

  /** dawai's own copies of clips in the grid, each on its track. Without `long` one is a loop long. `again`: instead of the last ones. */
  const inTheSong = (clips: readonly { of: string; track: string }[], at: number, group: string, long?: number, again?: boolean) =>
    change([{ do: "copy_clips", as: clips.map((_, i): MadeUp => `?copy${i}`), copies: clips.map(({ of, track }) => ({ id: of as Ref, to: { in: track as Ref, at, ...(long !== undefined && { for: long }) } })) }], group, undefined, undefined, again);
  const sayPut = (put: Put) => {
    const { music } = dawai.known();
    if (!music) return;
    const bars = inWords(music, bandOf(music, put.from, put.from + put.bars - 1));
    notice("put in song", curly(`Added “${put.name}” to Song, ${bars}.${put.left}`), put.number, { put });
  };
  /** The notice about the copies that are there now, from dawai's answer. */
  const wasPut = (o: Done, clips: readonly { of: string; track: string }[], name: string, group: string) => {
    const copies = clips.map(({ of, track }, i) => ({ of, track, id: o.ids?.[`?copy${i}`] as string })), made = song.is(copies[0]!.id as Ref, "clip"), { music } = dawai.known();
    if (!made || made.at === undefined || !music) return undefined;
    const from = barAt(music, made.at), bars = barAt(music, made.at + made.for - 0.001) - from + 1;
    sayPut({ copies, name, from, bars, long: made.for, group, number: o.number, left: playersLeft(o, copies.length) });
    after.clips(copies.map((c) => c.id), o.number);
    return { ids: copies.map((c) => c.id) };
  };
  let doubling: Promise<void> = Promise.resolve();
  const newPut = () => `put in song ${gesture()} ${++puts}`;

  const nameFor = (who: string) => (who === dawai.known().you ? "You" : (dawai.known().people.find((p) => p.id === who)?.name ?? "Someone"));
  /** Whether one of these changes is to the clip or something in it. Of a group only the newest is known. */
  const touches = (clip: string, causes: readonly Cause[]) => {
    const curves = song.naming(clip as Ref, "curve").filter((c) => c.in === clip);
    const inside = new Set<string>([clip, ...[...song.naming(clip as Ref, "note"), ...song.naming(clip as Ref, "player"), ...curves].map((x) => x.id), ...curves.flatMap((c) => song.naming(c.id, "point").map((p) => p.id))]);
    return causes.find((cause) => {
      const line = dawai.known().happened.find((h) => h.change.edit === cause.number || h.redone === cause.number || h.undone?.by === cause.number);
      return inside.has(cause.id ?? "") || line?.change.did?.some((f) => {
        if ("set" in f) return inside.has(f.set);
        const thing = ("made" in f ? f.made : f.gone) as { id: string; in?: string; on?: string };
        return inside.has(thing.id) || thing.in === clip || thing.on === clip;
      });
    });
  };
  /** Why "Change" is over, in the notice that takes its place. */
  const notChanged = (put: Put, why?: Refused) => {
    const ids = put.copies.map((c) => c.id), gone = ids.filter((id) => !song.is(id as Ref, "clip")), many = ids.length > 1;
    const about = !gone.length && why?.causes ? ids.map((id) => ({ id, cause: touches(id, why.causes!) })).find((x) => x.cause) : undefined;
    const by = !gone.length ? (about?.cause ?? why?.causes?.[0])?.who : removedBy(dawai.known().happened, gone[0]!)?.who, who = by === undefined ? undefined : nameFor(by);
    const drag = many ? "Drag the clips or their ends instead." : "Drag the clip or its ends instead.", instead = `so it can’t be changed from here. ${drag}`;
    const text = gone.length === ids.length ? `${who ? `${who} removed “${put.name}”` : `“${put.name}” was removed`}, so there’s nothing to change.`
      : gone.length ? `${who ? `${who} removed part of “${put.name}”` : `Part of “${put.name}” was removed`}, so it can’t be changed from here.`
      : !who ? `“${put.name}” was changed since, ${instead}`
      : about ? `${who} changed “${put.name}” since, ${instead}`
      : `${who} changed this part of the song since, so “${put.name}” can’t be changed from here. ${drag}`;
    say({ id: "put in song", text: curly(text), ...(!gone.length && { show: about?.id ?? ids[0] }) });
  };

  const takeClips = (what: readonly string[] | Bars) => {
    const all = dawai.known().music?.tracks.map((t) => t.id) ?? [];
    if (!("from" in what) && what.length > 1 && song.is(what[0] as Ref, "clip")?.row !== undefined) return takeSlots(what);
    let clips: CopiedClip[], start: number, end: number;
    const one = "from" in what || what.length !== 1 ? undefined : song.is(what[0] as Ref, "clip");
    if (one && one.row !== undefined) {
      const { top, bottom } = one;
      return { song: dawai.songs, long: one.loop, clips: [{ track: one.in, down: 0, after: 0, name: one.name, loop: one.loop, from: one.from, long: one.loop, ...(top !== undefined && { top, bottom }), ...inside(one.id) }] } satisfies Copied;
    }
    if ("from" in what) {
      ({ from: start, to: end } = what);
      clips = within(what).flatMap((found, down) => found.flatMap((c) => taken(c.id, start, down, start, end)));
    } else {
      const found = what.flatMap((id) => { const c = song.is(id as Ref, "clip"); return c?.at === undefined ? [] : [c]; }), top = Math.min(...found.map((c) => all.indexOf(c.in)));
      start = Math.min(...found.map((c) => c.at!));
      end = Math.max(...found.map((c) => c.at! + c.for!));
      clips = found.flatMap((c) => taken(c.id, start, all.indexOf(c.in) - top));
    }
    return clips.length ? { song: dawai.songs, long: end - start, clips, ...("from" in what && { bars: what, own: songsToCopy(what) }) } satisfies Copied : undefined;
  };
  /** Bars again from `to` on, with their automation and fills. What's on no track comes only with every track. */
  const barsAgain = (bars: Bars, to: number): Step => ({ do: "copy_bars", tracks: bars.tracks as Ref[], from: bars.from, until: bars.to, to, along: isAll(bars) ? "song" : "tracks", fills: fills() });
  /** What was copied as bars can be asked for as that while it goes to its own tracks and its clips are still as they were. */
  const stillThere = (copied: Copied, all: Parameters<ClipActs["pasteClips"]>[0]) => {
    const { bars } = copied, now = bars && copied.song === dawai.songs && all.length === copied.clips.length && all.every((x) => x.track === x.clip.track) ? takeClips(bars) : undefined;
    return bars && now && sameClips(now.clips, copied.clips) ? { ...bars, tracks: bars.tracks.filter((t) => song.is(t as Ref, "track")) } : undefined;
  };

  return {
    afterEnd: (ids) => after.clips(ids),
    putInSong: async (id, at) => {
      const clip = song.is(id as Ref, "clip"), name = nameOf(id);
      if (!clip) return;
      const group = newPut(), clips = [{ of: clip.id, track: clip.in }], o = await inTheSong(clips, at, group);
      if (o.is !== "done") return tell(o, { name, done: "copied", doing: "copying" });
      wasPut(o, clips, name, group);
    },
    putRowInSong: async (row, name) => {
      const { music } = dawai.known(), found = music?.tracks.flatMap((t) => inSlot(t.id, row) ?? []) ?? [];
      if (!music || !found.length) return;
      // After the song's last clip, so that rows put one after another follow each other, and up to a bar line.
      const at = startOf(music, music.bars + 1), long = startOf(music, barAt(music, at + Math.max(...found.map((c) => c.loop)) - 0.001) + 1) - at;
      const group = newPut(), clips = found.map((c) => ({ of: c.id as string, track: c.in as string })), o = await inTheSong(clips, at, group, long);
      if (o.is !== "done") return tell(o, { name, done: "copied", doing: "copying" });
      wasPut(o, clips, name, group);
    },
    changePut: async (put, from, bars) => {
      const whole = (n: number) => Number.isInteger(n) && n >= 1, { music } = dawai.known(), there = () => put.copies.every((c) => song.is(c.id as Ref, "clip"));
      if (!whole(from)) return { field: "from", refused: "Type a bar number, from 1." };
      if (!whole(bars)) return { field: "bars", refused: "Type a whole number of bars, from 1." };
      if (!music) return;
      // Once it's undone, dawai would take this for a first edit, and put it in the song again.
      if (!there()) return notChanged(put), undefined;
      if (from === put.from && bars === put.bars) return sayPut(put), { ids: put.copies.map((c) => c.id) };
      const at = startOf(music, from);
      // While "Bars" is as it was the copies keep their length, which may end inside a bar.
      const long = bars === put.bars ? put.long : startOf(music, from + bars) - at;
      const o = await inTheSong(put.copies, at, put.group, long, true);
      if (o.is === "done") return wasPut(o, put.copies, put.name, put.group);
      if (o.is !== "refused") return tell(o, { name: put.name, done: "changed", doing: "changing" }), undefined;
      const { why } = o, others = !!why.causes?.length || why.why === "changed_since" || why.why === "gone_since" || why.why === "added_to_since";
      if (others || !there()) return notChanged(put, why), undefined;
      return { refused: reason(why) };
    },
    copyToClips: async (ids) => {
      const clips = ids.flatMap((id) => song.is(id as Ref, "clip") ?? []), [first] = clips;
      if (!first) return;
      const as = clips.map((_, i): MadeUp => `?copy${i}`);
      const o = await does([{ do: "copy_clips", as, copies: clips.map((c) => ({ id: c.id, to: { in: c.in, row: "free" } })) }], clips.map((c) => c.name), "copied", "copying");
      const made = o?.ids?.[as[0]!];
      if (!o || made === undefined) return;
      const did = clips.length > 1 ? `Copied ${clips.length} clips to Clips.` : `Copied “${first.name}” to scene ${slotOf(made) + 1} in Clips.`;
      notice("copied to clips", curly(did + playersLeft(o, clips.length)), o.number, { clip: made });
    },
    addClip: async (track, slot) => {
      const row = slot === undefined ? undefined : song.all("row").sort(byOrder)[slot]?.id, { music } = dawai.known();
      // `put_clip` would take the place of a clip that's there by now.
      if (!music || (row && song.naming(track as Ref, "clip").some((c) => c.in === track && c.row === row))) return undefined;
      const to = { in: track as Ref, row: row ?? (slot === undefined ? "free" as const : "new" as const) };
      const o = await does([{ do: "put_clip", as: "?clip", name: "Clip", loop: startOf(music, 2), from: 0, notes: [], to }], ["Clip"], "added", "adding"), id = o?.ids?.["?clip"];
      return id === undefined ? undefined : { id, slot: slotOf(id) };
    },
    moveClips: async (to) => {
      const curves = curvesOf(to.map((l) => l.id)), o = await does([{ do: "move_clips", moves: places(to) }], to.map((l) => nameOf(l.id)), "moved", "moving");
      if (o) sayLeftOut("Moved", o, to.map((l) => l.track), to.length, (o.outcome?.left_out ?? []).flatMap((id) => curves.get(id) ?? []));
    },
    copyClips: async (to) => {
      const as = to.map((_, i): MadeUp => `?copy${i}`), curves = curvesOf(to.map((l) => l.id)), o = await does([{ do: "copy_clips", as, copies: places(to) }], to.map((l) => nameOf(l.id)), "copied", "copying");
      if (!o) return undefined;
      sayLeftOut("Copied", o, to.map((l) => l.track), to.length, (o.outcome?.left_out ?? []).flatMap((id) => curves.get(id) ?? []));
      return as.flatMap((name) => o.ids?.[name] ?? []);
    },
    removeClips: async (ids) => { await does(ids.map((id) => ({ remove: id as Id })), ids.map(nameOf), "removed", "removing"); },
    newClip: async (track, { at, long, loop }, notes = []) => {
      const o = await does([{ do: "put_clip", as: "?clip", name: "Clip", loop, from: 0, notes: notes.map((n) => ({ at: n.at, pitch: n.pitch, len: n.long, vel: Math.max(1, Math.round(n.loud * 127)) })), to: { in: track as Ref, at, for: long } }], ["Clip"], "added", "adding");
      if (o) after.clips([o.ids?.["?clip"]], o.number);
      return o?.ids?.["?clip"];
    },
    copyBars: async (bars, to) => {
      const o = await does([barsAgain(bars, to)], [words(bars)], "duplicated", "duplicating");
      if (o) after.clips((o.outcome?.copied ?? []).map((c) => c.copy), o.number);
      return !!o;
    },
    clearBars: async (bars, cut) => {
      const stays = staying(songs(bars)), there = within(bars).filter((all) => all.length), [only] = there, where = words(bars), on = there.length === 1 ? trackOf(only![0]!.in) : `${there.length} tracks`;
      if (!only) return;
      const o = await does([{ do: "clear", tracks: bars.tracks as Ref[], from: bars.from, until: bars.to }], [where], "cleared", "clearing");
      if (o && stays) notice("cleared", `${cut ? "Cut" : "Removed"} the clips in ${where} on ${on}. ${stays}`, o.number);
    },
    insertBars: async (at, long) => {
      const { music } = dawai.known();
      if (!music) return;
      // They have the signature that counts just before the place, and at the start the first one.
      const { top, bottom } = byTime().findLast((s) => s.at < at) ?? byTime()[0]!, many = long === 1 ? "1 bar" : `${long} bars`, to = at + (long * top * 4) / bottom, bar = barAt(music, at);
      const o = await does([{ do: "insert_bars", at, long: to - at, fills: fills() }], [many], "added", "adding");
      if (!o) return undefined;
      notice("bars", `Added ${many} at bar ${bar}, on every track.`, o.number);
      return { from: at, to };
    },
    removeBars: async (from, until) => {
      const where = words({ tracks: [], from, to: until }), o = await does([{ do: "remove_bars", from, until, fills: fills() }], [where], "removed", "removing");
      if (o) notice("bars", `Removed ${where} on every track.`, o.number);
      return !!o;
    },
    takeClips,
    pasteClips: async (all, copied, left) => {
      const [first] = all, bars = stillThere(copied, all);
      if (bars && first) {
        const o = await does([barsAgain(bars, near(first.at - first.clip.after))], all.map((x) => x.clip.name), "pasted", "pasting");
        if (!o) return undefined;
        const copies = (o.outcome?.copied ?? []).map((c) => c.copy);
        after.clips(copies, o.number);
        return copies;
      }
      const own = copied.bars && notAlong(copied.song === dawai.songs ? songsToCopy(copied.bars) : copied.own!);
      const as = all.map((_, i): MadeUp => `?clip${i}`);
      const o = await does(all.map(({ clip: c, track, at }, i): Step => ({
        do: "put_clip", as: as[i], name: c.name, loop: c.loop, from: c.from, notes: c.notes, to: { in: track as Ref, at, for: c.long },
        ...curvesIn(c, copied.song),
      })), all.map((x) => x.clip.name), "pasted", "pasting");
      if (!o) return undefined;
      const lost = (o.outcome?.no_place ?? []).map((x) => settingOf(x.node, x.setting));
      if (left) notice("left out", `Pasted ${all.length} of ${left.of} clips. There’s no track below “${left.below}” for the rest.${lost.length ? ` ${leftOut(lost, all.length)}` : ""}${own ? ` ${own}` : ""}`, o.number);
      else if (own && !lost.length) notice("left out", `Pasted the clips. ${own}`, o.number);
      else sayLeftOut("Pasted", o, all.map((x) => x.track), all.length, lost, own);
      after.clips(as.map((name) => o.ids?.[name]), o.number);
      return as.flatMap((name) => o.ids?.[name] ?? []);
    },
    trimClips: async (to) => !!(await does(to.map((t): Step => ({ do: "trim_clip", id: t.id as Ref, at: t.at, until: t.until })), to.map((t) => nameOf(t.id)), "trimmed", "trimming")),
    splitClips: async (ids, at) => {
      const inside = ids.filter((id) => { const c = song.is(id as Ref, "clip"); return c?.at !== undefined && at > c.at && at < c.at + c.for; });
      if (!inside.length) {
        const [first] = ids;
        say({ id: "not split", text: curly(`${ids.length > 1 ? "Clips" : `“${nameOf(first!)}”`} can only be split somewhere inside ${ids.length > 1 ? "them" : "it"}. Put the place or the playhead there.`) });
        return undefined;
      }
      const as = inside.map((_, i): MadeUp => `?part${i}`), o = await does(inside.map((id, i): Step => ({ do: "split_clip", as: as[i], id: id as Ref, at })), inside.map(nameOf), "split", "splitting");
      if (!o) return undefined;
      const players = (o.outcome?.left_out ?? []).filter((id) => song.is(id, "player")).map((id) => song.is(id, "player")!);
      if (players.length) {
        // Its players are named after the clip they're on, which is still the first part.
        const [only] = inside, what = inside.length === 1 ? `“${nameOf(only!)}”` : `${inside.length} clips`, theirs = inside.length === 1 ? "Its" : "Their";
        notice("left out", curly(`Split ${what}. ${players.length === 1 ? `${theirs} player, ${players[0]!.name}, stays` : `${theirs} ${players.length} players stay`} with the first ${inside.length === 1 ? "part" : "parts"}.`), o.number);
      }
      return as.flatMap((name) => o.ids?.[name] ?? []);
    },
    renameClip: rename,
    renameRow: rename,
    slotClip: async (id, track, slot, copy) => {
      const c = song.is(id as Ref, "clip"), row = rows()[slot]?.id;
      if (c && !(c.in === track && c.row === row)) await toSlot(id, track, row ?? "new", copy);
    },
    duplicateSlot: async (id) => {
      const c = song.is(id as Ref, "clip");
      if (!c) return undefined;
      const all = rows(), free = all.slice(all.findIndex((r) => r.id === c.row) + 1).find((r) => !inSlot(c.in, r.id));
      const made = (await toSlot(id, c.in, free?.id ?? "new", true))?.ids?.["?copy0"];
      return made === undefined ? undefined : { slot: slotOf(made) };
    },
    removeSlot: async (id, cut) => {
      const name = nameOf(id), o = await does([{ remove: id as Id }], [name], "removed", "removing");
      if (o) notice("grid", curly(`${cut ? "Cut" : "Removed"} “${name}”.`), o.number);
    },
    slotClips: async (to, copy) => {
      const all = rows(), moves = to.flatMap(({ id, track, slot }) => { const c = song.is(id as Ref, "clip"), row = all[slot]?.id; return c && row ? [{ c, id: c.id, to: { in: track as Ref, row } }] : []; });
      if (!moves.length) return undefined;
      const names = moves.map((m) => m.c.name), going = new Set<string>(copy ? [] : moves.map((m) => m.id)), curves = curvesOf(moves.map((m) => m.id));
      const over = moves.flatMap((m) => { const there = inSlot(m.to.in, m.to.row); return there && !going.has(there.id) ? [there.name] : []; });
      const as = moves.map((_, i): MadeUp => `?copy${i}`), steps = moves.map(({ id, to }) => ({ id, to }));
      const o = await does([copy ? { do: "copy_clips", as, copies: steps } : { do: "move_clips", moves: steps }], names, copy ? "copied" : "moved", copy ? "copying" : "moving");
      if (!o) return undefined;
      const lost = (o.outcome?.left_out ?? []).flatMap((x) => curves.get(x) ?? []);
      if (over.length) notice("grid", curly(`${overWords(over)}${lost.length ? ` ${leftOut(lost, moves.length)}` : ""}`), o.number);
      else sayLeftOut(copy ? "Copied" : "Moved", o, moves.map((m) => m.to.in as string), moves.length, lost);
      return copy ? as.flatMap((name) => o.ids?.[name] ?? []) : undefined;
    },
    removeSlots: async (ids, cut) => {
      const there = ids.filter((id) => song.is(id as Ref, "clip")), names = there.map(nameOf);
      if (!there.length) return;
      const o = await does(there.map((id) => ({ remove: id as Id })), names, "removed", "removing");
      if (o) notice("grid", curly(`${cut ? "Cut" : "Removed"} ${names.length > 1 ? `${names.length} clips` : `“${names[0]}”`}.`), o.number);
    },
    pasteSlot: async (copied, track, slot) => {
      const { clips, song: from } = copied;
      if (clips.length > 1 && clips.every((c) => c.rows !== undefined)) return pasteSeveral(copied, track, slot);
      const [c] = clips, row = rows()[slot]?.id, over = inSlot(track, row);
      if (!c) return;
      const { name } = c;
      const o = await does([putIn(c, from, { in: track as Ref, row: row ?? "new" }, "?clip")], [name], "pasted", "pasting");
      if (!o) return;
      const lost = (o.outcome?.no_place ?? []).map((x) => settingOf(x.node, x.setting));
      const more = `${clips.length > 1 ? ` A slot takes one of the ${clips.length} clips.` : ""}${lost.length ? ` ${leftOut(lost, 1)}` : ""}`;
      if (over) replaced(name, over.name, o, more);
      else if (more) notice("left out", curly(`Pasted “${name}”.${more}`), o.number);
    },
    addRow: async () => {
      const made = newRow(), o = await change([made.step]);
      tell(o, { name: made.name, done: "added", doing: "adding" });
      return o.is === "done" ? o.ids?.["?row"] : undefined;
    },
    duplicateRow: async (id, name) => {
      const clips = song.naming(id as Ref, "clip").filter((c) => c.row === id), copies = clips.map((c) => ({ id: c.id, to: { in: c.in, row: "?row" as const } }));
      // One edit, so one undo takes back the row and its copies.
      const o = await change([newRow().step, { do: "reorder", id: "?row", place: { after: id as Ref } }, ...(clips.length ? [{ do: "copy_clips" as const, as: clips.map((_, i): MadeUp => `?copy${i}`), copies }] : [])]);
      if (o.is !== "done") return tell(o, { name, done: "duplicated", doing: "duplicating" }), undefined;
      const left = playersLeft(o, clips.length);
      if (left) notice("grid", curly(`Duplicated “${name}”.${left}`), o.number);
      return o.ids?.["?row"];
    },
    moveRow: async (id, name, up) => {
      const all = rows(), i = all.findIndex((r) => r.id === id), other = all[i + (up ? -1 : 1)];
      if (i < 0 || !other) return;
      const after = up ? all[i - 2] : other, o = await change([{ do: "reorder", id: id as Ref, place: after ? { after: after.id } : "first" }]);
      tell(o, { name, done: "moved", doing: "moving" });
    },
    removeRow: async (id, name) => {
      const clips = song.naming(id as Ref, "clip").filter((c) => c.row === id).length, o = await change([{ remove: id as Id }]);
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      notice("grid", curly(`Removed “${name}”${clips ? ` and its ${clips === 1 ? "clip" : `${clips} clips`}` : ""}.`), o.number);
    },
    loopClip: async (id, beats) => {
      const name = nameOf(id), o = await change([{ set: id as Ref, field: "loop", now: beats }, ...longerWith(id, beats)]);
      if (o.is === "refused") return reason(o.why);
      tell(o, { name, done: "changed", doing: "changing" });
      return undefined;
    },
    // One after the other: how long the clip gets goes by the loop that the press before left.
    doubleLoop: (id) => (doubling = doubling.then(async () => {
      const c = song.is(id as Ref, "clip");
      if (!c) return;
      const o = await does([{ do: "double_loop", id: c.id }, ...longerWith(id, c.loop * 2)], [c.name], "changed", "changing");
      const removed = (o?.outcome?.past_end ?? []).reduce((n, x) => n + x.notes, 0);
      if (o && removed) notice("doubled", `Doubled the loop. ${removed === 1 ? "1 note past its old end was" : `${removed} notes past its old end were`} removed.`, o.number);
    })),
    lostClip: (id, name, doing) => {
      if (song.is(id as Ref, "clip")) return; // it's only out of sight
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id), mine = by?.who === you;
      notice("lost clip", curly(`${mine ? "You" : (people.find((p) => p.id === by?.who)?.name ?? "Someone")} removed “${name}”, so it wasn’t ${doing}.`), by?.number, { back: mine ? "Undo" : "Undo theirs" });
    },
  };

  /** A clip that plays its loop once gets longer with it, or the new part would never be heard. It stops at the track's next clip. */
  function longerWith(id: string, beats: number): Step[] {
    const c = song.is(id as Ref, "clip");
    if (c?.at === undefined || c.from !== 0 || c.for !== c.loop || beats <= c.loop) return [];
    const at = c.at, later = song.naming(c.in, "clip").flatMap((x) => (x.in === c.in && x.at !== undefined && x.at > at ? [x.at] : []));
    const until = Math.min(at + beats, ...later);
    return until > at + c.for ? [{ do: "trim_clip", id: c.id, at, until }] : [];
  }
  /** A row at the bottom of the grid, with the next free name. */
  function newRow() {
    const all = rows(), name = sceneName(all.length + 1, new Set(all.map((r) => r.name)));
    return { name, step: { make: { id: "?row", kind: "row", name, order: (all.at(-1)?.order ?? 0) + 1 } } satisfies Step };
  }
  /** So many of them, as "?row0", "?row1" and so on. */
  function newRows(many: number): Step[] {
    const all = rows(), names = new Set(all.map((r) => r.name));
    return Array.from({ length: Math.max(0, many) }, (_, i): Step => {
      const name = sceneName(all.length + 1 + i, names);
      names.add(name);
      return { make: { id: `?row${i}`, kind: "row", name, order: (all.at(-1)?.order ?? 0) + 1 + i } };
    });
  }
  // Older songs call their scenes "Row 1", which takes the number too.
  function sceneName(n: number, names: ReadonlySet<string>): string {
    return names.has(`Scene ${n}`) || names.has(`Row ${n}`) ? sceneName(n + 1, names) : `Scene ${n}`;
  }
  function words(bars: Bars) { const { music } = dawai.known(); return music ? inWords(music, bars) : "those bars"; }
}
