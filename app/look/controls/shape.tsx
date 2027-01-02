// A line with points on it, for envelopes, filters and EQ, and what makes points and cuts movable.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from "react";
import { Drawing, drawLine } from "../draw.tsx";
import { colours, letters, trackPaint, trackVars } from "../tokens.ts";
import { keepsBack, type Round } from "../dial.ts";
import { Type } from "./dials.tsx";
import { keyName } from "./basic.tsx";
import type { Point } from "./music.tsx";

/** Something to move along a drawing. `x` and `y` go from 0 to 1, and up is more. */
export interface Spot {
  id: string;
  name: string; // "Decay"
  text: string; // how it reads now: "325 ms, 60 %"
  opens?: string; // what its typing box starts with, where `text` is rounded
  x: number;
  y?: number; // none: it's as tall as the drawing
  only?: "across" | "up"; // it moves one way
  roundX?: Round; // where Shift takes it, each way by its own
  roundY?: Round;
}

const limit = (v: number) => Math.max(0, Math.min(1, v));

/** Lies over a drawing. One Tab stop: arrows go from one to the next, Option arrows move it. The nearest to the pointer is
 *  the one that's taken, so they can be as close together as they like. */
export function Spots({ label, spots, near = 16, disabled, onMove, onDone, onAdd, onRemove, onReset, onType, onPoint, take }: {
  label: string;
  spots: Spot[];
  take?: { current: (e: PointerEvent<HTMLElement>, unless?: number) => boolean }; // for what lies over it: takes the nearest, unless something is nearer still, in pixels
  near?: number; // pixels
  disabled?: boolean;
  onMove: (id: string, x: number, y: number, round?: boolean) => void; // `round`: it went to round values
  onDone?: (id: string) => void; // once for each drag or held key: one step to undo
  onAdd?: (x: number) => void; // double-click, or Enter: halfway to the next
  onRemove?: (id: string) => void;
  onReset?: (id: string) => void; // Delete, or a double-click on it: back to where it started
  onType?: (id: string) => void; // Enter
  onPoint?: (id?: string) => void; // under the pointer, held, or with the keyboard
}) {
  const box = useRef<HTMLDivElement>(null), [over, setOver] = useState<string>(), [here, setHere] = useState<string>(), [says, say] = useState(false);
  const all = [...spots].sort((a, b) => a.x - b.x), of = (id?: string) => spots.find((s) => s.id === id), stop = of(here) ?? all[0];
  const button = (id?: string) => (id === undefined ? null : box.current!.querySelector<HTMLElement>(`[data-spot="${CSS.escape(id)}"]`));
  const drag = useRef<{ id: string; from: Point; at: Point; x: number; y: number } | null>(null), keyed = useRef<{ id: string; x: number; y: number } | null>(null);
  const last = useRef<Point>({ x: 0, y: 0 });

  const move = (s: Spot, x: number, y: number, round?: boolean) => {
    last.current = { x: s.only === "up" ? s.x : limit(x), y: s.only === "across" || s.y === undefined ? s.y ?? 0 : limit(y) };
    onMove(s.id, last.current.x, last.current.y, round);
  };
  const finish = (id: string, from: Point) => { if (last.current.x !== from.x || last.current.y !== from.y) onDone?.(id); };

  const nearest = (e: { clientX: number; clientY: number }, unless = Infinity) => {
    const r = box.current!.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    return all.map((s) => ({ s, far: Math.hypot(s.x * r.width - x, s.y === undefined ? 0 : (1 - s.y) * r.height - y) })).filter((o) => o.far <= near && o.far < unless).sort((a, b) => a.far - b.far || Number(b.s.id === here) - Number(a.s.id === here))[0]?.s;
  };
  const focused = () => (document.activeElement as HTMLElement | null)?.dataset.spot;
  function down(e: PointerEvent<HTMLElement>, unless = Infinity) {
    const s = disabled || e.button !== 0 ? undefined : nearest(e, unless);
    if (!s) return false;
    e.preventDefault();
    box.current!.setPointerCapture(e.pointerId);
    button(s.id)?.focus({ focusVisible: false } as FocusOptions);
    last.current = { x: s.x, y: s.y ?? 0 };
    drag.current = { id: s.id, from: last.current, at: { x: e.clientX, y: e.clientY }, x: s.x, y: s.y ?? 0 };
    return true;
  }
  if (take) take.current = down;
  function moves(e: PointerEvent<HTMLElement>) {
    const d = drag.current;
    if (!d) {
      const id = disabled ? undefined : nearest(e)?.id;
      if (id !== over) setOver(id), onPoint?.(id ?? focused());
      return;
    }
    const s = of(d.id), r = box.current!.getBoundingClientRect(), fine = e.metaKey ? 0.1 : 1, round = e.shiftKey && !e.metaKey;
    if (!s) return void (drag.current = null); // someone removed it meanwhile
    d.x += ((e.clientX - d.at.x) / r.width) * fine; // kept past the ends, so the hand and the point stay together
    d.y -= ((e.clientY - d.at.y) / r.height) * fine;
    d.at = { x: e.clientX, y: e.clientY };
    move(s, round && s.roundX ? s.roundX(limit(d.x)) : d.x, round && s.roundY ? s.roundY(limit(d.y)) : d.y, round);
  }
  function up() {
    const d = drag.current;
    drag.current = null;
    if (d && of(d.id)) finish(d.id, d.from);
  }
  function keyUp() {
    const k = keyed.current;
    keyed.current = null;
    if (k && of(k.id)) finish(k.id, k);
  }

  // A new one gets the keyboard, when it was just added from here. One that's gone, whoever removed it, leaves it to the next.
  const known = useRef<Spot[]>([]), wants = useRef({ x: 0, until: 0 }), used = useRef<string>(undefined);
  useEffect(() => {
    const was = known.current, w = wants.current, i = was.findIndex((s) => s.id === used.current);
    const fresh = performance.now() < w.until ? spots.find((s) => !was.some((k) => k.id === s.id) && Math.abs(s.x - w.x) < 0.02) : undefined;
    known.current = all;
    if (fresh) {
      wants.current.until = 0;
      button(fresh.id)?.focus();
    } else if (i >= 0 && !of(used.current) && document.activeElement === document.body) button([...was.slice(i), ...was.slice(0, i).reverse()].find((s) => of(s.id))?.id)?.focus();
  });
  const add = (x: number) => {
    wants.current = { x, until: performance.now() + 2000 };
    onAdd!(x);
  };

  function keyDown(e: KeyboardEvent<HTMLElement>) {
    keepsBack(e); // a point is a value too
    const s = of((e.target as HTMLElement).dataset.spot), i = all.findIndex((o) => o === s), key = keyName(e);
    if (e.key === "Escape" && drag.current) {
      e.preventDefault(); // nothing round it takes it too
      const d = drag.current, was = of(d.id);
      drag.current = null;
      if (was) move(was, d.from.x, d.from.y);
    } else if (!s || disabled || (e.metaKey && !(e.altKey && e.key.startsWith("Arrow"))) || e.ctrlKey) return;
    else if (e.altKey && e.key.startsWith("Arrow")) {
      const step = e.metaKey ? 0.001 : 0.01, [x, y] = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[e.key] as [number, number];
      const round = e.shiftKey && !e.metaKey;
      // With Shift, to the next round value that way.
      const to = (from: number, by: number, next?: Round) => (!by ? from : round && next ? next(from, by > 0 ? 1 : -1) : from + by);
      keyed.current ??= { id: s.id, x: s.x, y: s.y ?? 0 };
      move(s, to(s.x, x, s.roundX), to(s.y ?? 0, y, s.roundY), round);
      say(true);
    } else if (e.altKey) return;
    else if (key === "↩" && onType) onType(s.id);
    else if (key === "↩" && onAdd) add((s.x + (all[i + 1]?.x ?? 1)) / 2);
    else if (key === "⌫" && onRemove) {
      button((all[i + 1] ?? all[i - 1])?.id)?.focus();
      onRemove(s.id);
    } else if (key === "⌫" && onReset) {
      if (!e.repeat) onReset(s.id);
    } else {
      const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: all.length - 1 }[e.key];
      if (to === undefined) return;
      button(all[to]?.id)?.focus();
    }
    e.preventDefault();
    e.stopPropagation();
  }
  return (
    <div ref={box} className="spots" role="group" data-arrows="row" data-nearest aria-label={label} style={{ cursor: over ? (of(over)?.y === undefined || of(over)?.only === "across" ? "ew-resize" : of(over)?.only === "up" ? "ns-resize" : "move") : undefined }}
      onPointerDown={(e) => down(e)} onPointerMove={moves} onPointerUp={up} onPointerCancel={up} onLostPointerCapture={up} onPointerLeave={() => { if (over !== undefined && !drag.current) setOver(undefined), onPoint?.(focused()); }} onKeyDown={keyDown} onKeyUp={keyUp} onBlur={(e) => { keyUp(); if (!e.currentTarget.contains(e.relatedTarget)) used.current = undefined; }}
      onDoubleClick={(e: MouseEvent<HTMLElement>) => { const on = disabled ? undefined : nearest(e); if (on && onReset) return onReset(on.id); if (!onAdd || disabled || on) return; const r = box.current!.getBoundingClientRect(); add(limit((e.clientX - r.left) / r.width)); }}>
      {all.map((s) => <button key={s.id} type="button" data-item data-spot={s.id} className={"spot" + (s.y === undefined ? " cut" : "") + (over === s.id ? " over" : "")} tabIndex={s === stop ? 0 : -1} disabled={disabled}
        aria-label={`${s.name}, ${s.text}`} aria-description="Option and an arrow moves it" style={{ left: `${s.x * 100}%`, top: s.y === undefined ? undefined : `${(1 - s.y) * 100}%` }}
        onFocus={() => { used.current = s.id; setHere(s.id); say(false); onPoint?.(s.id); }} onBlur={() => onPoint?.(undefined)}><i /></button>)}
      <span className="unseen" role="status">{says && stop?.text}</span>
    </div>
  );
}

/** A curve with a point for each part of it that can be moved, and what each says under it. The points are the sound's own,
 *  so none can be added or removed. Everything is from 0 to 1, and up is more. */
export function Shape({ label, track, line, left, moves, points, marks = [], level = 0, disabled, onMove, onDone, onType, onReset }: {
  label: string; // "Loudness of each note"
  track: number;
  line: Point[] | (() => Point[]); // as it is now
  left?: Point[] | (() => Point[] | undefined); // as it was left, when something else has moved it since
  moves?: () => readonly unknown[]; // with `line` or `left` as functions: what they read that changes by itself, as for a `Drawing`
  points: Spot[];
  marks?: { x?: number; y?: number; text: string }[]; // "1 kHz", "0 dB"
  level?: number; // where the colour under it ends: 0.5 for an EQ
  disabled?: boolean;
  onMove: (id: string, x: number, y: number, round?: boolean) => void;
  onDone?: (id: string) => void;
  onType?: (id: string, text: string) => string | undefined | void; // "80 ms" or "60 %". Return what's wrong, if anything
  onReset?: (id: string) => void; // Delete and double-click
}) {
  const strip = useRef<HTMLDivElement>(null), spots = useRef<HTMLDivElement>(null), [on, point] = useState<string>(), [typing, type] = useState<string>();
  const order = [...points].sort((a, b) => a.x - b.x), words = order.map((p) => p.name + p.text).join();
  // Each under its own point, moved aside when two would touch. When there's no room for all of it, what it says shows only
  // for the one in use, and then the names too.
  useLayoutEffect(() => {
    const e = strip.current!, place = () => {
      const all = [...e.querySelectorAll<HTMLElement>("[data-for]")], wide = e.clientWidth, at: number[] = [];
      let w: number[] = [], crowded = true;
      for (const how of ["", " names", " crowded"]) {
        e.className = "says" + how;
        w = all.map((s) => s.offsetWidth);
        crowded = w.reduce((a, b) => a + b + 14, -14) > wide;
        if (!crowded) break;
      }
      order.forEach((p, i) => { at[i] = Math.max(10 + p.x * (wide - 20) - w[i]! / 2, i && !crowded ? at[i - 1]! + w[i - 1]! + 14 : 0); });
      for (let i = all.length - 1, end = wide; i >= 0; i--) { at[i] = Math.min(at[i]!, end - w[i]!); if (!crowded) end = at[i]! - 14; }
      all.forEach((s, i) => { s.style.left = `${Math.max(0, at[i]!)}px`; });
    };
    place();
    const watch = new ResizeObserver(place);
    watch.observe(e);
    void document.fonts.ready.then(() => e.isConnected && place());
    return () => watch.disconnect();
  }, [words, typing, on, order.map((p) => p.x).join()]);
  const paint = trackPaint(track);
  return (
    <div className="shape" style={trackVars(track)}>
      <div className="picture" ref={spots}>
        <Drawing label={`${label}: ${order.map((p) => `${p.name} ${p.text}`).join(", ")}`} moves={moves ?? (() => [])} draw={(c, w, h) => {
          const x = (v: number) => 10 + v * (w - 20), y = (v: number) => 10 + (1 - v) * (h - 20), px = (l: Point[]) => l.map((p) => ({ x: x(p.x), y: y(p.y) }));
          c.font = `${letters.normal} 11px ${letters.font}`;
          for (const m of marks) {
            c.fillStyle = colours.line;
            if (m.x !== undefined) c.fillRect(Math.round(x(m.x)), 0, 1, h);
            else c.fillRect(0, Math.round(y(m.y ?? 0)), w, 1);
          }
          const was = typeof left === "function" ? left() : left;
          if (was) drawLine(c, px(was), { faint: true, paint });
          drawLine(c, px(typeof line === "function" ? line() : line), { floor: y(level), paint });
          c.fillStyle = colours.dim;
          for (const m of marks) {
            if (m.x !== undefined) c.fillText(m.text, x(m.x) + 4, 12);
            else c.fillText(m.text, w - c.measureText(m.text).width - 5, y(m.y ?? 0) - 4);
          }
        }} />
        <Spots label={label} spots={points} disabled={disabled} onMove={onMove} onDone={onDone} onReset={onReset} onType={onType && type} onPoint={point} />
      </div>
      <div className="says" ref={strip}>{order.map((p) => <span key={p.id} data-for={p.id} className={on === p.id || typing === p.id ? "on" : ""} aria-hidden={typing !== p.id}>
        {p.name}{" "}{typing === p.id ? <Type setting={{ name: p.name, value: 0, text: p.text, onTurn() {}, onType: Object.assign((t: string) => onType!(p.id, t), { opens: p.opens }) }} close={() => type(undefined)} back={() => spots.current?.querySelector<HTMLElement>(`[data-spot="${CSS.escape(p.id)}"]`)?.focus()} /> : <b>{p.text}</b>}
      </span>)}</div>
    </div>
  );
}
