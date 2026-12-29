// A patch: boxes, frames that hold boxes, and the cables between them. It keeps only what's about looking: the zoom, and
// a drag until it's let go. Places are in pixels at 100 %. Everything else belongs to whoever shows it.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { FRAME, layOut, type Place, type Size } from "../places.ts";
import { Button, keyName } from "./basic.tsx";
import { PickIn } from "./dials.tsx";
import { Grips, type BoardCable } from "./grips.tsx";
import { Refusal } from "./lists.tsx";
import { Box, Cable, failed, cableMiddle, cablePath, cableRoute, type BoxProps, type Point } from "./music.tsx";
import { useWire, type Connect } from "./wire.tsx";

export interface BoardBox extends Omit<BoxProps, "selected" | "onPress" | "onOpen"> {
  id: string;
  x?: number; // with none, it's laid out by itself
  y?: number;
  in?: string; // the frame it's in
  frame?: string; // it holds boxes. This is what it says while it's empty
  gives?: "sound" | "control"; // what a cable dragged from its edge carries. With none, it can't be dragged from
  refuses?: (frame: string | undefined) => string | undefined; // why it can't go in there, or out of where it is
}
export interface Move { id: string; x: number; y: number; in?: string }
type Area = Place & Size;
interface Drag { ids: string[]; dx: number; dy: number; home?: string; over?: string } // `home`: the frame it started in. `over`: the one it's over now

const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5], EDGE = 20, SMALL = 28, LINE = 16; // a box with only its name; how far down it its sound goes in
const limit = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));
const overlaps = (a: Area, b: Area) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const holds = (r: Area, p: Point) => p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h;
const between = (a: Point, b: Point): Area => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) });

/** Without `onMove`, boxes stay where they are. Without `connect`, nothing can be dragged from their edges. */
export function Board({ label, boxes, cables, selected, cable, tools, connect, onSelect, onCable, onOpen, onMove }: {
  label: string; // "Bass’s sound"
  boxes: BoardBox[];
  cables: BoardCable[];
  selected: string[];
  cable?: string; // the one that's selected
  tools?: ReactNode; // left of the zoom, such as "Add" and "Tidy"
  connect?: Connect;
  onSelect: (ids: string[]) => void;
  onCable?: (id: string | undefined, at?: HTMLElement) => void; // `at`: put a panel under this
  onOpen?: (id: string) => void;
  onMove?: (moves: Move[]) => void; // once, when it's let go: one step to undo
}) {
  const view = useRef<HTMLDivElement>(null), inner = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(1), [sizes, setSizes] = useState(new Map<string, Size & { name: number }>()), [, again] = useState(0);
  const [drag, setDrag] = useState<Drag>(), [band, setBand] = useState<Area>();
  const [refused, refuse] = useState<{ id: string; text: string }>(), [hover, point] = useState<string>();
  const scale = Math.max(1, zoom), shrink = Math.min(1, zoom), small = shrink < 1; // under 100 %, boxes come closer but letters don't shrink
  const byId = new Map(boxes.map((b) => [b.id, b]));

  /* ---- Where everything is ---- */

  useLayoutEffect(() => {
    if (small) return; // it's their size at 100 % that counts
    const measure = () => setSizes((was) => {
      const next = new Map([...inner.current!.querySelectorAll<HTMLElement>("[data-place]:not([data-frame])")].map((e) => {
        const id = e.dataset.place!, name = e.querySelector("b"); // none while it's being renamed: then it keeps its size, so nothing moves
        return [id, (!name && was.get(id)) || { w: e.offsetWidth, h: e.offsetHeight, name: name?.offsetWidth ?? 60 }];
      }));
      return next.size === was.size && [...next].every(([id, s]) => was.get(id)?.w === s.w && was.get(id)?.h === s.h) ? was : next;
    });
    measure();
    const watch = new ResizeObserver(measure);
    inner.current!.querySelectorAll("[data-place]").forEach((e) => watch.observe(e));
    return () => watch.disconnect();
  }, [boxes, small]);
  useLayoutEffect(() => again((n) => n + 1), [sizes, small]); // the knobs are there now, for cables to end at

  const full = (id: string) => sizes.get(id) ?? { w: 110, h: 32, name: 60 };
  const laid = useMemo(() => (boxes.some((b) => b.x === undefined) ? layOut(boxes, cables, full) : undefined), [boxes, cables, sizes]);
  const place = (b: BoardBox): Place => (b.x === undefined || b.y === undefined ? laid!.get(b.id)! : { x: b.x, y: b.y });

  // On the screen, before anything that's being dragged has moved. So a frame doesn't grow after what leaves it.
  const areas = (k: number) => {
    const rest = new Map<string, Area>(), small = k < 1;
    for (const b of boxes) {
      const at = place(b), s = full(b.id);
      if (b.frame === undefined) rest.set(b.id, { x: at.x * k, y: at.y * k, w: small ? Math.max(44, s.w * k) : s.w, h: small ? (b.bad || failed(b.state) ? SMALL + 16 : SMALL) : s.h });
    }
    // Closer together, a name may use the room beside its box, up to the next one.
    if (small) for (const b of boxes) {
      const r = rest.get(b.id);
      if (r) r.w = Math.max(r.w, Math.min(full(b.id).name + 17, ...[...rest.values()].filter((o) => o.x > r.x && o.y < r.y + r.h && r.y < o.y + o.h).map((o) => o.x - r.x - 10)));
    }
    for (const b of boxes) {
      if (b.frame === undefined) continue;
      const mine = boxes.filter((o) => o.in === b.id && rest.has(o.id)).map((o) => rest.get(o.id)!), at = place(b);
      const x = Math.min(...mine.map((r) => r.x)) - FRAME.side, y = Math.min(...mine.map((r) => r.y)) - FRAME.head;
      rest.set(b.id, mine.length ? { x, y, w: Math.max(...mine.map((r) => r.x + r.w)) + FRAME.side - x, h: Math.max(...mine.map((r) => r.y + r.h)) + FRAME.side - y } : { x: at.x * k, y: at.y * k, ...FRAME.empty });
    }
    return rest;
  };
  const rest = areas(shrink), lower = new Map<string, number>(); // how far down something is shown from where it is
  // Names and frames' edges don't shrink, so what only now comes to lie over something else moves down.
  if (small) {
    const whole = areas(1), done: string[] = [];
    for (const { id } of boxes.filter((b) => b.in === undefined).sort((a, b) => rest.get(a.id)!.y - rest.get(b.id)!.y)) {
      const r = rest.get(id)!, was = r.y;
      for (let on: string | undefined; (on = done.find((o) => overlaps(rest.get(o)!, r) && !overlaps(whole.get(o)!, whole.get(id)!))); ) r.y = rest.get(on)!.y + rest.get(on)!.h + 8;
      for (const b of boxes) if (b.in === id) rest.get(b.id)!.y += r.y - was;
      for (const b of boxes) if (b.id === id || b.in === id) lower.set(b.id, (r.y - was) / shrink);
      done.push(id);
    }
  }
  // Something further left or up than everything makes room there. The room stays, so nothing jumps when it goes again.
  const far = useRef({ x: 0, y: 0 }), all = [...rest.values()];
  far.current = { x: Math.min(far.current.x, ...all.map((r) => r.x / shrink)), y: Math.min(far.current.y, ...all.map((r) => r.y / shrink)) };
  const left = far.current.x * shrink, top = far.current.y * shrink;
  const wide = Math.max(0, ...all.map((r) => r.x + r.w)) - left + EDGE * 2, high = Math.max(0, ...all.map((r) => r.y + r.h)) - top + EDGE * 2;
  const moving = new Set(drag && (drag.dx || drag.dy) ? drag.ids : []);
  const rect = (id: string): Area => { const r = rest.get(id)!, on = moving.has(id); return { ...r, x: r.x - left + EDGE + (on ? drag!.dx * shrink : 0), y: r.y - top + EDGE + (on ? drag!.dy * shrink : 0) }; };

  /** Where sound leaves a frame: level with the box inside that it comes from. */
  const leaves = (frame: string) => { const c = cables.find((k) => k.to === frame && byId.get(k.from)?.in === frame); return c ? rect(c.from).y + LINE : rect(frame).y + LINE; };
  const knobAt = (id: string, setting: string | undefined) => {
    const knob = small || !setting ? null : inner.current?.querySelector<HTMLElement>(`[data-place="${CSS.escape(id)}"] [role=slider][aria-label="${CSS.escape(setting)}"]`);
    if (!knob) return rect(id).w * 0.4;
    let x = knob.offsetWidth / 2;
    for (let e: HTMLElement | null = knob; e && e.dataset.place === undefined; e = e.offsetParent as HTMLElement | null) x += e.offsetLeft;
    return x;
  };
  const ends = (c: Pick<BoardCable, "kind" | "from" | "to" | "setting">): [Point, Point] | undefined => {
    const from = byId.get(c.from), to = byId.get(c.to);
    if (!from || !to) return;
    const a = rect(c.from), b = rect(c.to);
    if (c.kind === "sound") return [{ x: a.x + a.w, y: from.frame !== undefined ? leaves(c.from) : a.y + LINE }, from.in === c.to ? { x: b.x + b.w, y: leaves(c.to) } : { x: b.x, y: b.y + LINE }];
    const up = a.y > b.y + b.h / 2;
    return [{ x: a.x + a.w / 2, y: up ? a.y : a.y + a.h }, { x: b.x + knobAt(c.to, c.setting), y: up ? b.y + b.h : b.y }];
  };

  const coming = (c: BoardCable) => !!(byId.get(c.from)?.coming || byId.get(c.to)?.coming);
  /** Sound that goes on past a box that isn't there yet goes round it, so both can be seen. */
  const round = (c: BoardCable, [a, b]: [Point, Point]): Point[] | undefined => {
    if (c.kind !== "sound" || coming(c)) return;
    const past = boxes.filter((o) => o.coming && o.frame === undefined).map((o) => rect(o.id)).filter((r) => r.x > a.x && r.x + r.w < b.x && r.y < a.y && r.y + r.h > a.y).sort((p, q) => p.x - q.x);
    if (!past.length) return;
    const last = past.at(-1)!, over = Math.min(...past.map((r) => r.y)) - 9, on = last.x + last.w + Math.min(22, (b.x - last.x - last.w) / 2);
    return [{ x: past[0]!.x - Math.min(22, (past[0]!.x - a.x) / 2), y: a.y }, { x: past[0]!.x - Math.min(22, (past[0]!.x - a.x) / 2), y: over }, { x: on, y: over }, { x: on, y: b.y }];
  };

  /* ---- Moving and selecting with the mouse ---- */

  const spot = (e: { clientX: number; clientY: number }): Point => { const r = inner.current!.getBoundingClientRect(); return { x: (e.clientX - r.left) / scale, y: (e.clientY - r.top) / scale }; };
  const withInside = (ids: string[]) => [...new Set(ids.flatMap((id) => [id, ...boxes.filter((b) => b.in === id).map((b) => b.id)]))].filter((id) => byId.has(id));
  const drop = (d: NonNullable<typeof drag>, into: boolean) => {
    setDrag(undefined);
    if (!d.dx && !d.dy) return;
    const moves: Move[] = [];
    for (const id of d.ids) {
      const b = byId.get(id);
      if (!b) continue; // someone removed it meanwhile
      const stays = !into || b.frame !== undefined || (b.in !== undefined && d.ids.includes(b.in)), to = stays || d.over === d.home ? b.in : d.over, why = to === b.in ? undefined : b.refuses?.(to);
      if (why) return refuse({ id, text: why }); // all of them go back
      const p = place(b), rides = to !== undefined && !d.ids.includes(to) ? lower.get(to) ?? 0 : 0; // that frame is shown lower too, with all that's in it
      moves.push({ id, x: Math.round(p.x + d.dx), y: Math.round(p.y + (lower.get(id) ?? 0) - rides + d.dy), in: to });
    }
    refuse(undefined);
    onMove?.(moves);
  };
  const latest = useRef({ drop, boxes, rect });
  latest.current = { drop, boxes, rect };

  const leave = useRef<() => void>(undefined), dragged = useRef(false), shift = useRef(false), used = useRef<string>(undefined);
  const wires = useWire({ view, inner, there: (id) => byId.has(id), spot, connect: connect && { ...connect, can: (from, to) => !byId.get(to.id)?.coming && connect.can(from, to) }, onPress: (id) => pressed(id) }), { wire } = wires;
  function press(e: PointerEvent<HTMLElement>) {
    const target = e.target as HTMLElement, edge = target.closest("[data-out]")?.closest<HTMLElement>("[data-place]")?.dataset.place;
    if (edge !== undefined) return void (e.button === 0 && wires.start(e, edge));
    const id = target.closest(".node > [data-item]")?.closest<HTMLElement>("[data-place]")?.dataset.place;
    if (e.button !== 0 || (!id && target.closest("button, input, [role=slider], .node, .refusal, .popover, [data-cable]"))) return;
    if (id && !e.shiftKey && !selected.includes(id)) onSelect([id]);
    const from = spot(e), ids = id ? withInside(selected.includes(id) ? selected : [id]) : [], pointer = e.pointerId;
    let last: Drag | undefined;
    const move = (m: globalThis.PointerEvent) => {
      const at = spot(m);
      if (m.pointerId === pointer && m.type === "pointermove" && !(m.buttons & 1)) return end(); // it was let go where that couldn't be seen
      if (m.pointerId !== pointer || (id && !onMove) || (!dragged.current && Math.hypot(at.x - from.x, at.y - from.y) * scale < 4)) return;
      dragged.current = true;
      if (!id) return setBand(between(from, at));
      const over = latest.current.boxes.find((b) => b.frame !== undefined && !ids.includes(b.id) && holds(latest.current.rect(b.id), at));
      setDrag((last = { ids, dx: (at.x - from.x) / shrink, dy: (at.y - from.y) / shrink, home: byId.get(id)?.in, over: over?.id }));
    };
    const end = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", end);
      removeEventListener("keydown", escape, true);
      leave.current = undefined;
      setDrag(undefined);
      setBand(undefined);
      setTimeout(() => (dragged.current = false)); // after the click that letting go makes, which isn't a press
    };
    const up = (u: globalThis.PointerEvent) => {
      if (u.pointerId !== pointer) return;
      move(u); // it may be further than where it was last seen
      const { boxes: now, rect: at } = latest.current;
      end();
      if (id) return last && latest.current.drop(last, true);
      const caught = dragged.current ? now.filter((b) => b.frame === undefined && overlaps(at(b.id), between(from, spot(u)))).map((b) => b.id) : [];
      onSelect(u.shiftKey ? [...new Set([...selected, ...caught])] : caught);
      onCable?.(undefined);
      buttonOf(caught[0] ?? stop())?.focus({ preventScroll: true }); // so the keys work on them
    };
    const escape = (k: globalThis.KeyboardEvent) => {
      if (k.key !== "Escape") return;
      k.preventDefault();
      k.stopPropagation();
      end();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", end);
    addEventListener("keydown", escape, true);
    leave.current = end;
  }
  useEffect(() => () => leave.current?.(), []);
  useEffect(() => { // someone removed what's being dragged
    if (drag && !drag.ids.some((id) => byId.has(id))) leave.current ? leave.current() : setDrag(undefined);
  }, [boxes]);
  const pressed = (id: string) => {
    if (dragged.current) return;
    onSelect(!shift.current ? [id] : selected.includes(id) ? selected.filter((o) => o !== id) : [...selected, id]);
  };

  /* ---- Keys ---- */

  const buttonOf = (id: string) => inner.current?.querySelector<HTMLElement>(`[data-place="${CSS.escape(id)}"] .node > [data-item]`);
  /** The next box that way: along a cable if there's one, else the nearest. */
  const next = (id: string, key: string): string | undefined => {
    const b = byId.get(id)!, home = rect(id), isFrame = (o?: string) => o !== undefined && byId.get(o)?.frame !== undefined;
    const last = (frame: string) => cables.find((c) => c.kind === "sound" && c.to === frame && byId.get(c.from)?.in === frame)?.from;
    const along = ({
      ArrowRight: () => { const to = cables.find((c) => c.kind === "sound" && c.from === id)?.to; return to && to === b.in ? cables.find((c) => c.kind === "sound" && c.from === to)?.to : to; },
      ArrowLeft: () => { const from = cables.find((c) => c.kind === "sound" && c.to === id && byId.get(c.from)?.in !== id)?.from; return isFrame(from) ? last(from!) ?? from : from; },
      ArrowDown: () => (isFrame(id) ? boxes.filter((o) => o.in === id).sort((p, q) => rect(p.id).y - rect(q.id).y || rect(p.id).x - rect(q.id).x)[0]?.id : cables.find((c) => c.kind !== "sound" && c.to === id && rect(c.from).y > home.y)?.from),
      ArrowUp: () => cables.find((c) => c.kind !== "sound" && c.from === id && rect(c.to).y < home.y)?.to,
    } as Record<string, () => string | undefined>)[key]?.();
    if (along && byId.has(along)) return along;
    const across = key === "ArrowLeft" || key === "ArrowRight", way = key === "ArrowRight" || key === "ArrowDown" ? 1 : -1;
    const inside = b.in !== undefined && key === "ArrowUp"; // from the top of a frame, up is the frame itself
    const near = boxes.filter((o) => o.id !== id && o.in !== id && (!inside || o.in === b.in)).map((o) => { const r = rect(o.id), x = r.x - home.x, y = r.y - home.y; return { id: o.id, on: (across ? x : y) * way, off: Math.abs(across ? y : x) }; })
      .filter((o) => o.on > 4 && o.off < o.on * 2 + 40).sort((p, q) => p.on + p.off * 2 - q.on - q.off * 2);
    return near[0]?.id ?? (inside ? b.in : undefined);
  };

  const nudged = useRef(false);
  function keyDown(e: KeyboardEvent<HTMLElement>) {
    const target = e.target as HTMLElement, id = target.matches(".node > [data-item]") ? target.closest<HTMLElement>("[data-place]")?.dataset.place : undefined;
    const plain = !e.metaKey && !e.ctrlKey && !e.altKey, arrow = e.key.startsWith("Arrow");
    if (e.key === "Escape" && nudged.current) {
      e.preventDefault(); // nothing round it takes it too
      nudged.current = false;
      setDrag(undefined);
    } else if (target.closest("input, textarea, select, .popover")) return;
    else if (plain && ["+", "=", "-", "−"].includes(e.key)) step(e.key === "+" || e.key === "=" ? 1 : -1);
    else if (plain && e.key.toLowerCase() === "f") fit();
    else if (keyName(e) === "⌘A") onSelect(boxes.filter((b) => b.in === undefined).map((b) => b.id));
    else if (id && arrow && e.altKey && onMove) {
      nudged.current = true;
      const [x, y] = { ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[e.key] as [number, number];
      setDrag((was) => ({ ids: withInside(selected.includes(id) ? selected : [id]), dx: (was?.dx ?? 0) + x, dy: (was?.dy ?? 0) + y }));
    } else if (id && arrow && plain) {
      const to = next(id, e.key);
      if (!to) return;
      onSelect(e.shiftKey ? [...new Set([...selected, to])] : [to]);
      buttonOf(to)?.focus();
    } else return;
    e.preventDefault();
  }
  function settle() { // however long the arrows were held, it's one move. They never take a box into a frame or out: its menu does
    if (!nudged.current) return;
    nudged.current = false;
    if (drag) drop(drag, false);
  }

  /** Where Tab goes into it. */
  const stop = () => [used.current, selected[0], boxes[0]?.id].find((id) => id !== undefined && byId.has(id)) ?? "";
  // What had the keyboard is gone, whoever removed it: the one after it gets it, else the one before.
  const inUse = useRef<HTMLElement>(null), order = useRef<string[]>([]);
  useEffect(() => {
    const was = order.current, i = was.indexOf(used.current ?? "");
    order.current = boxes.map((b) => b.id);
    if (inUse.current && !inUse.current.isConnected && document.activeElement === document.body) buttonOf((i < 0 ? [] : [...was.slice(i), ...was.slice(0, i).reverse()]).find((id) => byId.has(id)) ?? stop())?.focus();
  });
  // One stop for Tab among the boxes, then that box's own controls.
  useEffect(() => {
    const now = stop();
    inner.current!.querySelectorAll<HTMLElement>("[data-place]").forEach((p) => p.querySelectorAll<HTMLElement>("button, [role=slider], select, input").forEach((e) => (e.tabIndex = p.dataset.place === now ? 0 : -1)));
  });

  /* ---- Looking around ---- */

  const keep = useRef<{ x: number; y: number; at: Point }>(undefined); // what stays under the pointer while zooming
  const zoomTo = (to: number, at?: Point) => {
    if (limit(to, 0.5, 1.5) === zoom) return;
    const v = view.current!, x = at?.x ?? v.clientWidth / 2, y = at?.y ?? v.clientHeight / 2;
    keep.current = { x, y, at: { x: (v.scrollLeft + x) / zoom, y: (v.scrollTop + y) / zoom } };
    setZoom(limit(to, 0.5, 1.5));
  };
  const step = (way: number) => zoomTo((way > 0 ? ZOOMS.find((z) => z > zoom + 0.01) : ZOOMS.findLast((z) => z < zoom - 0.01)) ?? zoom);
  const fit = () => {
    const v = view.current!, at100 = (long: number) => (long - EDGE * 2) / shrink + EDGE * 2;
    far.current = { x: 0, y: 0 }; // room that was only made for something that's gone isn't counted
    const long = (from: "x" | "y", size: "w" | "h") => Math.max(0, ...all.map((r) => r[from] + r[size])) - Math.min(0, ...all.map((r) => r[from])) + EDGE * 2;
    keep.current = { x: 0, y: 0, at: { x: 0, y: 0 } };
    setZoom(limit(Math.floor(Math.min(v.clientWidth / at100(long("x", "w")), v.clientHeight / at100(long("y", "h"))) * 100) / 100, 0.5, 1));
    again((n) => n + 1);
  };
  const seen = useRef({ left, top, zoom });
  useLayoutEffect(() => {
    const k = keep.current, was = seen.current;
    keep.current = undefined;
    seen.current = { left, top, zoom };
    if (k) view.current!.scrollTo(k.at.x * zoom - k.x, k.at.y * zoom - k.y);
    else if (was.zoom === zoom && (was.left !== left || was.top !== top)) view.current!.scrollBy((was.left - left) * scale, (was.top - top) * scale); // room made on the left or above: what's in sight stays where it is
  });
  const pinch = useRef((_: WheelEvent) => {});
  pinch.current = (e) => {
    if (!e.metaKey && !e.ctrlKey) return; // a pinch says ctrl
    e.preventDefault(); // or the whole window zooms
    e.stopPropagation();
    const r = view.current!.getBoundingClientRect();
    zoomTo(zoom * Math.exp(limit(e.deltaY, -40, 40) * -0.01), { x: e.clientX - r.left, y: e.clientY - r.top });
  };
  useEffect(() => {
    const v = view.current!, wheel = (e: WheelEvent) => pinch.current(e);
    v.addEventListener("wheel", wheel, { passive: false });
    return () => v.removeEventListener("wheel", wheel);
  }, []);
  // It opens at the selected box, not shrunk to fit.
  const opened = useRef(false);
  useLayoutEffect(() => {
    if (opened.current || !sizes.size) return;
    opened.current = true;
    const v = view.current!, r = selected[0] && byId.has(selected[0]) ? rect(selected[0]) : undefined;
    if (r) v.scrollTo(r.x + r.w > v.clientWidth ? r.x + r.w / 2 - v.clientWidth / 2 : 0, r.y + r.h > v.clientHeight ? r.y + r.h / 2 - v.clientHeight / 2 : 0);
  }, [sizes]);

  /* ---- Drawing ---- */

  const draw = ({ id, x: _x, y: _y, in: _in, refuses: _r, frame, gives, children, more, ...box }: BoardBox) => {
    const r = rect(id), on = selected.includes(id), lifted = moving.has(id) ? " moving" : "", pick = wires.picks(id);
    // Where a cable would leave it. By keyboard, connecting is in its menu.
    const out = connect && gives && !box.coming && !drag && !band && <i data-out aria-hidden data-hint="Drag to connect it" className={"edge-out" + (gives === "control" ? " up" : "") + (wire?.from === id ? " on" : "")} style={gives === "sound" ? { left: r.w, top: (frame === undefined ? r.y + LINE : leaves(id)) - r.y } : { left: r.w / 2, top: 0 }} />;
    const part = <Box {...box} selected={on} hint={box.hint ?? (small ? [box.name, box.what, box.state].filter(Boolean).join(", ") : undefined)} more={small ? undefined : more} onPress={() => pressed(id)} onOpen={onOpen && (() => onOpen(id))}>{small ? undefined : children && <PickIn value={pick.knob}>{children}</PickIn>}</Box>;
    if (frame === undefined) return <div key={id} data-place={id} data-pick={pick.box} className={"at" + lifted} style={{ left: r.x, top: r.y, ...(small && { width: r.w, height: r.h }) }}>{part}{out}</div>;
    const takes = moving.size > 0 && drag!.over === id && drag!.home !== id && !drag!.ids.every((d) => byId.get(d)?.in === id);
    return (
      <div key={id} data-place={id} data-frame data-pick={pick.box} className={"at frame-box" + lifted + (on ? " selected" : "") + (takes ? " takes" : "") + (box.coming || box.going ? " waits" : "")} style={{ left: r.x, top: r.y, width: r.w, height: r.h }}>
        <i className="back" />
        {part}
        {!boxes.some((o) => o.in === id) && <p className="dim">{frame}</p>}
        {out}
      </div>
    );
  };
  const middle = (c: BoardCable) => { const e = ends(c); if (!e) return; const by = round(c, e); return by ? { x: (by[1]!.x + by[2]!.x) / 2, y: by[1]!.y } : cableMiddle(e[0], e[1], c.kind !== "sound"); };
  // A cable that's being dragged ends where it would when it's let go there, or at the pointer when it can't.
  const pulled = (): { kind: "sound" | "control"; to: [Point, Point] } | undefined => {
    const from = wire && byId.get(wire.from);
    if (!wire || !from) return;
    const { over, why, at } = wire, kind = over?.setting !== undefined || from.gives === "control" ? "control" : "sound", a = rect(from.id), up = a.y > at.y;
    return { kind, to: (over && !why ? ends({ kind, from: from.id, to: over.id, setting: over.setting }) : undefined) ?? [kind === "control" ? { x: a.x + a.w / 2, y: up ? a.y : a.y + a.h } : { x: a.x + a.w, y: from.frame !== undefined ? leaves(from.id) : a.y + LINE }, at] };
  }, pull = pulled();
  // Why it can't, beside the pointer: on the side where there's room.
  const words = () => {
    const r = view.current!.getBoundingClientRect(), { left, top } = wire!.on;
    return { left, top, translate: `${left > r.left + r.width / 2 ? "calc(-100% - 12px)" : "12px"} ${top > r.bottom - 100 ? "calc(-100% - 12px)" : "16px"}` };
  };
  const beside = refused && byId.has(refused.id) ? rect(refused.id) : undefined;
  return (
    <section className={"board" + (small ? " small" : "")} aria-label={label} onKeyDown={keyDown} onKeyUp={(e) => (e.key.startsWith("Arrow") || e.key === "Alt") && settle()} onFocus={(e) => (inUse.current = e.target)} onBlur={(e) => { settle(); if (!e.currentTarget.contains(e.relatedTarget)) inUse.current = null; }}>
      <div className="tools">
        {tools}
        <span className="gap" />
        <Button small label="Fit everything in the window" onPress={fit}>Fit</Button>
        <Button small label="Zoom out" disabled={zoom <= 0.5} onPress={() => step(-1)}>−</Button>
        <span className="zoom">{Math.round(zoom * 100)} %</span>
        <Button small label="Zoom in" disabled={zoom >= 1.5} onPress={() => step(1)}>+</Button>
      </div>
      <div className="window" ref={view} onScroll={wires.again}>
        <div className="ground" style={{ width: wide * scale, height: high * scale, minWidth: `calc(100% + ${-left * scale}px)`, minHeight: `calc(100% + ${-top * scale}px)` }}>
          <div className={"things" + (wire ? " wiring" : "")} ref={inner} style={{ width: wide, height: high, scale: String(scale) } as CSSProperties} onPointerDownCapture={(e) => { shift.current = e.shiftKey; }} onPointerDown={press}
            onPointerOver={(e) => { const on = (e.target as Element).closest<SVGElement>("[data-cable], [data-grip]")?.dataset; point(on?.cable ?? on?.grip); }} onPointerLeave={() => point(undefined)}
            onFocus={(e) => { const id = e.target.closest<HTMLElement>("[data-place]")?.dataset.place; if (id && id !== used.current) { used.current = id; again((n) => n + 1); } }}>
            <div role="group" aria-label={label} data-arrows="list">{[...boxes].sort((a, b) => Number(b.frame !== undefined) - Number(a.frame !== undefined)).map(draw)}</div>
            <svg className="cables" aria-hidden>
              {cables.map((c) => { const e = ends(c); return e && <Cable key={c.id} kind={c.kind} track={c.track} from={e[0]} by={round(c, e)} to={e[1]} state={wire ? "faded" : c.id === cable || c.id === hover ? "high" : coming(c) ? "coming" : c.state} />; })}
              {onCable && cables.map((c) => { const e = ends(c), by = e && round(c, e); return e && <path key={c.id} className="near" data-cable={c.id} d={by ? cableRoute([e[0], ...by, e[1]]) : cablePath(e[0], e[1], c.kind !== "sound")} />; })}
            </svg>
            {onCable && <Grips cables={cables} chosen={cable} middle={middle} onHover={point} onCable={onCable} />}
            {pull && <svg className="cables pulled" aria-hidden><Cable kind={pull.kind} from={pull.to[0]} to={pull.to[1]} state={wire!.why ? "refused" : "drawing"} /></svg>}
            {band && <i className="band" style={{ left: band.x, top: band.y, width: band.w, height: band.h }} />}
            {beside && <div className="beside" style={{ left: beside.x, top: beside.y + beside.h + 6 }}><Refusal text={refused!.text} onClose={() => { buttonOf(refused!.id)?.focus(); refuse(undefined); }} /></div>}
          </div>
        </div>
      </div>
      {wire && <span className="why" role="status" style={words()}>{wire.why}</span>}
    </section>
  );
}
