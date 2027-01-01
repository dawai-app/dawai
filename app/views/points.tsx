// Pressing and dragging the points of a line of automation: selecting, adding, moving and removing them, a box with Shift,
// drawing with Option, and the keys, with adding, cut, copy, paste and duplicate among them.
// A selected point's value can be typed too, in a panel at the point.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer, as in the note editor.
import { useEffect, useId, useRef, useState, useSyncExternalStore, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { ActionsAt, PanelUnder, keyName, type MenuItem } from "../look/index.ts";
import { TICKS_PER_QUARTER, TimeMap } from "../time/map.ts";
import { PAD, inLoop, onto, partner, places, room, stroked, under, valueAt, type Repeats } from "./automation.ts";
import { barAt, position, startOf } from "./bars.ts";
import { follow } from "./drag.ts";
import { stepOf } from "./grid.tsx";
import { clipBars } from "./kept.ts";
import type { Automates, Clip, CopiedPoints, LineOf, Point, Song, Stroke } from "./model.ts";
import { board } from "./picked.ts";
import type { TabPart } from "./slot.ts";
import { near, nextLine, snapTo } from "./snap.ts";
import { Zooming, type Stretch } from "./timeline.ts";
import { Typed, type Leaving } from "./typed.tsx";

const STILL = 6; // pixels. Moved less than this to the side, a point keeps its time
const TICK = 1 / TICKS_PER_QUARTER;
const NEW = "?new";
const NUDGE = 0.05; // of the knob's way: what Option+Up and Down move by

/** What's shown in place of the song's points until dawai has answered. */
export interface Draft { moved: ReadonlyMap<string, { at: number; value: number }>; added?: Point; stroke?: Stroke }

export function drafted(points: readonly Point[], draft: Draft | undefined): readonly Point[] {
  if (!draft) return points;
  const all = points.map((p) => (draft.moved.has(p.id) ? { ...p, ...draft.moved.get(p.id)! } : p));
  if (draft.added) all.push(draft.added);
  const { stroke } = draft;
  const drawn = stroke?.points.map((p, i): Point => ({ id: `${NEW}${i}`, text: "", then: "line", ...p })) ?? [];
  return [...(stroke ? all.filter((p) => p.at < stroke.from || p.at > stroke.until) : all), ...drawn].sort((a, b) => a.at - b.at);
}

/** A box being dragged: the beats of what's drawn, and the heights. */
export interface Box { from: number; to: number; low: number; high: number }

/** The bars the Grid goes by for a clip below Clips and Sound: its own, from its start. */
function ownBars(song: Pick<Song, "time">, clip: Clip): Pick<Song, "time"> {
  const { bar, beat } = clipBars(song, clip);
  return { time: new TimeMap([{ at: 0, top: Math.round(bar / beat), bottom: Math.round(4 / beat) }], [{ at: 0, bpm: 120, glides: false }]) };
}

/** `clip`: it's the clip's line that's shown, and how it repeats. `line`: what it's drawn along. `onEdit`: before anything is
 *  changed. */
interface Given { part: TabPart; a: Automates; box: RefObject<HTMLElement | null>; line: Stretch; clip?: Repeats & { id: string; of: Clip }; onEdit: () => void }

export function usePoints(given: Given) {
  const latest = useRef(given), stop = useRef<() => void>(undefined), presses = useRef<[string?, string?]>([]);
  const [menu, open] = useState<{ x: number; y: number }>();
  /** The point whose value is being typed, where it was on the screen, and the panel's anchor there. */
  const [typing, type] = useState<{ id: string; x: number; y: number }>(), [anchor, setAnchor] = useState<HTMLDivElement | null>(null), leaving: Leaving = useRef(new Set<() => void>());
  latest.current = given;
  const { a, box, clip } = given, key = `${a.id} ${clip?.id ?? ""}`, of: LineOf = { id: a.id, ...(clip && { clip: clip.id }) };
  /** As they are now. */
  const points = (): readonly Point[] => {
    const { a, clip, part } = latest.current, now = [...(part.track.automation ?? []), ...(part.song.shared ?? [])].find((x) => x.id === a.id) ?? a;
    return (clip ? now.clips?.get(clip.id) : now.song) ?? [];
  };
  const draft = () => latest.current.part.kept.get<Draft | undefined>(`draft ${key}`, undefined);
  const picked = (): ReadonlySet<string> => {
    const all = latest.current.part.kept.get<ReadonlySet<string>>(`picked ${key}`, new Set()), there = new Set(points().map((p) => p.id));
    return new Set([...all].filter((id) => there.has(id)));
  };
  const pick = (ids: Iterable<string>) => latest.current.part.kept.set(`picked ${key}`, new Set(ids));
  /** Changes are asked one after another, so each is about what the one before left. */
  const changes = useRef<Promise<unknown>>(Promise.resolve()), asking = useRef(0);
  /** Asks for something. It's an edit, so the view stops following the playhead. The draft stays until the answer. */
  const land = async (shown: Draft | undefined, what: () => unknown) => {
    const { line, part, onEdit } = latest.current, { kept } = part;
    onEdit();
    if (line instanceof Zooming) line.following = false;
    kept.set(`draft ${key}`, shown);
    asking.current++;
    try { await (changes.current = changes.current.then(what)); } finally {
      asking.current--;
      if (kept.get(`draft ${key}`, undefined) === shown) kept.set(`draft ${key}`, undefined);
    }
  };

  /** Where the pointer is, in the lane and along what's drawn. */
  const where = (m: { clientX: number; clientY: number }) => {
    const { box, line, part } = latest.current, r = box.current!.getBoundingClientRect(), [from, to] = line.view;
    const x = m.clientX - r.left, y = m.clientY - r.top, wide = r.width / (to - from);
    // Along the song it's the song's timeline, which the ruler measures. Below Clips and Sound the lane is its own width.
    const at = (beat: number) => (part.alongSong ? line.x(beat) : (beat - from) * wide), beat = part.alongSong ? line.beatAt(x) : from + x / wide;
    return { x, y, h: r.height, at, beat, per: part.alongSong ? line.beat : wide };
  };
  const hitAt = (m: { clientX: number; clientY: number }) => {
    const w = where(m);
    return under(points(), w, w.at, w.h, w.beat, latest.current.clip);
  };
  const heightAt = (y: number, h: number) => Math.max(0, Math.min(1, 1 - (y - PAD) / (h - 2 * PAD)));
  const rounded = (value: number) => latest.current.part.act.heightAt(latest.current.a.id, value).value;
  /** Whose bars what's drawn goes by. */
  const timing = () => { const { part, clip } = latest.current; return part.alongSong || !clip ? part.song : ownBars(part.song, clip.of); };
  /** The Grid's line nearest a beat of what's drawn, or with `free`, where it is. */
  const snapped = (beat: number, per: number, free: boolean) => snapTo(timing(), beat, free ? 0 : stepOf(latest.current.part.grid, per));
  /** Pixels to a beat, as `where` has it: below Clips the lane is its own width. */
  const perBeat = () => { const { part, line, box } = latest.current, [from, to] = line.view; return part.alongSong ? line.beat : box.current!.clientWidth / (to - from); };
  const jumps = (at: number, value: number | undefined, not: string) => onto(points(), at, value, not);
  /** The time a new point gets for a beat of what's drawn. `origin`: where its loop begins there. */
  const newAt = (beat: number, origin: number, per: number, free: boolean) => {
    const { clip } = latest.current, on = near(snapped(beat, per, free) - origin);
    return Math.max(0, clip ? Math.min(on, near(clip.every - TICK)) : on);
  };

  /** Follows the pointer for one drag, which `move` turns into the draft. */
  function follows(e: Press<HTMLElement>, move: (m: PointerEvent) => Draft, over: (how: "done" | "dropped" | "click", shown: Draft | undefined) => void) {
    const { line, part } = latest.current, { kept } = part;
    let shown: Draft | undefined;
    if (line instanceof Zooming) line.held = true;
    stop.current = follow(e, {
      move: (m) => { shown = move(m); kept.set(`draft ${key}`, shown); },
      over: (how) => {
        stop.current = undefined;
        if (line instanceof Zooming) line.held = false;
        if (how === "dropped") kept.set(`draft ${key}`, undefined);
        over(how, shown);
      },
    });
  }

  /** A new point. Where the setting has no line yet, in the clip or the song, a click puts it where the knob is, so that nothing
   *  sounds different. */
  function add(e: Press<HTMLElement>) {
    const { clip } = latest.current, start = where(e);
    if (clip && (start.beat < clip.from || start.beat >= clip.until)) return;
    const origin = clip ? start.beat - inLoop(start.beat, clip) : 0;
    const made = (m: { clientX: number; clientY: number; metaKey: boolean }) => {
      const w = where(m), at = newAt(w.beat, origin, w.per, m.metaKey);
      return { id: NEW, text: "", at, value: rounded(heightAt(w.y, w.h)), then: points().findLast((p) => p.at <= at)?.then ?? ("line" as const) };
    };
    const first = made(e);
    follows(e, (m) => ({ moved: new Map(), added: made(m) }), (how, shown) => {
      if (how === "dropped") return;
      const p = shown?.added ?? first, value = how === "click" && !points().length && !latest.current.a.song ? undefined : p.value;
      void land(value === undefined ? undefined : { moved: new Map(), added: p },
        () => latest.current.part.act.putPoints(of, [{ at: p.at, then: p.then, ...(value !== undefined && { value }) }], jumps(p.at, value, NEW)));
    });
  }

  /** Freehand: the line follows the pointer, off the Grid. In a clip it stays in the repeat it started in. */
  function draw(e: Press<HTMLElement>) {
    const { clip } = latest.current, start = where(e);
    if (clip && (start.beat < clip.from || start.beat >= clip.until)) return;
    const origin = clip ? start.beat - inLoop(start.beat, clip) : 0;
    let drawn = new Map<number, number>(), was: number | undefined;
    const to = (m: { clientX: number; clientY: number }): Draft => {
      // Not past the clip's ends, where its loop's other beats are not what's under the pointer.
      const w = where(m), at = near(Math.max(0, clip ? Math.max(clip.from - origin, Math.min(w.beat - origin, clip.every, clip.until - origin)) : w.beat));
      drawn = stroked(drawn, was, { at, value: heightAt(w.y, w.h) });
      was = at;
      const points = [...drawn].map(([at, value]) => ({ at, value })).sort((a, b) => a.at - b.at);
      return { moved: new Map(), stroke: { from: points[0]!.at, until: points.at(-1)!.at, points } };
    };
    to(e);
    follows(e, to, (how, shown) => {
      const stroke = shown?.stroke;
      if (how !== "done" || !stroke) return;
      // One that only went up or down has no length, so it draws nothing.
      if (stroke.until > stroke.from) void land(shown, () => latest.current.part.act.drawLine(of, stroke));
      else latest.current.part.kept.set(`draft ${key}`, undefined);
    });
  }

  const boxed = () => latest.current.part.kept.get<Box | undefined>(`box ${key}`, undefined);
  /** Selects what's in the box too. Without a move it's a click, which takes `on` in or out. */
  function around(e: Press<HTMLElement>, on: readonly string[]) {
    const { line, part } = latest.current, { kept } = part, was = [...picked()], start = where(e);
    const height = (y: number, h: number) => 1 - (y - PAD) / (h - 2 * PAD);
    if (line instanceof Zooming) line.held = true;
    stop.current = follow(e, {
      move: (m) => {
        const w = where(m), [a, b] = [height(start.y, start.h), height(w.y, w.h)];
        const area = { from: Math.min(start.beat, w.beat), to: Math.max(start.beat, w.beat), low: Math.min(a, b), high: Math.max(a, b) };
        kept.set(`box ${key}`, area);
        pick([...was, ...places(points(), [area.from, area.to], latest.current.clip).filter((p) => p.value >= area.low && p.value <= area.high).map((p) => p.id)]);
      },
      over: (how) => {
        stop.current = undefined;
        if (line instanceof Zooming) line.held = false;
        kept.set(`box ${key}`, undefined);
        if (how === "dropped") pick(was);
        else if (how === "click" && on.length) pick(on.every((id) => was.includes(id)) ? was.filter((id) => !on.includes(id)) : [...was, ...on]);
      },
    });
  }

  function press(e: Press<HTMLElement>) {
    if (e.button || e.ctrlKey || stop.current) return; // with Control it's a right-click on a Mac
    e.currentTarget.focus({ preventScroll: true });
    if (e.altKey) { presses.current = [presses.current[1], undefined]; pick([]); return draw(e); }
    const hit = hitAt(e), was = picked();
    presses.current = [presses.current[1], hit?.id];
    // The upright of a jump takes hold of both ends.
    if (e.shiftKey) return around(e, !hit ? [] : hit.upright ? [hit.id, partner(points(), hit.id)!.id] : [hit.id]);
    if (!hit) {
      if (was.size) pick([]); else add(e);
      return;
    }
    const id = hit.id, had = was.has(id), other = partner(points(), id);
    const taken = hit.upright ? [id, other!.id] : had ? [...was] : [id];
    if (!had || hit.upright) pick(taken);
    const sent = hit.upright ? [id] : taken, alone = !hit.upright && !!other && taken.length === 1, start = where(e);
    follows(e, (m) => {
      const { clip } = latest.current, now = points(), held = now.find((p) => p.id === id), w = where(m);
      if (!held) return { moved: new Map() };
      // What goes sideways takes the other end of its jump along. An end by itself only goes up and down.
      const moving = new Set(sent.flatMap((x) => (alone ? [x] : [x, partner(now, x)?.id ?? x])));
      let by = 0;
      if (!alone && Math.abs(m.clientX - e.clientX) >= STILL) {
        const to = snapped(hit.origin + held.at + w.beat - start.beat, w.per, m.metaKey) - hit.origin, [down, up] = room(now, moving, clip?.every);
        by = Math.max(down, Math.min(up, near(to - held.at)));
      }
      const up = hit.upright ? 0 : (start.y - w.y) / (w.h - 2 * PAD);
      return { moved: new Map(now.filter((p) => moving.has(p.id)).map((p) => [p.id, { at: near(p.at + by), value: up && sent.includes(p.id) ? rounded(Math.max(0, Math.min(1, p.value + up))) : p.value }])) };
    }, (how, shown) => {
      if (how === "click") return had && !hit.upright ? pick([id]) : undefined;
      if (how !== "done" || !shown) return;
      const moves = points().flatMap((p) => {
        // All that the draft moved, both ends of a jump too: the core only carries the other end along where the first one holds.
        const to = shown.moved.get(p.id);
        return to && (Math.abs(to.at - p.at) > TICK / 2 || Math.abs(to.value - p.value) > 1e-9) ? [{ id: p.id, ...to }] : [];
      });
      const [one] = moves;
      if (!one) return latest.current.part.kept.set(`draft ${key}`, undefined);
      const jump = moves.length === 1 && !other && jumps(one.at, one.value, one.id);
      void land(shown, () => latest.current.part.act.movePoints(of, moves, jump));
    });
  }

  /** Over a jump's upright, the pointer says it goes sideways. */
  function hover(e: Press<HTMLElement>) {
    if (!stop.current) e.currentTarget.style.cursor = hitAt(e)?.upright ? "ew-resize" : "";
  }

  function remove(ids: readonly string[]) {
    if (!ids.length) return;
    pick([]);
    void land(undefined, () => latest.current.part.act.removePoints(of, ids));
  }
  /** Removes the point, if the first of the two presses was on it already. */
  function twice(_: MouseEvent) {
    const [first, second] = presses.current;
    if (first !== undefined && first === second) remove([first]);
  }
  function context(e: MouseEvent) {
    e.preventDefault();
    const hit = hitAt(e);
    if (!hit || hit.upright || stop.current) return;
    if (!picked().has(hit.id)) pick([hit.id]);
    open({ x: e.clientX, y: e.clientY });
  }
  /** As they're seen. Keys go on from these, also before dawai has answered. */
  const seen = () => drafted(points(), draft());
  const reveal = (at: number) => { const { line, clip } = latest.current; if (line instanceof Zooming) line.reveal(at + (clip ? clip.from - clip.into : 0)); };
  /** To the point before or after. With nothing selected, the one nearest the playhead. */
  function go(way: 1 | -1, more: boolean) {
    const { part, line, clip } = latest.current, all = seen().filter((p) => !clip || p.at < clip.every); // past the loop's end none is drawn
    const was = picked(), chosen = all.filter((p) => was.has(p.id));
    if (!all.length) return;
    let to: Point | undefined;
    if (chosen.length) to = all[all.indexOf(chosen.at(way)!) + way] ?? chosen.at(way)!;
    else {
      const [first, last] = line.view, now = (clip ? part.inClip : part.inSong)!.at(), here = now >= first && now < last ? now : first, at = clip ? inLoop(here, clip) : here;
      to = all.reduce((best, p) => (Math.abs(p.at - at) < Math.abs(best.at - at) ? p : best));
    }
    pick(more ? [...was, to.id] : [to.id]);
    reveal(to.at);
  }
  /** Moves what's selected: sideways a step of the Grid, up and down a small step of the knob. */
  function nudge(along: number, up: number) {
    const all = seen(), was = picked(), chosen = all.filter((p) => was.has(p.id)), { part, clip, a } = latest.current;
    if (!chosen.length) return;
    // What goes sideways takes the other end of its jump along.
    const moving = new Set(chosen.flatMap((p) => (along ? [p.id, partner(all, p.id)?.id ?? p.id] : [p.id])));
    let by = 0;
    if (along) {
      const first = chosen[0]!, origin = clip ? clip.from - clip.into : 0, timed = part.alongSong || !clip ? part.song : ownBars(part.song, clip.of);
      const [down, most] = room(all, moving, clip?.every), step = stepOf(part.grid, perBeat());
      by = Math.max(down, Math.min(most, near(nextLine(timed, origin + first.at, step, along as 1 | -1) - origin - first.at)));
    }
    /** A small step, or for what has fewer values, as far as the next. */
    const higher = (value: number) => {
      for (let h = value + up * NUDGE; ; h += up * NUDGE) {
        const to = rounded(Math.max(0, Math.min(1, h)));
        if (to !== value || h <= 0 || h >= 1 || !a.steps) return to;
      }
    };
    const moves = all.flatMap((p) => {
      if (!moving.has(p.id)) return [];
      const to = { id: p.id, at: near(p.at + by), value: up ? higher(p.value) : p.value };
      return to.at !== p.at || to.value !== p.value ? [to] : [];
    });
    if (!moves.length) return;
    reveal(moves[0]!.at);
    // One that's moved by itself onto another makes a jump with it, as a dragged one does.
    const [one] = moves, jump = moves.length === 1 && !partner(all, one!.id) && jumps(one!.at, one!.value, one!.id);
    const shown: Draft = { moved: new Map([...(draft()?.moved ?? []), ...moves.map((m) => [m.id, { at: m.at, value: m.value }] as const)]) };
    void land(shown, () => latest.current.part.act.movePoints(of, moves, jump));
  }
  /** A new point at the playhead, on the line as it is there, or the one that's there already. Where the playhead isn't in the
   *  lane, at the start of what's in sight. */
  function addHere() {
    const { a, clip, part, line } = latest.current, now = (clip ? part.inClip : part.inSong)!.at();
    const [first, last] = line.view, from = clip ? Math.max(first, clip.from) : first, until = clip ? Math.min(last, clip.until) : last;
    if (asking.current || until <= from) return;
    const beat = now >= from && now < until ? now : from, at = newAt(beat, clip ? beat - inLoop(beat, clip) : 0, perBeat(), false);
    const all = seen(), there = all.find((p) => Math.abs(p.at - at) < TICK / 2);
    reveal(at);
    if (there) return pick([there.id]);
    // An empty lane: what the setting has now. That's the song's line, if it has one, and otherwise the knob.
    const level = all.length ? valueAt(all, at, a.steps) : a.song?.length ? valueAt(a.song, part.inSong.at(), a.steps) : undefined;
    const value = level === undefined ? undefined : rounded(level), then = all.findLast((p) => p.at <= at)?.then ?? "line";
    void land(value === undefined ? undefined : { moved: new Map(), added: { id: NEW, text: "", at, value, then } }, async () => {
      const made = await latest.current.part.act.putPoints(of, [{ at, then, ...(value !== undefined && { value }) }]);
      if (made) pick(made);
    });
  }

  /* ---- Cut, copy and paste ---- */

  /** The selected ones, as they're shown. */
  const mine = () => { const was = picked(); return seen().filter((p) => was.has(p.id)); };
  const copy = () => {
    const taken = latest.current.part.act.takePoints(of, mine().map((p) => p.id));
    if (taken) board.points = taken;
    return !!taken;
  };
  /** The first goes to `at`, and they're selected once they're there. What would be past a clip's end is left out. */
  function put(copied: CopiedPoints, at: number) {
    const { clip } = latest.current;
    const fit = clip ? { ...copied, points: copied.points.filter((p) => near(at + p.after) < clip.every) } : copied;
    pick([]);
    if (fit.points.length) reveal(at);
    void land(undefined, async () => { const made = await latest.current.part.act.pastePoints(of, fit, at); if (made) pick(made); });
  }
  /** At the Grid's line by the playhead, and in a clip that the playhead isn't in, at its loop's start. */
  function paste(copied: CopiedPoints) {
    const { part, clip } = latest.current, now = (clip ? part.inClip : part.inSong)!.at();
    if (!clip) return put(copied, snapped(now, perBeat(), false));
    if (now < clip.from || now >= clip.until) return put(copied, 0);
    const loop = inLoop(now, clip), origin = now - loop;
    put(copied, Math.max(0, near(snapped(origin + loop, perBeat(), false) - origin)) % clip.every);
  }
  /** A copy as many whole bars later as the selected ones touch. */
  function duplicate() {
    const chosen = mine(), copied = latest.current.part.act.takePoints(of, chosen.map((p) => p.id));
    if (!copied) return;
    const { clip } = latest.current, origin = clip ? clip.from - clip.into : 0, timed = timing();
    const first = origin + Math.min(...chosen.map((p) => p.at)), last = origin + Math.max(...chosen.map((p) => p.at)), bar = barAt(timed, first);
    put(copied, near(startOf(timed, barAt(timed, last) + 1) + (first - startOf(timed, bar)) - origin));
  }

  /** Opens the field for a point's value, at the point, or at `at`. */
  function write(id: string, at?: { x: number; y: number }) {
    const { a, box, line, part, clip } = latest.current, p = points().find((x) => x.id === id);
    if (!p || part.act.pointValue(a.id, id) === undefined) return;
    if (!at) {
      const origin = clip ? clip.from - clip.into : 0;
      reveal(p.at);
      const r = box.current!.getBoundingClientRect(), [from, to] = line.view, beat = origin + p.at;
      const x = part.alongSong ? line.x(beat) : ((beat - from) * r.width) / (to - from);
      at = { x: r.left + Math.max(0, Math.min(r.width, x)), y: r.top + PAD + (1 - p.value) * (r.height - 2 * PAD) };
    }
    type({ id, ...at });
  }
  function closed() {
    leaving.current.forEach((leave) => leave());
    type(undefined);
    // Back to the lane, unless a press elsewhere took the keyboard.
    requestAnimationFrame(() => { const at = document.activeElement; if (at === document.body || at?.closest(".point-value")) latest.current.box.current?.focus({ preventScroll: true }); });
  }
  function keys(e: KeyboardEvent) {
    const name = keyName(e), arrow = /^([⌥⇧]?)([←→↑↓])$/.exec(name);
    const once = (does: () => unknown) => { if (!e.repeat && !stop.current) does(); };
    if (name === "⌘A") once(() => pick(seen().filter((p) => !latest.current.clip || p.at < latest.current.clip.every).map((p) => p.id)));
    else if (name === "⌘C" && picked().size) once(copy);
    else if (name === "⌘X" && picked().size) once(() => { if (copy()) remove([...picked()]); });
    else if (name === "⌘D" && picked().size) once(duplicate);
    else if (name === "⌘V" && board.points) once(() => paste(board.points!));
    else if (arrow) {
      const along = arrow[2] === "←" ? -1 : arrow[2] === "→" ? 1 : 0, up = arrow[2] === "↑" ? 1 : arrow[2] === "↓" ? -1 : 0;
      // A key that's held down doesn't ask again while a request has no answer.
      if (stop.current) return;
      if (arrow[1] === "⌥") { if (!(e.repeat && asking.current)) nudge(along, up); }
      else if (along) go(along as 1 | -1, arrow[1] === "⇧");
      else return;
    } else if (name === "⌫") { if (!stop.current && !e.repeat) remove([...picked()]); }
    else if (name === "↩" && picked().size === 1) write([...picked()][0]!);
    else if (name === "↩" && !picked().size) once(addHere);
    else if (name === "ESCAPE" && picked().size) pick([]);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  // What's dragged goes when the lane does, or shows another line.
  useEffect(() => () => { stop.current?.(); type(undefined); }, [key]);

  const chosen = points().filter((p) => picked().has(p.id));
  const then = (t: Point["then"], name: string): MenuItem => ({ name, ticked: chosen.every((p) => p.then === t), onPress: () => void land(undefined, () => latest.current.part.act.setThen(of, chosen.map((p) => p.id), t)) });
  const one = chosen.length === 1 ? chosen[0] : undefined;
  const items: MenuItem[] = [...(one ? [{ name: "Type a value…", keys: "↩", onPress: () => write(one.id, menu) }] : []), ...(a.steps ? [] : [then("line", "Straight to the next"), then("hold", "Hold until the next")]), { name: "Remove", keys: "⌫", onPress: () => remove(chosen.map((p) => p.id)) }];
  // What's selected, for a screen reader.
  const said = useSyncExternalStore(given.part.kept.watch, () => {
    const all = points().filter((p) => picked().has(p.id)), { part, clip } = latest.current;
    if (all.length !== 1) return all.length ? `${all.length} points selected` : "";
    const [p] = all, timed = part.alongSong || !clip ? part.song : ownBars(part.song, clip.of);
    return `${p!.text}, ${position(timed, (part.alongSong && clip ? clip.from - clip.into : 0) + p!.at)}, selected`;
  });
  const hint = useId();
  const typed = typing && points().find((p) => p.id === typing.id), value = typed && given.part.act.pointValue(a.id, typed.id);
  const panel = typing && typed && value !== undefined && <>
    <div key={`${typing.x} ${typing.y}`} ref={setAnchor} className="point-under" style={{ left: typing.x, top: typing.y }} />
    {anchor && <PanelUnder under={anchor} label="Point’s value" onClose={closed}>
      <div className="point-value">
        <Typed key={typed.id} label={a.name} shown value={value} as={typed.opens ?? typed.text} leaving={leaving} done={() => { type(undefined); box.current?.focus({ preventScroll: true }); }}
          read={(text) => given.part.act.readValue(a.id, text)} onSend={(to) => void land(undefined, () => latest.current.part.act.typeValue(of, typed.id, to))} />
      </div>
    </PanelUnder>}
  </>;
  return {
    draft, picked, boxed,
    on: { onPointerDown: press, onPointerMove: hover, onDoubleClick: twice, onContextMenu: context, onKeyDown: keys, "aria-describedby": said ? undefined : hint },
    menu: <>
      {menu && chosen.length > 0 && <ActionsAt at={menu} label="Point" items={items} onClose={() => open(undefined)} />}
      {panel}
      <span className="spoken" role="status">{said}</span>
      <span id={hint} hidden>Return adds a point at the playhead.</span>
    </>,
  };
}
