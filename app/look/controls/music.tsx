import { hinted } from "../hinted.ts";
import { useLayoutEffect, useMemo, useRef, type CSSProperties, type FocusEvent, type PointerEvent, type ReactNode } from "react";
import { useFrame } from "../clock.ts";
import { useDial } from "../dial.ts";
import { Drawing, type Note } from "../draw.tsx";
import { colours, trackPaint, trackVars } from "../tokens.ts";
import { Mark, type Person } from "../who.tsx";
import { Icon } from "./icons.tsx";
import { Spots } from "./shape.tsx";
import { SELECTED_SAID } from "../several.ts";
import { Button, Rename, cannotYet, keyName, useMenu, type MenuItem } from "./basic.tsx";

/** Something that will happen, and who asked for it. */
export interface Waiting { who: Person; text: string; said?: string } // "Next bar", "Stops next bar". `said`: in full, where `text` is short

const NONE: Note[] = [];

/** A clip in the grid. Filled: playing. Dashed: waiting. Bar under the name: open in the editor. */
export function ClipTile({ why, coming, name, track, trackName, notes = NONE, length = 4, pitches = [0, 12], playing, unheard, at, waiting, open, selected, select, note, loading, problem, about, hint, menu: items, onPress, onOpen, onAdd }: {
  name?: string; // none: an empty slot
  why?: string; // it, or its track, is removed and still heard: dashed, and pressing it only selects. Said when pointed at
  coming?: boolean; // it's new, and can't be heard yet: dashed too
  track: number;
  trackName: string;
  notes?: Note[];
  length?: number; // beats
  pitches?: [number, number];
  playing?: boolean;
  unheard?: string; // why it can't be heard though it's playing, such as "muted". It isn't lit then
  at?: () => number; // how far through it is, 0 to 1
  waiting?: Waiting;
  open?: boolean;
  select?: string; // what it is among what can be selected, such as "clip:c4"
  selected?: boolean;
  note?: string; // "Varied by a player"
  loading?: boolean;
  problem?: string; // "Sample missing"
  about?: string; // the whole of what `problem` or `loading` says, for pointing at it and hearing it
  hint?: string; // said when pointed at, when pressing it does less than expected
  menu?: MenuItem[]; // on Cmd+Enter or a right-click
  onPress: () => void;
  onOpen?: () => void; // Option with a click or Enter: only opens it in the editor
  onAdd?: () => void; // an empty slot's: a double-click, or Enter or a screen reader's click. One click only selects
}) {
  const { props: opens, menu } = useMenu(name ?? "", items);
  const paint = trackPaint(track)[playing && !unheard ? "lit" : "rest"], silent = playing && unheard, [low, high] = pitches;
  const runs = useMemo(() => [{ notes, from: 0, until: length, every: length, pitches: [low, high] as [number, number] }], [notes, length, low, high]);
  if (name === undefined) {
    return <button type="button" className="tile empty" data-item {...hinted(why)} aria-disabled={why ? true : undefined} aria-label={`Empty slot on ${trackName}`} onClick={(e) => { onPress(); if (e.detail === 0) onAdd?.(); }} onDoubleClick={onAdd}><span aria-hidden>{why ? "" : "+"}</span></button>;
  }
  const says = [coming && "waiting to land", playing && "playing", silent, waiting && `${waiting.said ?? waiting.text}, asked for by ${waiting.who.name}`, open && "open in the editor", loading && "loading", problem, about, note, !waiting && why].filter(Boolean);
  return (<>
    <button type="button" {...hinted(why ?? about ?? hint)} className={"tile" + (playing && !unheard ? " playing" : "") + (waiting || why || coming ? " waiting" : "") + (open ? " open" : "")} data-item
      data-select={select} data-selected={selected || undefined} aria-describedby={selected ? SELECTED_SAID : undefined} style={trackVars(track)} aria-label={[`${name}, ${trackName}`, ...says].join(", ")} onClick={(e) => (e.altKey && onOpen ? onOpen() : onPress())}
      onKeyDown={(e) => { if (e.key === "Enter" && e.altKey && onOpen) { e.preventDefault(); onOpen(); } }} {...opens}>
      <span className="name"><span>{name}</span></span>
      <Drawing when={() => [runs, paint.note]} notes={(w, h) => ({ runs, area: { x: 0, y: 0, w, h }, view: [0, length], edge: 0, note: paint.note })} draw={(c, _w, _h, put) => put(c)} moves={() => [at?.()]} over={playing && at ? (c, w, h) => {
        c.fillStyle = unheard ? colours.dim : colours.dark;
        c.fillRect(Math.round(at() * (w - 2)), 0, 2, h);
      } : undefined} />
      {(waiting || loading || problem || note || silent) && (
        <span className={"state" + (problem ? " problem" : "")}>
          {waiting ? <><Mark who={waiting.who} /><span>{waiting.text}</span></> : <span>{problem ?? (loading ? "Loading" : silent ? unheard[0]!.toUpperCase() + unheard.slice(1) : note)}</span>}
        </span>
      )}
    </button>
    {menu}
  </>);
}

/** Stops a track at the next bar. Until then it's dashed and says so. Then it says "Stopped". */
export function Stop({ track, waiting, stopped, cannot, onPress }: { track: string; waiting?: Waiting; stopped?: boolean; cannot?: string; onPress: () => void }) {
  const done = stopped && !waiting;
  return (
    <button type="button" className={"button small stop" + (waiting ? " waiting" : "") + (done ? " stopped" : "")} aria-disabled={done || undefined} {...cannotYet(cannot, done ? undefined : onPress)}
      aria-label={waiting ? `${waiting.text}: ${track}, asked for by ${waiting.who.name}` : `${done ? "Stopped" : "Stop"} ${track}`}>{waiting?.text ?? (done ? "Stopped" : "Stop")}</button>
  );
}

/** The same three marks, small: launch buttons on a track's header, and rows. */
export function Launch({ children, label, track, playing, unheard, waiting, cannot, onPress }: {
  children: ReactNode;
  label: string;
  track: number;
  playing?: boolean;
  unheard?: string; // as on a ClipTile
  waiting?: boolean;
  cannot?: string; // as on a Button
  onPress: () => void;
}) {
  return (
    <button type="button" className={"launch" + (playing ? (unheard ? " unheard" : " playing") : "") + (waiting ? " waiting" : "")} data-item style={trackVars(track)}
      aria-label={label + (playing ? ", playing" + (unheard ? `, ${unheard}` : "") : "") + (waiting ? ", waiting" : "")} {...cannotYet(cannot, onPress)}>{children}</button>
  );
}

/** A change on its way, on the strip of the next 8 bars. In its track's colour, or none if it's for the whole song.
 *  `lasts`: it takes a while, such as a ramp, and fills the length it's given. */
export function WaitingLabel({ who, text, track, lasts, onPress }: { who?: Person; text: string; track?: number; lasts?: boolean; onPress?: () => void }) {
  return (
    <button type="button" className={"waiting-label" + (lasts ? " lasts" : "")} data-item style={track === undefined ? undefined : trackVars(track)} aria-label={who ? `${text}, asked for by ${who.name}` : text} onClick={onPress}>
      {who && <Mark who={who} />}
      <span>{text}</span>
    </button>
  );
}

/** A node. With `children` (its knobs) in a patch, without in the Sound view. In a patch, `Board` draws them. */
export interface BoxProps {
  /** An On switch at its top, right of the name. Without `onSwitch` it has none. */
  on?: boolean; onSwitch?: () => void;
  /** An arrow beside On that folds it. Without `onFold` there's none. Folded, give it no knobs. */
  open?: boolean; onFold?: () => void;
  /** How many knobs it has: three stand beside each other, and more than six make it wider, so there are two rows at most. */
  knobs?: number;
  name: string;
  /** What it is, such as "Compressor": a small line under the name, read right after it. Always, also when the name says it. */
  what?: string;
  hint?: string; // on hover
  label?: string; // what's read aloud, when that says more than the name and the state
  within?: string; // the box it's in, read aloud: "in Notes box"
  track?: number;
  selected?: boolean;
  state?: string; // in words: "Off", "Failed, switched off", "Sample missing"
  bad?: boolean; // red, also where the words of `state` don't tell
  progress?: number; // loading, 0 to 1
  moved?: boolean; // a macro moves something in it
  waiting?: Waiting; // someone's change to it
  coming?: Waiting; // someone will add it
  going?: Waiting; // someone will remove it: "Goes at bar 25"
  pick?: "can" | "cannot";
  menu?: MenuItem[]; // on Cmd+Enter or a right-click
  more?: number; // settings that aren't shown here. Pressing "4 more" opens it, or "4 settings" when none is shown
  onPress?: () => void;
  onRename?: (name: string | undefined) => string | void | Promise<string | void>; // while it's being renamed where it stands. Answer with what's wrong, if anything
  onOpen?: () => void; // double-click, Enter or "4 more"
  children?: ReactNode;
  /** A small drawing over the knobs, as wide as the device. It doesn't widen it. */
  picture?: ReactNode;
  /** What the device says of itself as it plays, for the bar at the bottom. `of`: its id, to ask dawai for it. A screen reader
   *  hears it once, when the keyboard comes to the name. */
  reading?: { of: string; says: () => string };
}

/** For the name of a device that says something as it plays: see `reading`. */
export function useReading(reading: BoxProps["reading"], hint: string | undefined) {
  const element = useRef<HTMLButtonElement>(null);
  const write = () => {
    const e = element.current;
    if (!e) return;
    const words = reading?.says();
    if (!words) e.removeAttribute("data-reading");
    else if (e.getAttribute("data-reading") !== words) e.setAttribute("data-reading", words);
  };
  useFrame(write);
  useLayoutEffect(write);
  if (!reading) return { ref: element };
  // Written when the keyboard arrives and not again, so it's not read out each time it changes.
  const describe = (e: Element, words: string) => (words ? e.setAttribute("aria-description", words) : e.removeAttribute("aria-description"));
  return {
    ref: element, "data-watch": reading.of,
    onFocus: (e: FocusEvent<Element>) => { if (e.target === e.currentTarget) describe(e.currentTarget, [hint, reading.says()].filter(Boolean).join(". ")); },
    onBlur: (e: FocusEvent<Element>) => { if (e.target === e.currentTarget) describe(e.currentTarget, hint ?? ""); },
  };
}

export const failed = (state: string | undefined) => /fail|missing|not working/i.test(state ?? "");

export function Box({ on, onSwitch, open = true, onFold, knobs = 0, name, what, within, hint, label, track, selected, state, bad: wrong, progress, moved, waiting, coming, going, pick, menu: items, more, onPress, onRename, onOpen, children, picture, reading }: BoxProps) {
  const { props: opens, menu } = useMenu(name, items);
  const bad = wrong || failed(state), loading = progress !== undefined, wait = coming ?? going ?? waiting;
  const named = useReading(reading, hint);
  return (<>
    <div className={"node" + (selected ? " selected" : "") + (onSwitch ? " switched" : "") + (onFold ? " folds" : "") + (open ? "" : " shut") + (state ? " idle" : "") + (bad ? " failed" : "") + (coming ? " coming" : "") + (going ? " going" : "")} data-pick={pick}
      style={track === undefined ? undefined : trackVars(track)}>
      {onRename ? <Rename label={`Name of ${name}`} name={name} onDone={onRename} /> : <button type="button" data-item aria-pressed={selected} disabled={pick === "cannot"} {...hinted(hint)} {...named} onClick={onPress} onDoubleClick={onOpen}
        onKeyDown={onOpen && ((e) => { if (keyName(e) === "↩") { e.preventDefault(); onOpen(); } })} {...opens}
        aria-label={[...(label ? [label] : [name, what, state]), within && `in ${within}`, loading && "loading", moved && "mapped", wait && `${wait.who.name}: ${wait.text}`].filter(Boolean).join(", ")}>
        {moved && <i className="moved" />}
        <b>{name}</b>
        {what && <span className="is-a">{what}</span>}
        {state && !(onSwitch && state === "Off") && <span className="state">{state}</span>}
        {loading && <span className="state">Loading {Math.round(progress * 100)} %</span>}
        {wait && <span className={"wait" + (coming || going ? " plain" : "")}><Mark who={wait.who} />{wait.text}</span>}
      </button>}
      {onFold && <button type="button" className="node-fold" aria-expanded={open} aria-label={`${open ? "Fold" : "Unfold"} ${name}`} disabled={pick === "cannot"} onClick={onFold}><Icon name={open ? "down" : "right"} /></button>}
      {onSwitch && <button type="button" className="node-switch" aria-pressed={on} aria-label={`${name} on`} disabled={pick === "cannot"} onClick={onSwitch}>{on ? "On" : "Off"}</button>}
      {picture && <div className="node-picture">{picture}</div>}
      {children && <div className="knobs" style={{ "--cols": knobs ? Math.min(knobs, Math.max(3, Math.ceil(knobs / 2))) : 3 } as CSSProperties}>{children}</div>}
      {open && !!more && <Button small kind="quiet" label={`${more} ${children ? "more settings" : more === 1 ? "setting" : "settings"} of ${name}`} onPress={onOpen}>{more} {children ? "more" : more === 1 ? "setting" : "settings"}</Button>}
    </div>
    {menu}
  </>);
}

export interface Point { x: number; y: number }

/** A cable's path. Sound goes sideways. Controls (`down`) leave and arrive upright, or leave sideways when they go far. */
export function cablePath(a: Point, b: Point, down = false) {
  const s = turns(a, b, down), [c, d] = pulls(s, b, down);
  return `M${a.x} ${a.y}${s === a ? "" : `L${s.x} ${s.y}`}C${c.x} ${c.y} ${d.x} ${d.y} ${b.x} ${b.y}`;
}
/** Somewhere along it to press: the middle of where it bends. */
export function cableMiddle(from: Point, b: Point, down = false): Point {
  const a = Math.abs(from.y - b.y) < 4 ? from : turns(from, b, down), [c, d] = pulls(a, b, down), half = (k: "x" | "y") => (a[k] + 3 * c[k] + 3 * d[k] + b[k]) / 8;
  return { x: half("x"), y: half("y") };
}
/** Sound keeps to its own line until just before the box it goes to, so it doesn't pass behind what's in between. */
const turns = (a: Point, b: Point, down: boolean) => (!down && b.x - a.x > 26 && Math.abs(b.y - a.y) > 1 ? { x: b.x - 26, y: a.y } : a);
function pulls(a: Point, b: Point, down: boolean): [Point, Point] {
  const pull = !down && b.x < a.x ? 40 : Math.max(20, Math.abs(down ? b.y - a.y : b.x - a.x) * 0.5); // back to the left, it only just goes round
  if (!down) return [{ x: a.x + pull, y: a.y }, { x: b.x - pull, y: b.y }];
  const way = b.y > a.y ? pull : -pull;
  // From far to the left it leaves sideways. To something higher up it comes from below, behind the box.
  if (b.x - a.x > 200) return [{ x: a.x + (b.x - a.x) * 0.6, y: a.y }, { x: b.x, y: b.y + (b.y > a.y ? -60 : 60) }];
  return [{ x: a.x, y: a.y + way }, { x: b.x, y: b.y - way }];
}

/** Straight lines through these points, with round corners. For when a curve would go behind something. */
export function cableRoute(points: Point[], round = 7) {
  const to = (p: Point) => `${p.x} ${p.y}`;
  return points.map((p, i) => {
    const before = points[i - 1], after = points[i + 1];
    if (!before) return `M${to(p)}`;
    if (!after) return `L${to(p)}`;
    const near = (o: Point) => { const far = Math.hypot(o.x - p.x, o.y - p.y) || 1, r = Math.min(round, far / 2) / far; return { x: p.x + (o.x - p.x) * r, y: p.y + (o.y - p.y) * r }; };
    return `L${to(near(before))}Q${to(p)} ${to(near(after))}`;
  }).join("");
}

/** Goes in an `<svg className="cables">`, which sits behind the boxes. Sound: thick. Control: thin and pale.
 *  Trigger: thin, in the colour of the track it listens to. */
export function Cable({ kind, from, by, to, track, state }: {
  kind: "sound" | "control" | "trigger";
  from: Point;
  by?: Point[]; // corners to go round, on the way
  to: Point;
  track?: number;
  state?: "high" | "faded" | "drawing" | "refused" | "silent" | "silent high" | "coming"; // `coming`: it's for a box that isn't there yet
}) {
  return <path className={`cable ${kind} ${state ?? ""}`} style={track === undefined ? undefined : trackVars(track)} d={by ? cableRoute([from, ...by, to]) : cablePath(from, to, kind !== "sound")} />;
}

/** A sample, with handles for where it starts, ends and loops. `peaks`: 0 to 1, left to right. Its cuts are quiet lines that
 *  drag, however many there are. */
export function Waveform({ name, peaks, track, handles, cuts, at, state, onMove, onDone }: {
  name: string;
  peaks: number[];
  track: number;
  handles: { name: string; at: number; text: string }[]; // start, end, then any others
  cuts?: { list: { id: string; at: number; text: string }[]; onMove: (id: string, at: number) => void; onDone?: (id: string) => void; onAdd: (at: number) => void; onRemove: (id: string) => void };
  at?: () => number | undefined; // where it's playing
  state?: { text: string; action?: ReactNode }; // instead of the wave: loading, missing, empty
  onMove: (handle: number, at: number) => void;
  onDone?: (handle: number) => void;
}) {
  const box = useRef<HTMLDivElement>(null), head = useRef<HTMLElement>(null), drawn = useRef<{ head?: HTMLElement; p?: number }>({}), take = useRef<(e: PointerEvent<HTMLElement>, unless?: number) => boolean>(() => false);
  useFrame(() => {
    const p = at?.();
    if (head.current && (drawn.current.head !== head.current || drawn.current.p !== p)) {
      drawn.current = { head: head.current, p };
      head.current.style.display = p === undefined ? "none" : "";
      head.current.style.left = `${(p ?? 0) * 100}%`;
    }
  });
  if (state) return <div className="waveform none"><p className="dim">{state.text}</p>{state.action}</div>;
  const paint = trackPaint(track);
  const [from, to] = [handles[0]?.at ?? 0, handles[1]?.at ?? 1];
  return (
    <div ref={box} className="waveform" style={trackVars(track)} onPointerDownCapture={(e) => { // a cut beside a handle, or under it: the nearer one is taken. A handle's name is always its own
      const at = e.target as HTMLElement, handle = at.closest(".handle"), r = handle?.getBoundingClientRect();
      if (r && !at.closest("span") && take.current(e, Math.abs(r.left + r.width / 2 - e.clientX))) e.stopPropagation();
    }}>
      <Drawing label={`${name}, waveform`} moves={() => []} draw={(c, w, h) => {
        for (let x = 0; x < w; x += 2) {
          const f = x / w, tall = Math.max(1, (peaks[Math.floor(f * peaks.length)] ?? 0) * (h - 6));
          c.fillStyle = f >= from && f <= to ? paint.colour : paint.rest.fill;
          c.fillRect(x, (h - tall) / 2, 1.25, tall);
        }
      }} />
      {cuts && <Spots label={`${name}: cuts`} near={8} take={take} spots={cuts.list.map((c, i) => ({ id: c.id, name: `Cut ${i + 1}`, text: c.text, x: c.at }))} onMove={(id, x) => cuts.onMove(id, x)} onDone={cuts.onDone} onAdd={cuts.onAdd} onRemove={cuts.onRemove} />}
      <i ref={head} className="playhead" />
      {handles.map((k, i) => <Handle key={k.name} {...{ k, i, name, onMove, onDone }} along={() => box.current!} />)}
    </div>
  );
}

function Handle({ k, i, name, along, onMove, onDone }: {
  k: { name: string; at: number; text: string };
  i: number;
  name: string;
  along: () => Element;
  onMove: (handle: number, at: number) => void;
  onDone?: (handle: number) => void;
}) {
  const dial = useDial({ name: `${name}: ${k.name}`, value: k.at, text: k.text, onTurn: (v) => onMove(i, v), onDone: () => onDone?.(i) }, { along: "right", reach: along });
  return (
    <div className={"handle" + (i === 1 ? " end" : "")} style={{ left: `${k.at * 100}%`, "--row": i } as CSSProperties} {...dial.props}>
      <i /><span aria-hidden>{k.name}</span>
    </div>
  );
}
