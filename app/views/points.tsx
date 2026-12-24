// Pressing and dragging the points of a line of automation: selecting, adding, moving and removing them.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer, as in the note editor.
import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { ActionsAt, keyName, type MenuItem } from "../look/index.ts";
import { TICKS_PER_QUARTER, TimeMap } from "../time/map.ts";
import { PAD, inLoop, partner, room, under, type Repeats } from "./automation.ts";
import { follow } from "./drag.ts";
import { stepOf } from "./grid.tsx";
import { clipBars } from "./kept.ts";
import type { Automates, Clip, LineOf, Point, Song } from "./model.ts";
import type { TabPart } from "./slot.ts";
import { near, snapTo } from "./snap.ts";
import { Zooming, type Stretch } from "./timeline.ts";

const STILL = 6; // pixels. Moved less than this to the side, a point keeps its time
const TICK = 1 / TICKS_PER_QUARTER;
const NEW = "?new";

/** What's shown in place of the song's points until dawai has answered. */
export interface Draft { moved: ReadonlyMap<string, { at: number; value: number }>; added?: Point }

export function drafted(points: readonly Point[], draft: Draft | undefined): readonly Point[] {
  if (!draft) return points;
  const all = points.map((p) => (draft.moved.has(p.id) ? { ...p, ...draft.moved.get(p.id)! } : p));
  if (draft.added) all.push(draft.added);
  return all.sort((a, b) => a.at - b.at);
}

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
  latest.current = given;
  const { a, clip } = given, key = `${a.id} ${clip?.id ?? ""}`, of: LineOf = { id: a.id, ...(clip && { clip: clip.id }) };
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
  /** Asks for something. It's an edit, so the view stops following the playhead. The draft stays until the answer. */
  const land = async (shown: Draft | undefined, what: () => unknown) => {
    const { line, part, onEdit } = latest.current, { kept } = part;
    onEdit();
    if (line instanceof Zooming) line.following = false;
    kept.set(`draft ${key}`, shown);
    try { await what(); } finally { if (kept.get(`draft ${key}`, undefined) === shown) kept.set(`draft ${key}`, undefined); }
  };

  /** Where the pointer is, in the lane and along what's drawn. */
  const where = (m: { clientX: number; clientY: number }) => {
    const { box, line, part } = latest.current, r = box.current!.getBoundingClientRect(), [from, to] = line.view;
    const x = m.clientX - r.left, y = m.clientY - r.top, wide = r.width / (to - from);
    // In an open track it's the song's timeline, which the ruler measures. Below Clips and Sound the lane is its own width.
    const at = (beat: number) => (part.openTrack ? line.x(beat) : (beat - from) * wide), beat = part.openTrack ? line.beatAt(x) : from + x / wide;
    return { x, y, h: r.height, at, beat, per: part.openTrack ? line.beat : wide };
  };
  const hitAt = (m: { clientX: number; clientY: number }) => {
    const w = where(m);
    return under(points(), w, w.at, w.h, w.beat, latest.current.clip);
  };
  const heightAt = (y: number, h: number) => Math.max(0, Math.min(1, 1 - (y - PAD) / (h - 2 * PAD)));
  const rounded = (value: number) => latest.current.part.act.heightAt(latest.current.a.id, value).value;
  /** The Grid's line nearest a beat of what's drawn, or with `free`, where it is. */
  const snapped = (beat: number, per: number, free: boolean) => {
    const { part, clip } = latest.current;
    return snapTo(part.openTrack || !clip ? part.song : ownBars(part.song, clip.of), beat, free ? 0 : stepOf(part.grid, per));
  };
  /** The one that's put at `at` lands on another, at another height. */
  const jumps = (at: number, value: number | undefined, not: string) => points().some((p) => p.id !== not && Math.abs(p.at - at) < TICK / 2 && (value === undefined || Math.abs(p.value - value) > 1e-6));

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
      const w = where(m), on = near(snapped(w.beat, w.per, m.metaKey) - origin), at = Math.max(0, clip ? Math.min(on, near(clip.every - TICK)) : on);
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

  function press(e: Press<HTMLElement>) {
    if (e.button || e.ctrlKey || stop.current) return; // with Control it's a right-click on a Mac
    e.currentTarget.focus({ preventScroll: true });
    const hit = hitAt(e), was = picked();
    presses.current = [presses.current[1], hit?.id];
    if (!hit) {
      if (was.size) pick([]); else if (!e.shiftKey) add(e);
      return;
    }
    const { shiftKey } = e, id = hit.id, had = was.has(id), other = partner(points(), id);
    // The upright of a jump takes hold of both ends.
    const taken = hit.upright ? [id, other!.id] : had ? [...was] : shiftKey ? [...was, id] : [id];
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
      if (how === "click") return had && !hit.upright ? pick(shiftKey ? [...was].filter((x) => x !== id) : [id]) : undefined;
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
  function keys(e: KeyboardEvent) {
    const name = keyName(e);
    if (name === "⌫") { if (!stop.current && !e.repeat) remove([...picked()]); }
    else if (name === "ESCAPE" && picked().size) pick([]);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  // What's dragged goes when the lane does, or shows another line.
  useEffect(() => () => stop.current?.(), [key]);

  const chosen = points().filter((p) => picked().has(p.id));
  const then = (t: Point["then"], name: string): MenuItem => ({ name, ticked: chosen.every((p) => p.then === t), onPress: () => void land(undefined, () => latest.current.part.act.setThen(of, chosen.map((p) => p.id), t)) });
  const items: MenuItem[] = [...(a.steps ? [] : [then("line", "Straight to the next"), then("hold", "Hold until the next")]), { name: "Delete", keys: "⌫", onPress: () => remove(chosen.map((p) => p.id)) }];
  return {
    draft, picked,
    on: { onPointerDown: press, onPointerMove: hover, onDoubleClick: twice, onContextMenu: context, onKeyDown: keys },
    menu: menu && chosen.length ? <ActionsAt at={menu} label="Point" items={items} onClose={() => open(undefined)} /> : null,
  };
}
