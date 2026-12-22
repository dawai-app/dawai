import { useRef, type PointerEvent, type ReactNode } from "react";
import { useFrame } from "../clock.ts";
import { keyed } from "../dial.ts";
import { Drawing, drawNotes, type Note } from "../draw.tsx";
import { colours, trackPaint, trackVars } from "../tokens.ts";
import { Mark, type Person } from "../who.tsx";

/** Something that will happen, and who asked for it. */
export interface Waiting { who: Person; text: string } // "Next bar", "Stops next bar"

/** A clip in the grid. Filled: playing. Dashed: waiting. Bar under the name: open in the editor. */
export function ClipTile({ name, track, trackName, notes = [], length = 4, pitches = [0, 12], playing, at, waiting, open, note, loading, problem, onPress }: {
  name?: string; // none: an empty slot
  track: number;
  trackName: string;
  notes?: Note[];
  length?: number; // beats
  pitches?: [number, number];
  playing?: boolean;
  at?: () => number; // how far through it is, 0 to 1
  waiting?: Waiting;
  open?: boolean;
  note?: string; // "Varied by a player"
  loading?: boolean;
  problem?: string; // "Sample missing"
  onPress: () => void;
}) {
  const paint = trackPaint(track)[playing ? "lit" : "rest"];
  if (name === undefined) {
    return <button type="button" className="tile empty" data-item aria-label={`Empty slot on ${trackName}`} onClick={onPress}><span aria-hidden>+</span></button>;
  }
  const says = [playing && "playing", waiting && `${waiting.text}, asked for by ${waiting.who.name}`, open && "open in the editor", loading && "loading", problem, note].filter(Boolean);
  return (
    <button type="button" className={"tile" + (playing ? " playing" : "") + (waiting ? " waiting" : "") + (open ? " open" : "")} data-item
      style={trackVars(track)} aria-label={[`${name}, ${trackName}`, ...says].join(", ")} onClick={onPress}>
      <span className="name"><span>{name}</span></span>
      <Drawing draw={(c, w, h) => {
        drawNotes(c, notes, { x: 0, y: 0, w, h }, [0, length], pitches, paint);
        if (playing && at) {
          c.fillStyle = colours.dark;
          c.fillRect(Math.round(at() * (w - 2)), 0, 2, h);
        }
      }} />
      {(waiting || loading || problem || note) && (
        <span className={"state" + (problem ? " problem" : "")}>
          {waiting ? <><Mark who={waiting.who} />{waiting.text}</> : problem ?? (loading ? "Loading" : note)}
        </span>
      )}
    </button>
  );
}

/** The same three marks, small: launch buttons on a track's header, and rows. */
export function Launch({ children, label, track, playing, waiting, onPress }: {
  children: ReactNode;
  label: string;
  track: number;
  playing?: boolean;
  waiting?: boolean;
  onPress: () => void;
}) {
  return (
    <button type="button" className={"launch" + (playing ? " playing" : "") + (waiting ? " waiting" : "")} data-item style={trackVars(track)}
      aria-label={label + (playing ? ", playing" : "") + (waiting ? ", waiting" : "")} onClick={onPress}>{children}</button>
  );
}

/** A change on its way, on the strip of the next 8 bars. In its track's colour, or none if it's for the whole song. */
export function WaitingLabel({ who, text, track, onPress }: { who?: Person; text: string; track?: number; onPress?: () => void }) {
  return (
    <button type="button" className="waiting-label" data-item style={track === undefined ? undefined : trackVars(track)} aria-label={who ? `${who.name}: ${text}` : text} onClick={onPress}>
      {who && <Mark who={who} />}
      <span>{text}</span>
    </button>
  );
}

/** A node. With `children` (its knobs) in a patch, without in the Sound view. */
export function Box({ name, track, selected, state, progress, moved, waiting, pick, onPress, children }: {
  name: string;
  track?: number;
  selected?: boolean;
  state?: string; // in words: "Off", "Failed, switched off", "Sample missing"
  progress?: number; // loading, 0 to 1
  moved?: boolean; // a macro moves something in it
  waiting?: Waiting;
  pick?: "can" | "cannot";
  onPress?: () => void;
  children?: ReactNode;
}) {
  const failed = state && /fail|missing/i.test(state);
  const loading = progress !== undefined;
  return (
    <div className={"node" + (selected ? " selected" : "") + (state ? " idle" : "") + (failed ? " failed" : "")} data-pick={pick}
      style={track === undefined ? undefined : trackVars(track)}>
      <button type="button" data-item aria-pressed={selected} disabled={pick === "cannot"} onClick={onPress}
        aria-label={[name, state, loading && "loading", moved && "moved by a macro", waiting && `${waiting.who.name}: ${waiting.text}`].filter(Boolean).join(", ")}>
        {moved && <i className="moved" />}
        <b>{name}</b>
        {state && <span className="state">{state}</span>}
        {loading && <span className="state">Loading {Math.round(progress * 100)} %</span>}
        {waiting && <span className="wait"><Mark who={waiting.who} />{waiting.text}</span>}
      </button>
      {children && <div className="knobs">{children}</div>}
    </div>
  );
}

export interface Point { x: number; y: number }

/** A cable's path. Sound goes sideways. Controls (`down`) leave and arrive upright, or leave sideways when they go far. */
export function cablePath(a: Point, b: Point, down = false) {
  const pull = Math.max(20, Math.abs(down ? b.y - a.y : b.x - a.x) * 0.5);
  if (!down) return `M${a.x} ${a.y}C${a.x + pull} ${a.y} ${b.x - pull} ${b.y} ${b.x} ${b.y}`;
  const way = b.y > a.y ? pull : -pull;
  if (b.x - a.x > 200) return `M${a.x} ${a.y}C${a.x + (b.x - a.x) * 0.6} ${a.y} ${b.x} ${b.y - 60} ${b.x} ${b.y}`;
  return `M${a.x} ${a.y}C${a.x} ${a.y + way} ${b.x} ${b.y - way} ${b.x} ${b.y}`;
}

/** Goes in an `<svg className="cables">`, which sits behind the boxes. Sound: thick. Control: thin and pale.
 *  Trigger: thin, in the colour of the track it listens to. */
export function Cable({ kind, from, to, track, state }: {
  kind: "sound" | "control" | "trigger";
  from: Point;
  to: Point;
  track?: number;
  state?: "high" | "faded" | "drawing" | "refused" | "silent";
}) {
  return <path className={`cable ${kind} ${state ?? ""}`} style={track === undefined ? undefined : trackVars(track)} d={cablePath(from, to, kind !== "sound")} />;
}

/** A sample, with handles for where it starts, ends and loops. `peaks`: 0 to 1, left to right. */
export function Waveform({ name, peaks, track, handles, at, state, onMove, onDone }: {
  name: string;
  peaks: number[];
  track: number;
  handles: { name: string; at: number; text: string }[]; // start, end, then any others
  at?: () => number | undefined; // where it's playing
  state?: { text: string; action?: ReactNode }; // instead of the wave: loading, missing, empty
  onMove: (handle: number, at: number) => void;
  onDone?: (handle: number) => void;
}) {
  const box = useRef<HTMLDivElement>(null), head = useRef<HTMLElement>(null), held = useRef<number | null>(null);
  useFrame(() => {
    const p = at?.();
    if (head.current) {
      head.current.style.display = p === undefined ? "none" : "";
      head.current.style.left = `${(p ?? 0) * 100}%`;
    }
  });
  if (state) return <div className="waveform none"><p className="dim">{state.text}</p>{state.action}</div>;
  const paint = trackPaint(track);
  const place = (e: PointerEvent) => {
    const r = box.current!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
  };
  const [from, to] = [handles[0]?.at ?? 0, handles[1]?.at ?? 1];
  return (
    <div ref={box} className="waveform" style={trackVars(track)}>
      <Drawing label={`${name}, waveform`} draw={(c, w, h) => {
        for (let x = 0; x < w; x += 2) {
          const f = x / w, tall = Math.max(1, (peaks[Math.floor(f * peaks.length)] ?? 0) * (h - 6));
          c.fillStyle = f >= from && f <= to ? paint.colour : paint.rest.fill;
          c.fillRect(x, (h - tall) / 2, 1.25, tall);
        }
      }} />
      <i ref={head} className="playhead" />
      {handles.map((k, i) => (
        <div key={k.name} className={"handle" + (i === 1 ? " end" : "")} role="slider" tabIndex={0} style={{ left: `${k.at * 100}%`, "--row": i } as Record<string, string | number>}
          aria-label={`${name}: ${k.name}`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(k.at * 100)} aria-valuetext={k.text}
          onPointerDown={(e) => { held.current = i; e.currentTarget.setPointerCapture(e.pointerId); }}
          onPointerMove={(e) => held.current === i && onMove(i, place(e))}
          onPointerUp={() => { held.current = null; onDone?.(i); }}
          onKeyDown={(e) => {
            const v = keyed(e.key, e.shiftKey, k.at);
            if (v === undefined) return;
            e.preventDefault();
            onMove(i, v);
            onDone?.(i);
          }}>
          <span aria-hidden>{k.name}</span>
        </div>
      ))}
    </div>
  );
}
