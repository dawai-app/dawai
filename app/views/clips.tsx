// Pressing, dragging and the keys of the lanes in Song: selecting clips or bars, moving, copying, trimming, splitting, renaming
// and deleting them.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer: the window doesn't show an action before that, so the clip would jump back for a moment.
import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type ReactNode, type RefObject } from "react";
import { ActionsAt, hintOn, keyName, Rename, type MenuItem } from "../look/index.ts";
import { barAt, position, startOf } from "./bars.ts";
import { clipMenu } from "./clipmenu.ts";
import { AFTER } from "./end.ts";
import { follow } from "./drag.ts";
import { stepOf } from "./grid.tsx";
import { Lane } from "./lane.tsx";
import { aloud, bandIsOver, bandOf, pressLoop } from "./loop.ts";
import { closes, notYet, whyLeaving, type Leaving, type Song } from "./model.ts";
import { cancelItem } from "./leaving.tsx";
import { board, clipAt, clipsOf, landing, pasting, roomAt, span, stayed, stretched, trimmed, type Bars, type Draft, type Picked, type Place, type There } from "./picked.ts";
import type { LanePart, Part, Slots } from "./slot.ts";
import { near, nextLine, snapTo } from "./snap.ts";
import { useEndings } from "./taking.tsx";
import { useSeen, type Timeline } from "./timeline.ts";

const STILL = 6; // pixels. A clip that's dragged up or down moves less than this to the side, and then not at all
const EDGE = 7, NO_EDGES = 21; // pixels. A clip's outer ones take that edge of it. One narrower than this has none, so it can be moved

/** The edge of a clip that a press there takes, so many pixels from the lane's left. */
function edgeAt(line: Timeline, x: number, { from, beats }: There["is"]): "start" | "end" | undefined {
  const l = line.x(from), r = line.x(from + beats);
  return r - l < NO_EDGES ? undefined : x < l + EDGE ? "start" : x >= r - EDGE ? "end" : undefined;
}

interface Given { page: RefObject<HTMLElement | null>; part: Omit<Part, "track" | "kept">; line: Timeline; picked: Picked; selected?: string; onOpen: (track: string, at: number) => void }
export type Lanes = ReturnType<typeof useClips>;
/** What's being dragged. `again`: works it out anew, when the song or the view changed under the pointer. */
interface Dragged { held?: There; all: There[]; doing: "moved" | "copied" | "trimmed"; again: () => void; stop: () => void }

/** What all lanes share. `menu` goes anywhere beside them. */
export function useClips(given: Given) {
  const latest = useRef(given), drag = useRef<Dragged>(undefined), asking = useRef(0), [menu, setMenu] = useState<{ x: number; y: number; bars?: true; goes?: Leaving }>(), [renaming, setRenaming] = useState<string>(), { ask: askEnd, menu: asksEnd } = useEndings();
  latest.current = given;
  const { page, line, picked } = given, { song } = given.part;
  const tracks = () => latest.current.part.song.tracks, ids = () => tracks().map((t) => t.id), trackOf = (id: string) => tracks().find((t) => t.id === id);
  const act = () => latest.current.part.act, step = () => stepOf(latest.current.part.grid, line.beat);
  const now = () => clipsOf(tracks()), chosen = () => now().filter((c) => picked.clips.has(c.id));

  useLayoutEffect(() => {
    const d = drag.current;
    picked.prune(tracks());
    if (renaming && !now().some((c) => c.id === renaming)) setRenaming(undefined);
    if (!d) return;
    const there = new Set(now().map((c) => c.id));
    if (d.held && !there.has(d.held.id)) {
      const { id, is } = d.held, moving = !!picked.draft, { doing } = d;
      d.stop();
      if (moving) act().lostClip(id, is.clip.name, doing);
      return;
    }
    d.all = d.all.filter((c) => there.has(c.id)); // the others just drop out of it
    d.again();
  }, [song.tracks]);
  useEffect(() => {
    const again = () => drag.current?.again(), box = page.current, off = line.watch(again);
    box?.addEventListener("scroll", again);
    return () => { off(); box?.removeEventListener("scroll", again); };
  }, [line, !!song.tracks.length]);
  useEffect(() => () => { drag.current?.stop(); picked.put({ draft: undefined }); }, []);

  /** Asks for something. It's an edit, so the view stops following the playhead. */
  const ask = async <T,>(what: () => Promise<T | void> | T | void) => {
    line.following = false;
    asking.current++;
    try { return await what(); } finally { asking.current--; }
  };
  const lifts = (to: Draft["to"], copy: boolean): Draft => ({ to, copy, lifted: new Set(to.map((l) => l.id)) });
  const land = async (draft: Draft) => {
    picked.put({ draft });
    picked.tell();
    const { to, copy, trim } = draft, plain = to.map(({ id, track, at }) => ({ id, track, at }));
    const made = await ask<string[] | boolean>(() => (trim ? act().trimClips(to.map(({ id, at, is }) => ({ id, at, until: near(at + is.beats) }))) : copy ? act().copyClips(plain) : act().moveClips(plain)));
    if (picked.draft === draft) { // otherwise something newer is under way
      picked.put({ draft: undefined });
      picked.tell();
    }
    if (Array.isArray(made)) picked.choose(made);
    return made;
  };

  /* ---- With the mouse ---- */

  /** The track under the pointer, or the nearest. */
  const rowAt = (y: number) => Math.max(0, [...page.current!.querySelectorAll(".song-track:not(.leaving)")].findLastIndex((e) => e.getBoundingClientRect().top <= y));

  function press(e: Press<HTMLElement>, track: string) {
    if (e.button || e.ctrlKey || drag.current) return; // with Control it's a right-click on a Mac
    const { left } = e.currentTarget.getBoundingClientRect(), beat = line.beatAt(e.clientX - left), hit = clipAt(trackOf(track), beat), id = hit?.clip.id, { shiftKey } = e;
    if (hit && id === undefined) return;
    const edge = hit && !shiftKey ? edgeAt(line, e.clientX - left, hit) : undefined;
    const before = { clips: picked.clips, bars: picked.bars, place: picked.place }, was = !!hit && picked.clips.has(id!), row = ids().indexOf(track), first = barAt(song, Math.max(0, beat));
    if (hit && !was) picked.choose(shiftKey ? [...picked.clips, id!] : [id!]);
    let last: PointerEvent | undefined;
    const d: Dragged = drag.current = { all: hit ? chosen() : [], doing: edge ? "trimmed" : "moved", stop: () => {}, again: () => { if (last) move(last); } };
    if (hit) d.held = d.all.find((c) => c.id === id);
    if (edge) d.all = [d.held!]; // only the one that's held is trimmed

    const clips = (m: PointerEvent) => {
      const { song } = latest.current.part, { from } = hit!, by = line.beatAt(m.clientX - left) - beat;
      const at = Math.abs(by * line.beat) < STILL ? from : snapTo(song, from + by, m.metaKey || m.ctrlKey ? 0 : step());
      d.doing = m.altKey ? "copied" : "moved";
      put(landing(ids(), d.all, at - from, rowAt(m.clientY) - ids().indexOf(track)), m.altKey);
    };
    const trims = (m: PointerEvent) => {
      // The other edge is where the clip has it now, which may not be where it was at the press.
      const { song } = latest.current.part, c = now().find((x) => x.id === id), by = line.beatAt(m.clientX - left) - beat;
      if (!c) return;
      const end = (is: There["is"]) => (edge === "start" ? is.from : is.from + is.beats);
      const to = Math.abs(by * line.beat) < STILL ? end(c.is) : snapTo(song, end(hit!) + by, m.metaKey || m.ctrlKey ? 0 : step());
      put([trimmed(c, edge!, to)], false, true);
    };
    // The same set while the same clips are missing from their places, so those lanes aren't drawn again.
    const put = (to: Draft["to"], copy: boolean, trim?: true) => {
      const { draft } = picked, same = draft && draft.copy === copy && draft.trim === trim && draft.to.length === to.length;
      picked.put({ draft: same ? { ...draft, to } : { ...lifts(to, copy), ...(trim && { trim }) } });
    };
    const bars = (m: PointerEvent) => {
      const { song } = latest.current.part, bar = Math.min(line.last, barAt(song, Math.max(0, line.beatAt(m.clientX - left)))), to = rowAt(m.clientY);
      picked.put({ clips: new Set(), place: undefined, bars: { tracks: ids().slice(Math.min(row, to), Math.max(row, to) + 1), ...bandOf(song, Math.min(first, bar), Math.max(first, bar)) } });
    };
    const move = (m: PointerEvent) => { last = m; (edge ? trims : hit ? clips : bars)(m); };

    line.held = true;
    d.stop = follow(e, { sideways: !!edge, move, over: (how) => {
      drag.current = undefined;
      line.held = false;
      const { draft } = picked;
      if (!hit) {
        if (how === "click") {
          if (shiftKey) return;
          const pressed = trackOf(track);
          if (pressed) picked.letGo(pressed);
          const at = snapTo(song, beat, step(), true);
          if (!goesAt(track, beat)) act().setMarker?.(at); // Play begins there. Nothing that's heard moves. A clip that goes isn't an empty spot
          return void picked.choose([], { track, at });
        }
        if (how === "dropped") picked.put(before);
        return picked.tell();
      }
      if (how === "click" && was) picked.choose(shiftKey ? [...picked.clips].filter((c) => c !== id) : [id!]);
      else if (how === "done" && draft && !stayed(draft.to, edge ? now().filter((c) => c.id === id) : d.all)) void land(draft);
      else if (how !== "click") picked.put({ draft: undefined });
    } });
  }

  const add = async (track: string, beat: number) => {
    const t = trackOf(track), room = t && roomAt(latest.current.part.song, t, beat), made = room && (await ask<string>(() => act().newClip(track, room)));
    if (made) picked.choose([made]);
  };
  const under = (e: MouseEvent<HTMLElement>, track: string) => { const beat = line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left); return { beat, clip: clipAt(trackOf(track), beat) }; };
  /** Opens the clip there, or makes one. */
  /** The clip there that's removed and only still heard. */
  const goesAt = (track: string, beat: number) => trackOf(track)?.lingering?.find((l) => l.from !== undefined && beat >= l.from && beat < l.from + l.beats!);
  const twice = (e: MouseEvent<HTMLElement>, track: string) => {
    const { beat, clip } = under(e, track);
    if (goesAt(track, beat)) return;
    if (clip) latest.current.onOpen(track, clip.from); else void add(track, beat);
  };
  const opens = (e: MouseEvent<HTMLElement>, track: string) => {
    const { beat, clip } = under(e, track), { bars } = picked, id = clip?.clip.id;
    // Anywhere in the selected bars it's theirs, also on a clip in them.
    if (bars?.tracks.includes(track) && beat >= bars.from && beat < bars.to) {
      e.preventDefault();
      return setMenu({ x: e.clientX, y: e.clientY, bars: true });
    }
    const goes = goesAt(track, beat);
    if (goes) {
      e.preventDefault();
      return setMenu({ x: e.clientX, y: e.clientY, goes: goes.leaving });
    }
    if (id === undefined) return;
    e.preventDefault();
    if (!picked.clips.has(id)) picked.choose([id]);
    setMenu({ x: e.clientX, y: e.clientY });
  };

  /* ---- What's done to the selection ---- */

  const anything = () => !!picked.bars || picked.clips.size > 0;
  const copy = () => { const taken = act().takeClips(picked.bars ?? [...picked.clips]); if (taken) board.copied = taken; return !!taken; };
  const remove = (cut?: boolean) => {
    const { bars } = picked, all = chosen(), [first] = all;
    // The place is where they were, so what was cut goes back there.
    if (bars) { picked.choose([], { track: bars.tracks[0]!, at: bars.from }); return void ask(() => act().clearBars(bars, cut)); }
    if (!first) return;
    picked.choose([], { track: first.track, at: span(all)[0] });
    void ask(() => act().removeClips(all.map((c) => c.id)));
  };
  const duplicate = () => {
    const { bars } = picked, all = chosen();
    if (bars) {
      const next = { ...bars, from: bars.to, to: bars.to + bars.to - bars.from };
      void ask<boolean>(() => act().copyBars(bars, bars.to)).then((done) => {
        if (!done) return;
        if (picked.bars === bars) picked.chooseBars(next);
        line.reveal(next.from);
      });
    } else if (all.length) {
      const [from, to] = span(all);
      void land(lifts(landing(ids(), all, to - from, 0), true)).then((made) => {
        if (!made) return;
        if (Array.isArray(made)) act().afterEnd?.(made);
        line.reveal(to);
      });
    }
  };
  /** As many empty bars as are selected, before them, on every track. They're selected then. */
  const insert = async () => {
    const { bars } = picked;
    if (!bars) return;
    const { song } = latest.current.part, long = barAt(song, bars.to - 0.001) - barAt(song, bars.from) + 1;
    const made = await ask<{ from: number; to: number }>(() => act().insertBars(bars.from, long));
    if (!made) return;
    const [first] = bars.tracks;
    if (picked.bars === bars) picked.chooseBars({ tracks: bars.tracks, ...made }, { track: first!, at: made.from });
    line.reveal(made.from);
  };
  /** The selected bars go from every track, and all that's after them moves up. Nothing is selected then. */
  const close = async () => {
    const { bars } = picked;
    if (bars && (await ask<boolean>(() => act().removeBars(bars.from, bars.to))) && picked.bars === bars) picked.choose([], { track: bars.tracks[0]!, at: bars.from });
  };
  const split = async () => {
    const { part } = latest.current, { place } = picked, at = place?.at ?? snapTo(part.song, part.now.beat(), step()), all = chosen();
    const inside = all.filter((c) => at > c.is.from && at < c.is.from + c.is.beats), made = await ask<string[]>(() => act().splitClips(all.map((c) => c.id), at));
    // The place goes to the cut, so Delete takes the second part.
    if (made?.length) picked.choose(made, { track: (inside.find((c) => c.track === place?.track) ?? inside[0]!).track, at });
  };
  const rename = () => {
    const [first] = chosen();
    if (!first) return;
    line.reveal(first.is.from);
    setRenaming(first.id);
  };
  /** By keyboard, the end of every selected clip goes to the next line. A key that's held down goes on from the draft. */
  function stretch(way: 1 | -1) {
    const drawn = picked.draft?.trim ? picked.draft.to : undefined, all = chosen().map((c): There => { const l = drawn?.find((x) => x.id === c.id); return l ? { ...c, is: l.is } : c; });
    const to = stretched(all, (c) => nextLine(latest.current.part.song, c.is.from + c.is.beats, step(), way));
    if (!all.length || stayed(to, to.map((l) => all.find((c) => c.id === l.id)!))) return;
    void land({ ...lifts(to, false), trim: true });
    line.reveal(Math.max(...to.map((l) => l.at + l.is.beats)));
  }
  const paste = async () => {
    const { copied } = board, { part, selected } = latest.current, { place } = picked;
    const all = copied && pasting(copied, ids(), place, snapTo(part.song, part.now.beat(), step()), selected);
    if (!copied || !all?.length) return;
    const left = all.length < copied.clips.length ? { of: copied.clips.length, below: tracks().at(-1)!.name } : undefined;
    const made = await ask<string[]>(() => act().pasteClips(all, copied, left));
    if (!made) return;
    picked.choose(made, place && { track: place.track, at: place.at + copied.long }); // so the next goes after it
    line.reveal(Math.min(...all.map((c) => c.at)));
  };
  /** Where the menu was opened is where it asks what becomes of the ring. With a key there's no menu, and no line of this either. */
  const sampled = ([one, more]: There[]) => (one?.id === undefined || more ? undefined : { empty: !one.is.clip.notes.length, ask: () => askEnd(menu, (tail) => act().sample(one.track, one.is.from, one.is.from + one.is.beats, tail)) });
  const lines = () => { const all = chosen(); return all.length ? clipMenu({ view: "Song", act: act(), id: all.length === 1 ? all[0]!.id : undefined, open: () => latest.current.onOpen(all[0]!.track, all[0]!.is.from), rename, duplicate, split: () => void split(), copy, toClips: () => void ask(() => act().copyToClips(all.map((c) => c.id))), sample: sampled(all), remove: () => remove() }) : []; };

  const barLines = (): MenuItem[] => {
    const { bars } = picked, { song, now, act } = latest.current.part;
    const looping = !!bars && !!(song.loop?.waiting || song.loop?.now?.on) && bandIsOver(song, bars);
    // The rest do to the bars what their keys do, in the words and order of a clip's menu.
    return bars ? [
      { name: "Loop these bars", keys: "L", ticked: looping, cannot: notYet(act, "loop"), onPress: () => pressLoop(song, act, now.beat(), bars) },
      { name: "Duplicate", keys: "⌘D", onPress: duplicate },
      { name: "Copy", keys: "⌘C", onPress: copy },
      { name: "Remove", keys: "⌫", onPress: () => remove() },
      { name: "Insert empty bars before", onPress: insert },
      { name: "Remove and close the gap", onPress: close },
    ] : [];
  };

  /* ---- With the keyboard ---- */

  const laneOf = (track: string) => page.current!.querySelector<HTMLElement>(`[data-lane="${CSS.escape(track)}"]`);
  /** The keyboard goes to that lane, and the place can be seen. */
  const show = ({ track, at }: Place) => {
    const lane = laneOf(track);
    if (lane !== document.activeElement) lane?.focus({ preventScroll: true });
    lane?.scrollIntoView({ block: "nearest" });
    line.reveal(at);
  };
  /** Where the arrows go on from. */
  const start = (track: string): Place => {
    const [first] = chosen(), beat = latest.current.part.now.beat();
    return picked.place ?? (first && { track: first.track, at: first.is.from }) ?? { track, at: snapTo(latest.current.part.song, line.shows(beat) ? beat : line.view[0], step(), true) };
  };
  const idAt = ({ track, at }: Place) => clipAt(trackOf(track), at)?.clip.id;
  /** The place goes there, and what's under it is selected. */
  const goTo = (to: Place, before: Iterable<string> = []) => { const id = idAt(to); picked.choose(id === undefined ? before : [...before, id], to); show(to); };

  /** Moves the selected clips. A key that's held down goes on from where the last one put them. */
  function shift(way: 1 | -1, along: boolean) {
    const now = picked.draft?.to, all = chosen().map((c): There => { const l = now?.find((x) => x.id === c.id); return l ? { id: c.id, track: l.track, is: { ...c.is, from: l.at } } : c; });
    const held = all.toSorted((a, b) => a.is.from - b.is.from)[0];
    if (!held) return;
    const to = landing(ids(), all, along ? nextLine(latest.current.part.song, held.is.from, step(), way) - held.is.from : 0, along ? 0 : way), mine = to.find((l) => l.id === held.id)!;
    if (stayed(to, all)) return;
    if (picked.place) picked.choose(picked.clips, { track: mine.track, at: mine.at });
    // Drawn from where each clip really is.
    void land(lifts(to, false));
    show(mine);
  }

  const began = useRef<{ bars: Bars; at: Place }>(undefined); // where bars selected by keyboard began
  /** Whole bars, from the one where it began to the one where the place is now. The first press selects that one. */
  function more(way: 1 | -1, along: boolean, was: Place) {
    const { song } = latest.current.part, all = ids(), { bars, place } = picked;
    const from = !bars ? was : began.current?.bars === bars ? began.current.at : { track: bars.tracks[0]!, at: bars.from };
    let to = place ?? (bars ? { track: bars.tracks.at(-1)!, at: startOf(song, barAt(song, bars.to) - 1) } : was);
    if (bars) to = along ? { ...to, at: startOf(song, Math.max(1, Math.min(line.last, barAt(song, to.at) + way))) } : { ...to, track: all[Math.max(0, Math.min(all.length - 1, all.indexOf(to.track) + way))]! };
    const [a, b] = [all.indexOf(from.track), all.indexOf(to.track)], [x, y] = [barAt(song, from.at), barAt(song, to.at)];
    const now = { tracks: all.slice(Math.min(a, b), Math.max(a, b) + 1), ...bandOf(song, Math.min(x, y), Math.max(x, y)) };
    began.current = { bars: now, at: from };
    picked.chooseBars(now, to);
    show(to);
  }

  function arrow(way: 1 | -1, along: boolean, keys: string, track: string) {
    if (keys === "⌥") return shift(way, along);
    const { song } = latest.current.part, all = ids(), was = start(track), row = trackOf(was.track)!.placed;
    const next = (at: number): Place => (along ? { ...was, at: Math.max(0, Math.min(nextLine(song, line.end, step(), -1), at)) } : { ...was, track: all[Math.max(0, Math.min(all.length - 1, all.indexOf(was.track) + way))]! });
    if (keys === "⌘") { // to the next edge of a clip on this track
      const edges = row.flatMap((p) => [p.from, p.from + p.beats]), to = way > 0 ? Math.min(...edges.filter((x) => x > was.at + 1e-4)) : Math.max(...edges.filter((x) => x < was.at - 1e-4));
      if (along && Number.isFinite(to)) goTo({ ...was, at: to });
    } else if (keys === "⇧") {
      if (picked.bars || (!picked.clips.size && idAt(was) === undefined)) return more(way, along, was);
      // To the next clip on this track, or to this place on the next track.
      const there = way > 0 ? row.find((p) => p.from > was.at) : row.findLast((p) => p.from + p.beats <= was.at);
      if (!along) goTo(next(was.at), picked.clips); else if (there) goTo({ ...was, at: there.from }, picked.clips);
    } else goTo(picked.place || chosen().length ? next(nextLine(song, was.at, step(), way)) : was); // the first press only shows where it is
  }

  function key(e: KeyboardEvent<HTMLElement>, track: string) {
    if (e.target !== e.currentTarget) return; // something in it has the keyboard
    const name = keyName(e), [, keys, to] = /^([⌥⇧⌘]?)([←→↑↓])$/.exec(name) ?? [];
    const once = (does: () => unknown) => { if (!e.repeat) does(); };
    if (name === "⌥⇧←" || name === "⌥⇧→") {
      if (!e.repeat || !asking.current) stretch(name === "⌥⇧→" ? 1 : -1);
    } else if (to && keys !== undefined) {
      if (keys !== "⌥" || !e.repeat || !asking.current) arrow(to === "→" || to === "↓" ? 1 : -1, to === "→" || to === "←", keys, track);
    } else if (name === "⌘↩" && picked.bars) {
      const { tracks, from } = picked.bars, lane = picked.place && picked.bars.tracks.includes(picked.place.track) ? picked.place.track : tracks[0]!, box = laneOf(lane)?.getBoundingClientRect();
      if (!box) return;
      once(() => setMenu({ x: box.left + Math.max(0, Math.min(line.wide, line.x(from))) + 8, y: box.top + box.height / 2, bars: true }));
    } else if (name === "⌘↩") {
      const [first] = chosen(), box = first && laneOf(first.track)?.getBoundingClientRect();
      if (!first || !box) return;
      once(() => setMenu({ x: box.left + Math.max(0, Math.min(line.wide, line.x(first.is.from))) + 8, y: box.top + box.height / 2 }));
    } else if (name === "⌘A") once(() => picked.choose(now().map((c) => c.id)));
    else if (name === "⌘V") once(paste);
    else if (name === "ESCAPE") { if (!anything() && !picked.place) return; picked.choose([]); }
    else if (name === "⌘X" && anything()) once(() => { if (copy()) remove(true); });
    else if (name === "⌘C" && picked.bars) once(copy);
    else if (name === "⌘D" && picked.bars) once(duplicate);
    else if (name === "⌫" && picked.bars) once(() => remove());
    else {
      const does = lines().find((m) => m.keys === name && !m.cannot && !m.disabled);
      if (does) once(does.onPress);
      else if (name === "↩" && picked.place && !picked.bars) once(() => add(picked.place!.track, picked.place!.at));
      else return;
    }
    e.preventDefault();
  }

  // Side by side: in each other's place, the second would be taken for the first, which is closed.
  const shown: ReactNode = <>{menu && <ActionsAt at={menu} label={menu.bars ? "Selected bars" : "Clip"} items={menu.goes ? [cancelItem(act(), menu.goes)] : menu.bars ? barLines() : lines()} onClose={() => setMenu(undefined)} />}{asksEnd}</>;
  /** The pointer says where an edge can be taken. */
  const point = (e: Press<HTMLElement>, track: string) => {
    if (drag.current) return;
    const x = e.clientX - e.currentTarget.getBoundingClientRect().left, hit = clipAt(trackOf(track), line.beatAt(x));
    e.currentTarget.style.cursor = hit?.clip.id !== undefined && edgeAt(line, x, hit) ? "ew-resize" : "";
  };
  /** The name field of the clip that's being renamed, if it's on this track. */
  const naming = (track: string) => {
    const c = renaming === undefined ? undefined : now().find((x) => x.id === renaming && x.track === track);
    return c && <NameField key={c.id} line={line} from={c.is.from} name={c.is.clip.name} onDone={(name) => closes(name && name !== c.is.clip.name ? ask<string>(() => act().renameClip(c.id, name)) : undefined, () => setRenaming(undefined))} />;
  };
  return { press, twice, opens, key, point, goesAt, naming, picked, dragging: () => !!drag.current, menu: shown };
}

/** Stands over the clip's name. It stays at the clip's start while the view moves, or at the left edge if that's out of sight. */
function NameField({ line, from, name, onDone }: { line: Timeline; from: number; name: string; onDone: (name: string | undefined) => string | void | Promise<string | void> }) {
  const left = useSeen(line, () => Math.max(0, Math.round(line.x(from))));
  const stop = (e: { stopPropagation: () => void }) => e.stopPropagation(); // the lane under it isn't pressed
  return (
    <div className="rename-clip" style={{ left }} onPointerDown={stop} onDoubleClick={stop} onContextMenu={stop}>
      <Rename label="Clip name" name={name} onDone={onDone} />
    </div>
  );
}

/** A track's lane in Song. */
export function ClipLane({ lanes, part, over }: { lanes: Lanes; part: LanePart; over: Slots["over"] }) {
  const { track: t, line } = part, why = whyLeaving(t);
  // One that's only still heard is to be looked at: nothing on it is selected, dragged or typed.
  if (why) return <div className="timeline" role="group" aria-label={`${t.name}, clips. ${why}`} data-hint={why}><Lane part={part} over={over} picked={lanes.picked} /></div>;
  return (
    <div className="timeline" data-lane={t.id} role="group" tabIndex={0} aria-label={`${t.name}, clips. The arrows move the place`}
      onPointerDown={(e) => lanes.press(e, t.id)} onDoubleClick={(e) => lanes.twice(e, t.id)} onContextMenu={(e) => lanes.opens(e, t.id)} onKeyDown={(e) => lanes.key(e, t.id)}
      onPointerMove={(e) => { // pointing at a clip says in full what may not fit on it
        lanes.point(e, t.id);
        const on = lanes.dragging() ? undefined : clipAt(t, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left))?.clip, words = on && t.lack?.why;
        const goes = lanes.goesAt(t.id, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left));
        const beat = line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left), silent = !lanes.dragging() && beat >= (part.song.end ?? Infinity) && !!clipAt(t, beat);
        hintOn(e.currentTarget, goes ? whyLeaving({ name: goes.clip.name, leaving: goes.leaving })! : silent ? AFTER : words ? `${on.name}: ${words}` : undefined);
      }}>
      <Lane part={part} over={over} picked={lanes.picked} />
      {lanes.naming(t.id)}
    </div>
  );
}

/** What's selected, or where the place is, for a screen reader. */
export function Spoken({ song, picked }: { song: Song; picked: Picked }) {
  const text = useSyncExternalStore(picked.watch, () => {
    const { bars, clips, place } = picked;
    if (bars) return `${aloud(song, bars)} selected on ${bars.tracks.length === 1 ? song.tracks.find((t) => t.id === bars.tracks[0])?.name : `${bars.tracks.length} tracks`}`;
    if (clips.size > 1) return `${clips.size} clips selected`;
    const one = clips.size ? clipsOf(song.tracks).find((c) => clips.has(c.id)) : undefined, at = place ?? (one && { track: one.track, at: one.is.from }), t = at && song.tracks.find((x) => x.id === at.track);
    return at && t ? `${t.name}, ${position(song, at.at)}, ${one ? `“${one.is.clip.name}” selected${one.is.from >= (song.end ?? Infinity) - 0.001 ? ", after the end marker" : ""}` : "empty"}` : "";
  });
  return <span className="spoken" role="status">{text}</span>;
}
