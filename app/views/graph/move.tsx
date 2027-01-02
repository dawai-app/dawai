// Moving devices by hand. A device is dragged by its name: to another place in its track's sound, into a Notes box or out of
// one, or to another track's name. Option with the arrows moves it in the sound. An LFO or envelope can be put anywhere in the
// graph, which only this window knows of. While a drag goes on nothing is sent, and dawai is asked once, at the drop.
import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { trackVars } from "../../look/index.ts";
import { follow } from "../drag.ts";
import { channels, type Act, type Channel, type Song } from "../model.ts";
import { placeOf, places, samePlace, type Place } from "./places.ts";
import "./move.css";

/** How far from where it started each LFO and envelope was put. */
export type Placed = Readonly<Record<string, { x: number; y: number }>>;

type Box = { left: number; top: number; width: number; height: number };
/** What's shown beside the pointer and on what's under it, and what letting go does. `line`: where it goes. `around`: an
 *  outline for a track that's drawn as several things, such as a column of Clips. `over`: one that's outlined as it is. */
export interface Aim { says?: string; cannot?: boolean; line?: Box; around?: Box; over?: Element; go?: () => void }
type Point = { x: number; y: number };
interface Held { name: string; colour?: number; x: number; y: number; aim: Aim }
/** What's carried. `aim` is asked wherever the pointer comes, and gives nothing back once what's carried is gone. `begin`:
 *  it's a drag now, no click. */
export interface Carried { name: string; colour?: number; aim: (pointer: Point) => Aim | undefined; begin?: () => void }

const EDGE = 36, STEP = 14; // near an edge of what scrolls, it goes on
/** Takes what scrolls under the pointer on, if the pointer is near its edge. Says whether anything moved. */
export function scrollAt(pointer: Point) {
  let moved = false;
  for (let e = document.elementFromPoint(pointer.x, pointer.y) as HTMLElement | null; e; e = e.parentElement) {
    if (!/auto|scroll/.test(getComputedStyle(e).overflow)) continue;
    const r = e.getBoundingClientRect(), left = e.scrollLeft, top = e.scrollTop;
    e.scrollLeft += pointer.x > r.right - EDGE ? STEP : pointer.x < r.left + EDGE ? -STEP : 0;
    e.scrollTop += pointer.y > r.bottom - EDGE ? STEP : pointer.y < r.top + EDGE ? -STEP : 0;
    moved ||= left !== e.scrollLeft || top !== e.scrollTop;
  }
  return moved;
}

/** `onMoved`: it's on another track now. `place`: puts an LFO or envelope that far from where it stands. */
export interface Moves {
  song: Song;
  /** The graph of one track. Without it, the cards of them all. */
  track?: Channel;
  act: Act;
  onMoved: (to: string, box: string) => void;
  place?: (box: string, by: { x: number; y: number }) => void;
  /** Which racks are open. */
  open?: (rack: string) => boolean;
}

/** A drag from a press until it's let go: the name and a few words by the pointer, a line or an outline where it goes, and
 *  what scrolls goes on near its edges. Devices and the browser's rows are dragged by this one. `pressed` is for every
 *  press on what's dragged from, also one that carries nothing, `onClickCapture` goes there too, and `drawn` anywhere. */
export function useCarry() {
  const [held, hold] = useState<Held>(), dragged = useRef(false), stop = useRef<() => void>(undefined);
  useEffect(() => () => stop.current?.(), []);
  const pressed = () => { dragged.current = false; };
  const carry = (e: PointerEvent, { name, colour, aim: at, begin }: Carried) => {
    const pointer = { x: e.clientX, y: e.clientY };
    let aim: Aim = {}, frame = 0, begun = false;
    const clear = () => aim.over?.removeAttribute("data-moving-over");
    const look = () => {
      clear();
      const found = at(pointer);
      if (!found) return stop.current?.(); // someone else removed it
      aim = found;
      aim.over?.setAttribute("data-moving-over", aim.cannot ? "cannot" : "can");
      hold({ name, colour, ...pointer, aim });
    };
    const scroll = () => {
      if (scrollAt(pointer)) look();
      frame = requestAnimationFrame(scroll);
    };
    stop.current = follow(e, {
      move: (m) => {
        pointer.x = m.clientX; pointer.y = m.clientY;
        if (!begun) { begun = true; begin?.(); }
        frame ||= requestAnimationFrame(scroll);
        look();
      },
      over: (how) => {
        cancelAnimationFrame(frame);
        clear();
        dragged.current = how !== "click";
        hold(undefined);
        if (how === "done") aim.go?.();
      },
    });
  };
  // A drag that ends on what it began on is no press of it.
  const onClickCapture = (e: MouseEvent) => {
    if (!dragged.current || e.detail === 0) return;
    dragged.current = false;
    e.preventDefault();
    e.stopPropagation();
  };
  const around = held?.aim.around;
  const drawn: ReactNode = held && createPortal(<>
    {around && <i className={"move-around" + (held.aim.cannot ? " cannot" : "")} style={around} aria-hidden />}
    {held.aim.line && <i className="move-line" style={held.aim.line} aria-hidden />}
    <div className={"move-ghost" + (held.aim.cannot ? " cannot" : "")} role="status" style={{ ...(held.colour !== undefined && trackVars(held.colour)), left: Math.min(held.x + 12, innerWidth - 290), top: Math.min(held.y + 14, innerHeight - 64) }}>
      <b>{held.name}</b>{held.aim.says && <span>{held.aim.says}</span>}
    </div>
  </>, document.body);
  return { drawn, carry, pressed, onClickCapture };
}

/** The handlers go on what holds the devices. `drawn` goes anywhere. */
export function useMoves(within: RefObject<HTMLElement | null>, moves: Moves) {
  const { drawn, carry, pressed, onClickCapture } = useCarry(), latest = useRef(moves);
  latest.current = moves;
  /** The track a device or a control is on. */
  const trackOf = (id: string) => {
    const { song, track } = latest.current;
    return (track ? [track] : channels(song)).find((t) => t.nodes.some((n) => n.id === id) || t.controls.some((k) => k.id === id));
  };
  // The keyboard goes along with what it moved.
  const keep = useRef<string>(undefined);
  useEffect(() => {
    const id = keep.current;
    if (id === undefined || (document.activeElement && document.activeElement !== document.body && !within.current?.contains(document.activeElement))) return;
    within.current?.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(id)}"] .node > [data-item]`)?.focus();
  }, [moves.song]);
  /** The device whose name this is, and whether it's only placed: it's moved by no sound. */
  const nameAt = (at: EventTarget) => {
    const name = (at as Element).closest?.(".node > [data-item]"), box = name?.closest<HTMLElement>("[data-box-id]");
    if (!name || !box || !within.current?.contains(box)) return undefined;
    const id = box.dataset.boxId!, track = trackOf(id);
    return track && { id, box, placed: !track.nodes.some((n) => n.id === id) };
  };
  const move = async (id: string, to: Place) => {
    const { act, onMoved } = latest.current, track = trackOf(id);
    if (!track || samePlace(placeOf(track, id), to)) return;
    if (await act.moveBox!(id, to) && to.on !== track.id && !track.nodes.some((n) => n.id === to.on)) onMoved(to.on, id);
  };
  const onPointerDown = (e: PointerEvent) => {
    keep.current = undefined; // the pointer has it now
    pressed();
    if (e.button !== 0 || e.ctrlKey || e.shiftKey) return;
    const at = nameAt(e.target);
    if (!at || (at.placed ? !latest.current.place : !latest.current.act.moveBox)) return;
    const start = { x: e.clientX, y: e.clientY }, first = trackOf(at.id)!;
    const node = [...first.nodes, ...first.controls].find((n) => n.id === at.id)!;
    carry(e, {
      name: node.name, colour: first.colour,
      aim: (pointer) => {
        const { song } = latest.current, track = trackOf(at.id);
        if (!track) return undefined;
        if (!at.placed) {
          const is = latest.current.act.boxIs?.(at.id)?.is;
          return aimAt(within.current!, song, track, at.id, pointer, move, latest.current.open, song.modules?.some((m) => m.id === is && m.once));
        }
        const by = { x: pointer.x - start.x, y: pointer.y - start.y };
        return { go: () => latest.current.place!(at.id, by) };
      },
    });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const by = ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as Record<string, number>)[e.key];
    if (!by || !e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
    const at = nameAt(e.target);
    if (!at || at.placed || !latest.current.act.moveBox) return;
    e.preventDefault();
    e.stopPropagation();
    const track = trackOf(at.id)!, all = places(track, at.id, latest.current.open), now = all.findIndex((p) => samePlace(p, placeOf(track, at.id))), to = now < 0 ? undefined : all[now + by];
    if (!to || e.repeat) return;
    keep.current = at.id;
    void move(at.id, to);
  };
  return { drawn, on: { onPointerDownCapture: onPointerDown, onClickCapture, onKeyDownCapture: onKeyDown } };
}

/** The track that what's under the pointer stands for: its name, row, column, line or card. */
export function trackAt(under: Element) {
  const at = under.closest("[data-drop-track], [data-track-name], .song-card");
  const id = at?.getAttribute("data-drop-track") ?? at?.getAttribute("data-track-name") ?? at?.getAttribute("data-track");
  return id ? { at: at!, id } : undefined;
}

/** The place in a graph that's nearest the pointer, the line that shows it, and the Notes box's ground it's on. */
export function nearestPlace(within: HTMLElement, track: Channel, id: string, pointer: Point, column = false, open?: (rack: string) => boolean, outside = false) {
  const box = (of: string) => within.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(of)}"][data-part="chain"] > .node, [data-box][data-box-id="${CSS.escape(of)}"] > .node`)?.getBoundingClientRect();
  const all = places(track, id, open), ground = outside ? undefined : [...within.querySelectorAll<HTMLElement>("[data-ground]")].find((g) => { const r = g.getBoundingClientRect(); return pointer.x > r.left && pointer.x < r.right && pointer.y > r.top && pointer.y < r.bottom; });
  const here = all.filter((p) => (ground ? p.on === ground.dataset.ground : p.on === track.id));
  // Where each place's line would stand: before what comes there, or else after all that's before it.
  const lines = here.flatMap((p) => {
    const row = track.nodes.filter((n) => n.id !== id && n.inside !== id && !n.loose && (p.on === track.id ? !n.inside : n.inside === p.on));
    const late = (n: { id: string }) => track.late !== undefined && track.nodes.findIndex((x) => x.id === n.id) >= track.late;
    // Just outside a rack, the line stands outside its frame.
    const top = track.nodes.filter((n) => n.id !== id && !n.loose && !n.inside), at = top.findIndex((n) => n.id === p.before);
    const frame = (rack?: string) => (rack === undefined ? undefined : within.querySelector(`[data-rack][data-box-id="${CSS.escape(rack)}"]`)?.getBoundingClientRect());
    const first = at >= 0 && top[at - 1]?.rack !== top[at]!.rack ? frame(top[at]!.rack) : undefined;
    const next = p.before === undefined ? undefined : (first ?? box(p.before));
    if (next) return [{ p, x: column ? next.left : next.left - 8, y: column ? next.top - 3 : next.top, width: next.width, height: next.height }];
    // A card shows only what's on the track's own line, so a place before anything else there can't be pointed at.
    if (p.before !== undefined) return [];
    // Last: after the last device there, which for a Notes box is after all that's in it. With none, by the level or the box.
    const last = row.filter((n) => p.on !== track.id || late(n) === !!p.late).at(-1), mixer = within.querySelector("[data-mixer]")?.getBoundingClientRect();
    const round = p.on === track.id ? frame(last?.rack) : undefined;
    const after = round ?? (last ? (last.holds ? (within.querySelector(`[data-ground="${CSS.escape(last.id)}"]`)?.getBoundingClientRect() ?? box(last.id)) : box(last.id)) : p.on === track.id ? undefined : box(p.on));
    if (after) return [{ p, x: column ? after.left : after.right + 8, y: column ? after.bottom + 3 : after.top, width: after.width, height: Math.min(after.height, 60) }];
    return mixer ? [{ p, x: p.late ? mixer.right + 8 : mixer.left - 8, y: mixer.top, width: 0, height: Math.min(mixer.height, 60) }] : [];
  });
  if (!lines.length) return undefined;
  // In a row, how far along counts most, and in a column how far down. A pointer level with a line is no further from it.
  const far = (l: (typeof lines)[number]) => (column ? Math.abs(l.y - pointer.y) : Math.hypot(l.x - pointer.x, Math.max(0, l.y - pointer.y, pointer.y - l.y - l.height) / 3));
  const nearest = lines.reduce((a, b) => (far(b) < far(a) ? b : a));
  return { place: nearest.p, ground, line: column ? { left: nearest.x, top: nearest.y - 1.5, width: nearest.width, height: 3 } : { left: nearest.x - 1.5, top: nearest.y - 3, width: 3, height: nearest.height + 6 } };
}

/** Why an effect such as Echo can't go in a Notes box, in the words its menu has too. */
export const notInNotes = (name: string) => `${name} works on the whole track, so not in a Notes box.`;

/** What's under the pointer: a track's name, or a place among the devices. */
function aimAt(within: HTMLElement, song: Song, track: Channel, id: string, pointer: Point, move: (id: string, to: Place) => void, open?: (rack: string) => boolean, once?: boolean): Aim {
  const under = document.elementFromPoint(pointer.x, pointer.y);
  if (!under) return {};
  const moved = track.nodes.find((n) => n.id === id)!;
  const found = trackAt(under), named = found?.at;
  const other = found?.id === track.id ? undefined : channels(song).find((t) => t.id === found?.id);
  if (other) {
    if (other.id === "main" && (!moved.takes || moved.holds)) return { says: "Only effects can go on Master", cannot: true, over: named! };
    if (!moved.takes && !moved.holds) return { says: "Only effects and whole Notes boxes can move to another track", cannot: true, over: named! };
    return { says: `To ${other.name}`, over: named!, go: () => move(id, { on: other.id }) };
  }
  if (!within.contains(under)) return {};
  // Among the cards of them all, only its own card has places for it. A card further along has them in a column.
  const card = under.closest(".song-card");
  if (card && card.getAttribute("data-track") !== track.id) return {};
  if (!card && within.matches(".song-cards")) return {};
  const nearest = nearestPlace(within, track, id, pointer, !!card?.matches(".hub"), open);
  if (!nearest) return {};
  if (nearest.place.on !== track.id && once) return { says: notInNotes(moved.name), cannot: true, over: nearest.ground };
  return {
    says: `Stays on ${track.name}`, over: nearest.ground, go: () => move(id, nearest.place),
    ...(!samePlace(nearest.place, placeOf(track, id)) && { line: nearest.line }),
  };
}
