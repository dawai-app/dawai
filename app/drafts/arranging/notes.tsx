// Mock-up: the note editor. The same one in an open track and below Clips. A piano roll, or steps for drums.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  Button, Choices, Drawing, Field, Heading, Knob, List, Notice, Popover, Row, colours, drawPlace, drawPlayhead, drawSelected, letters, trackPaint, trackVars, useFrame, type Note, type Person,
} from "../../look/index.ts";
import { GridMenu, stepOf, type Grid } from "../../views/grid.tsx";
import { Stretch, useWide } from "../../views/timeline.ts";
import { snapTo, stepLong } from "./grid.tsx";
import type { Bar, Clip, Track } from "./song.ts";
import { drawBars } from "./timeline.tsx";

export interface N extends Note { id: string; waiting?: "new" | "going" }
export interface AgentNote { who: Person; what: string; when: string; act: "Cancel" | "Undo" }
const ROW = 12, STRIP = 36, KEYS = 34, HEADS = 60, // where the keys or the drums' names are, left of the first beat
  NAMES = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"], BLACK = [1, 3, 6, 8, 10];
const key = (p: number) => `${NAMES[((p % 12) + 12) % 12]}${Math.floor(p / 12) - 1}`, near = (n: number) => Math.round(n * 960) / 960;
const clamp = (n: number, a: number, b: number) => Math.max(a, Math.min(b, n));
let made = 0;
export const withIds = (notes: Note[], up = 0): N[] => notes.map((n) => ({ ...n, pitch: n.pitch + up, id: "x" + ++made }));

/** Puts notes down. One with the same start and pitch as another takes its place. */
const lay = (all: N[], down: N[]) => { const ids = new Set(down.map((n) => n.id)), at = new Set(down.map((n) => `${near(n.at)} ${n.pitch}`)); return [...all.filter((n) => !ids.has(n.id) && !at.has(`${near(n.at)} ${n.pitch}`)), ...down]; };

export function NoteEditor({ track, clip, first, bars, range, beat, grid, setGrid, inSong, agent, onAgent, extra, pickFirst, panel }: {
  track: Track; clip: Clip; first: N[]; bars: Bar[]; range: () => [number, number]; beat: () => number; grid: Grid; setGrid: (g: Grid) => void;
  inSong?: boolean; agent?: AgentNote; onAgent?: (did: string) => void; extra?: ReactNode; pickFirst?: number; panel?: string;
}) {
  const drums = track.rows, pad = drums ? HEADS : KEYS, [notes, setNotes] = useState(first), [loop, setLoop] = useState(clip.loop), [picked, pick] = useState<string[]>(() => first.slice(0, pickFirst ?? 0).map((n) => n.id));
  const [said, say] = useState<string>(), [, look] = useState(0), past = useRef<N[][]>([]), lane = useRef<HTMLDivElement>(null), place = useRef<{ at: number; pitch: number }>(undefined);
  const draft = useRef<N[]>(undefined), boxed = useRef<{ x: number; y: number; w: number; h: number }>(undefined), heard = useRef<{ pitch: number; until: number }>(undefined), lastLong = useRef<number>(undefined);
  const origin = clip.at - clip.from, end = clip.at + clip.long, bar = bars.findLast((b) => b.at <= clip.at + 0.001) ?? bars[0]!;
  const middle = useMemo(() => { const p = first.map((n) => n.pitch); return first.length ? (Math.min(...p) + Math.max(...p)) / 2 : 60; }, [first]), top = useRef<number>(undefined);
  const size = () => ({ w: lane.current?.clientWidth ?? 800, h: (lane.current?.clientHeight ?? 210) - STRIP }), px = () => { const [a, b] = range(); return (size().w - pad) / (b - a); };
  const rowH = () => (drums ? clamp(size().h / drums.length, 30, 48) : ROW), high = () => { const rows = size().h / ROW; if (top.current === undefined) top.current = clamp(Math.round(middle + rows / 2), rows, 127); return top.current; };
  const yOf = (p: number) => (drums ? (drums.length - 1 - p) * rowH() : (high() - p) * ROW), pitchAt = (y: number) => (drums ? clamp(drums.length - 1 - Math.floor(y / rowH()), 0, drums.length - 1) : clamp(high() - Math.floor(y / ROW), 0, 127));
  const [line] = useState(() => new Stretch(() => [], range()));
  useWide(lane, line);
  const step = () => { const s = drums && grid.by === "zoom" ? (grid.triplets ? 0.5 / 3 : 0.25) : stepOf(grid, px()); return s; }, snap = (b: number, free = false, down = false) => snapTo(b, free ? 0 : step(), bars, down);
  const inLoop = (b: number) => (((b - origin) % loop) + loop) % loop, turn = (b: number) => origin + Math.floor((b - origin) / loop + 1e-9) * loop; // which repeat, and where in it
  const change = (next: N[]) => { past.current.push(notes); setNotes(next); }, undo = () => { const was = past.current.pop(); if (was) setNotes(was); };
  const chosen = notes.filter((n) => picked.includes(n.id)), some = chosen.length ? chosen : notes, live = () => draft.current ?? notes;
  // Yours is heard at once, and what's needed of theirs comes with it.
  const forward = (now: N[]) => { setNotes(now.filter((n) => n.waiting !== "going").map((n) => ({ ...n, waiting: undefined }))); onAgent?.("forward"); };
  const hear = (pitch: number) => { heard.current = { pitch, until: performance.now() + 250 }; };

  const hit = (b: number, p: number) => { const at = inLoop(b); return notes.findLast((n) => n.pitch === p && at >= n.at - 0.001 && at < n.at + Math.max(n.long, 7 / px())); };
  const drag = (e: React.PointerEvent, move: (m: PointerEvent) => void, done?: (d?: N[]) => void) => {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const go = (m: PointerEvent) => { move(m); look((n) => n + 1); };
    const stop = (keep: boolean) => { el.removeEventListener("pointermove", go); el.removeEventListener("pointerup", up); removeEventListener("keydown", esc, true); const d = draft.current; draft.current = undefined; boxed.current = undefined; if (keep) { if (d) change(d); done?.(d); } look((n) => n + 1); };
    const up = () => stop(true), esc = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); stop(false); } };
    el.addEventListener("pointermove", go);
    el.addEventListener("pointerup", up);
    addEventListener("keydown", esc, true);
  };

  const press = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button) return;
    const r = e.currentTarget.getBoundingClientRect(), beatOf = (x: number) => range()[0] + (x - r.left - pad) / px(), b = beatOf(e.clientX), y = e.clientY - r.top;
    place.current = undefined;
    if (y > size().h) return velocity(e, r, beatOf);
    const p = pitchAt(y);
    if (e.clientX - r.left < pad) return hear(p);
    if (b < clip.at || b >= end) return say("A new one-bar clip would start here, with this note.");
    if (drums) {
      const s = step(), wide = stepLong(s, bars, b), there = (x: number) => { const at = inLoop(snap(x, false, true)); return { at, near: notes.filter((n) => n.pitch === p && Math.abs(n.at - at) <= wide / 2 + 0.001 || n.pitch === p && Math.abs(n.at - at - loop) <= wide / 2) }; };
      const clear = there(b).near.length > 0;
      const paint = (x: number) => { const t = there(x), now = live(); if (clear) draft.current = now.filter((n) => !t.near.some((k) => k.id === n.id)); else if (!now.some((n) => n.pitch === p && Math.abs(n.at - t.at) < wide / 2)) draft.current = [...now, { id: "x" + ++made, at: near(t.at), long: Math.min(wide, 0.25), pitch: p, loud: 0.75 }]; };
      place.current = { at: snap(b, false, true), pitch: p };
      pick([]);
      paint(b);
      if (!clear) hear(p);
      return drag(e, (m) => paint(clamp(beatOf(m.clientX), clip.at, end - 0.01)));
    }
    if (e.shiftKey) {
      const x0 = e.clientX - r.left, base = picked;
      return drag(e, (m) => {
        const x1 = m.clientX - r.left, y1 = m.clientY - r.top, area = { x: Math.min(x0, x1), y: Math.min(y, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y) };
        boxed.current = area;
        const a = range()[0] + (area.x - pad) / px(), z = a + area.w / px(), hi = pitchAt(area.y), lo = pitchAt(area.y + area.h), base0 = turn(b);
        pick([...new Set([...base, ...notes.filter((n) => n.pitch >= lo && n.pitch <= hi && base0 + n.at < z && base0 + n.at + n.long > a).map((n) => n.id)])]);
      });
    }
    const n = hit(b, p);
    if (!n) {
      if (picked.length) return pick([]);
      const start = snap(b, e.metaKey, true), id = "x" + ++made, fresh: N = { id, at: near(inLoop(start)), long: lastLong.current ?? stepLong(step(), bars, start), pitch: p, loud: 0.75 };
      draft.current = lay(notes, [fresh]);
      hear(p);
      look((k) => k + 1);
      return drag(e, (m) => { const to = snap(beatOf(m.clientX), m.metaKey), long = near(to - start); if (m.clientX - e.clientX > 5 && long > 0) { lastLong.current = long; draft.current = lay(notes, [{ ...fresh, long }]); } }, () => pick([id]));
    }
    if (n.waiting === "going") return say("Moss takes this note away at bar 7. Cancel it above to keep the note.");
    const list = picked.includes(n.id) ? picked : [n.id], group = notes.filter((k) => list.includes(k.id)), home = turn(b), from = b - home - n.at, last = n.at + n.long - (b - home);
    const kind = last * px() < 6 ? "end" : from * px() < 5 && n.long * px() > 16 ? "start" : "move";
    pick(list);
    hear(n.pitch);
    drag(e, (m) => {
      const x = beatOf(m.clientX), sideways = Math.abs(m.clientX - e.clientX) > 4;
      if (kind === "end") { const by = near(snap(x, m.metaKey) - (home + n.at + n.long)); draft.current = lay(notes, group.map((k) => ({ ...k, long: Math.max(1 / 32, near(k.long + by)) }))); lastLong.current = Math.max(1 / 32, near(n.long + by)); return; }
      if (kind === "start") { const by = clamp(near(snap(x, m.metaKey) - (home + n.at)), -n.at, n.long - 1 / 32); draft.current = lay(notes, group.map((k) => ({ ...k, at: near(k.at + by), long: Math.max(1 / 32, near(k.long - by)) }))); return; }
      const by = sideways ? clamp(near(snap(home + n.at + x - b, m.metaKey) - home - n.at), -Math.min(...group.map((k) => k.at)), loop - Math.max(...group.map((k) => k.at)) - 1 / 32) : 0;
      const up = clamp(pitchAt(m.clientY - r.top) - p, -Math.min(...group.map((k) => k.pitch)), 127 - Math.max(...group.map((k) => k.pitch)));
      if (up && heard.current?.pitch !== n.pitch + up) hear(n.pitch + up);
      if (by || up) draft.current = lay(notes, group.map((k) => ({ ...k, at: near(k.at + by), pitch: k.pitch + up, waiting: undefined }))); else draft.current = undefined;
    }, (d) => { if (d && group.some((k) => k.waiting)) forward(d); });
  };

  const velocity = (e: React.PointerEvent<HTMLDivElement>, r: DOMRect, beatOf: (x: number) => number) => {
    const row = place.current?.pitch, held = [...picked], loudAt = (y: number) => clamp(1 - (y - r.top - size().h - 2) / (STRIP - 4), 1 / 127, 1);
    const paint = (m: { clientX: number; clientY: number }) => {
      const at = inLoop(beatOf(m.clientX)), under = live().filter((n) => Math.abs(n.at - at) * px() < 6 && (row === undefined || !drums || n.pitch === row)), first = under[0];
      if (!first) return;
      const mine = under.some((n) => held.includes(n.id)), by = loudAt(m.clientY) - (under.find((n) => held.includes(n.id)) ?? first).loud;
      draft.current = live().map((n) => (mine ? held.includes(n.id) : under.includes(n)) ? { ...n, loud: clamp(mine ? n.loud + by : loudAt(m.clientY), 1 / 127, 1) } : n);
    };
    paint(e);
    drag(e, paint);
  };

  const keys = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).matches("input, select")) return;
    const cmd = e.metaKey || e.ctrlKey, side = { ArrowLeft: -1, ArrowRight: 1 }[e.key] ?? 0, up = { ArrowUp: 1, ArrowDown: -1 }[e.key] ?? 0, s = step();
    const at = place.current ?? { at: clip.at, pitch: drums ? drums.length - 1 : Math.round(middle) }, one = stepLong(s, bars, at.at);
    if (cmd && e.key === "z") undo();
    else if (cmd && e.key === "a") pick(notes.map((n) => n.id));
    else if (cmd && e.key === "d" && chosen.length) { const a = Math.min(...chosen.map((n) => n.at)), by = Math.max(one, near(Math.max(...chosen.map((n) => n.at + n.long)) - a)), copies = chosen.map((n) => ({ ...n, id: "x" + ++made, at: near(n.at + by) })).filter((n) => n.at < loop); change(lay(notes, copies)); pick(copies.map((n) => n.id)); }
    else if (cmd && up) change(notes.map((n) => (picked.includes(n.id) ? { ...n, loud: clamp(n.loud + (up * 5) / 127, 1 / 127, 1) } : n)));
    else if (e.key === "Delete" || e.key === "Backspace") { change(notes.filter((n) => !picked.includes(n.id))); pick([]); }
    else if (e.key === "Escape") { if (!picked.length && !place.current) return; pick([]); place.current = undefined; }
    else if (e.key === "Enter") { const fresh: N = { id: "x" + ++made, at: near(inLoop(at.at)), long: drums ? Math.min(one, 0.25) : lastLong.current ?? one, pitch: at.pitch, loud: 0.75 }, there = hit(at.at, at.pitch); if (there && drums) change(notes.filter((n) => n !== there)); else if (there) pick([there.id]); else { change(lay(notes, [fresh])); pick([fresh.id]); hear(at.pitch); } }
    else if (e.altKey && e.shiftKey && side && chosen.length) change(notes.map((n) => (picked.includes(n.id) ? { ...n, long: Math.max(1 / 32, near(n.long + side * one)) } : n)));
    else if (e.altKey && (side || up) && chosen.length) {
      const by = clamp(side * one, -Math.min(...chosen.map((n) => n.at)), loop - Math.max(...chosen.map((n) => n.at)) - 1 / 32), max = drums ? drums.length - 1 : 127;
      if (chosen.some((n) => n.pitch + up < 0 || n.pitch + up > max)) return;
      const next = lay(notes, chosen.map((n) => ({ ...n, at: near(n.at + by), pitch: n.pitch + up, waiting: undefined })));
      change(next);
      if (chosen.some((n) => n.waiting)) forward(next);
      place.current = { at: near(at.at + by), pitch: at.pitch + up };
      if (up) hear(chosen[0]!.pitch + up);
    } else if (side || up) {
      const next = place.current ? { at: clamp(side ? snap(at.at + side * one) : at.at, clip.at, end - 0.01), pitch: clamp(at.pitch + up, 0, drums ? drums.length - 1 : 127) } : at, n = hit(next.at, next.pitch);
      place.current = next;
      if (e.shiftKey) { if (n) pick([...new Set([...picked, n.id])]); } else pick(n ? [n.id] : []);
      if (!drums) { if (next.pitch > high() - 1) top.current = next.pitch + 1; const rows = Math.floor(size().h / ROW); if (next.pitch < high() - rows + 1) top.current = next.pitch + rows - 1; }
    } else return;
    look((n) => n + 1);
    e.preventDefault();
    e.stopPropagation();
  };
  // Up and down goes through the pitches, then the page. A scroll that began on the page keeps moving the page.
  useEffect(() => {
    let last = -1e9, ours = false;
    const wheel = (w: WheelEvent) => {
      const begins = w.timeStamp - last > 180, over = lane.current?.contains(w.target as globalThis.Node);
      last = w.timeStamp;
      if (begins) ours = !!over;
      if (!over || !ours || drums || w.ctrlKey || w.metaKey || Math.abs(w.deltaX) > Math.abs(w.deltaY)) return;
      const next = clamp(high() - w.deltaY / ROW, size().h / ROW - 1, 127);
      if (next === top.current) return void (ours = false);
      top.current = next;
      w.preventDefault();
    };
    document.addEventListener("wheel", wheel, { passive: false, capture: true });
    return () => document.removeEventListener("wheel", wheel, { capture: true });
  }, []);
  useFrame(() => { if (heard.current && performance.now() > heard.current.until) heard.current = undefined; });

  // Note tools. Each starts from the notes as they were when its panel opened.
  const before = useRef<N[]>(undefined), [swing, setSwing] = useState(0.5), [of, setOf] = useState<"1/8" | "1/16">("1/16"), [canUndo, undoable] = useState(false), [semis, setSemis] = useState("0"), [loose, setLoose] = useState(0.2);
  const each = (f: (n: N) => N, from = notes) => from.map((n) => (some.some((k) => k.id === n.id) ? f(n) : n));
  // Swing: how far through its pair the second note sits. 50 % is straight. Whole numbers only, so a swung note is never exactly a triplet, and triplets can stay.
  const swung = (v: number, pair = of) => {
    const to = Math.round(clamp(v, 0.5, 0.7) * 100) / 100, unit = pair === "1/8" ? 0.5 : 0.25;
    setSwing(to); setOf(pair); before.current ??= notes;
    setNotes(each((n) => {
      const i = Math.round(n.at / unit), third = n.at * 6, triplet = Math.abs(third - Math.round(third)) < 0.003 && Math.round(third) % 3 !== 0;
      return triplet || Math.abs(n.at - i * unit) > unit * 0.42 ? n : { ...n, at: near(i % 2 ? (i - 1 + 2 * to) * unit : i * unit) };
    }, before.current));
  };
  /** Puts moved notes down. Where two land on one place the longer stays, and it says how many went. */
  const settle = (next: N[], did: string) => {
    const kept = next.filter((n, i) => !next.some((k, j) => j !== i && k.pitch === n.pitch && Math.abs(k.at - n.at) < 0.0005 && (k.long > n.long || (k.long === n.long && j < i)))), gone = next.length - kept.length;
    change(kept);
    say(gone ? `${did} ${some.length} note${some.length === 1 ? "" : "s"}. ${gone === 1 ? "1 landed on another and was" : `${gone} landed on others and were`} removed.` : undefined);
    undoable(gone > 0);
  };
  const reverse = () => { const long = (n: N) => Math.max(0.25, n.long), from = chosen.length ? Math.min(...some.map((n) => n.at)) : 0, to = chosen.length ? Math.max(...some.map((n) => n.at + long(n))) : loop; settle(each((n) => ({ ...n, at: Math.max(0, near(from + to - n.at - long(n))) })), "Reversed"); };
  const snapped = () => { const s = stepLong(step(), bars, clip.at); settle(each((n) => ({ ...n, at: near(Math.round(n.at / s) * s) % loop })), "Snapped"); };
  const shift = (by: number) => { if (some.some((n) => n.pitch + by > 127 || n.pitch + by < 0)) return undoable(false), say(`Some notes would be too ${by > 0 ? "high" : "low"}. Nothing was changed.`); change(each((n) => ({ ...n, pitch: n.pitch + by }))); if (top.current !== undefined) top.current = clamp(top.current + by, 20, 127); };
  const none = !notes.length, about = chosen.length ? `${chosen.length} selected notes` : "every note";
  const tools = (
    <>
      <Popover small button="Swing" label="Swing"><Heading>Swing</Heading><Knob name="Amount" value={(swing - 0.5) / 0.2} text={`${Math.round(swing * 100)} %`} start={0} onTurn={(v) => swung(0.5 + v * 0.2)} /><Choices label="Which notes" options={["1/8", "1/16"] as const} value={of} onChoose={(v) => swung(swing, v)} /><p className="dim">Moves the second of each pair later. 50 % is straight. Triplets stay. On {about}.</p></Popover>
      <Popover small button="Humanise" label="Humanise"><Heading>Humanise</Heading><Knob name="How much" value={loose} text={`${Math.round(loose * 100)} %`} start={0.2} onTurn={setLoose} /><p className="dim">Moves timing and velocity a little, by chance. On {about}.</p><Button small onPress={() => { before.current ??= notes; setNotes(each((n) => ({ ...n, at: Math.max(0, near(n.at + (Math.random() - 0.5) * loose * 0.2)), loud: clamp(n.loud + (Math.random() - 0.5) * loose, 0.05, 1) }), before.current)); }}>Try again</Button></Popover>
      {!drums && <Popover small button="Transpose" label="Transpose"><Heading>Transpose</Heading><Field label="By" unit="semitones" value={semis} onChange={setSemis} onEnter={() => shift(Number(semis) || 0)} /><p className="dim">On {about}. Enter moves them.</p></Popover>}
      <Button small disabled={none} onPress={reverse}>Reverse</Button>
      {!drums && <Button small disabled={none} onPress={() => shift(12)}>Octave up</Button>}
      {!drums && <Button small disabled={none} onPress={() => shift(-12)}>Octave down</Button>}
      <Button small disabled={none || grid.by === "off"} title={grid.by === "off" ? "The grid is off" : undefined} onPress={snapped}>Snap to grid</Button>
      <Button small>Turn into a sample</Button>
    </>
  );
  const loopField = <span className="loop-field"><Field label="Loop" unit={loop / bar.long === 1 ? "bar" : "bars"} value={String(+(loop / bar.long).toFixed(2))} onChange={(v) => { const n = Number(v); if (n > 0 && n <= 64) setLoop(n * bar.long); }} /></span>;
  const strip = agent && <div className="agent-row"><List label="An agent’s change here"><Row flat who={agent.who} what={agent.what} when={agent.when} actions={[{ name: agent.act, label: `${agent.act}: ${agent.what}`, onPress: () => onAgent?.(agent.act) }]} /></List></div>;
  const p = place.current, there = p && hit(p.at, p.pitch), where = p ? `${drums ? drums[drums.length - 1 - p.pitch] : key(p.pitch)}, beat ${+(p.at - bar.at + 1).toFixed(2)}${there ? `, velocity ${Math.round(there.loud * 127)}` : ", empty"}` : "";
  const roll = (
    <div ref={lane} className={"lane notes edit" + (inSong ? " lined-up" : "")} style={{ "--pad": pad + "px", "--tall": drums ? drums.length * 44 + STRIP + "px" : "252px" } as React.CSSProperties} role="application" tabIndex={0} aria-label={`${clip.name}, ${notes.length} notes. Arrows move the place, Enter adds`} onPointerDown={press} onKeyDown={keys}
      onPointerMove={(e) => { const r = e.currentTarget.getBoundingClientRect(), b = range()[0] + (e.clientX - r.left - pad) / px(), y = e.clientY - r.top, n = !drums && y < size().h ? hit(b, pitchAt(y)) : undefined; e.currentTarget.style.cursor = y > size().h ? "ns-resize" : n && (n.at + n.long - inLoop(b)) * px() < 6 ? "ew-resize" : ""; }}
      onDoubleClick={(e) => { if (drums) return; const r = e.currentTarget.getBoundingClientRect(), n = hit(range()[0] + (e.clientX - r.left - pad) / px(), pitchAt(e.clientY - r.top)); if (n) { change(notes.filter((k) => k !== n)); pick([]); } }}>
      <span className="spoken" role="status">{where}</span>
      <Drawing draw={(c, w, h) => drawRoll(c, w, h, { track, clip, notes: live(), loop, origin, end, bars, range: range(), at: beat(), picked, place: place.current && { ...place.current, long: stepLong(step(), bars, place.current.at) }, step: drums ? step() : 0, yOf, rowH: rowH(), top: high(), heard: heard.current?.pitch, boxed: boxed.current })} />
    </div>
  );
  // Closing a tool's panel leaves one undo. Escape puts everything back.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const shut = (e: Event) => { if ((e as ToggleEvent).newState === "closed" && before.current) { past.current.push(before.current); before.current = undefined; setSwing(0.5); } };
    box.current?.addEventListener("toggle", shut, true); // it doesn't bubble
    if (panel) [...box.current!.querySelectorAll("button")].find((b) => b.textContent === panel)?.click();
    const el = box.current;
    return () => el?.removeEventListener("toggle", shut, true);
  }, []);
  const escape = (e: React.KeyboardEvent) => { if (e.key === "Escape" && before.current) { setNotes(before.current); before.current = undefined; setSwing(0.5); } };
  const toolbar = <div className="tools" ref={box} onKeyDown={escape}>{tools}{!inSong && <><span className="gap" /><GridMenu grid={grid} onGrid={setGrid} line={line} /></>}</div>;
  const note = said && <Notice actions={canUndo ? [{ name: "Undo", onPress: () => { undo(); say(undefined); undoable(false); } }] : [{ name: "Close", onPress: () => say(undefined) }]}>{said}</Notice>;
  if (inSong) return <div className="pair-row note-row"><div><h3>{drums ? "Steps" : "Notes"}</h3><div className="with-tools">{loopField}</div>{toolbar}<div className="with-tools apart"><Button small>Copy to Clips</Button></div></div><div className="stacked">{strip}{roll}</div>{note}</div>;
  return (
    <section className="editor mine" aria-label={`${track.name} editor`} style={trackVars(track.colour)}>
      <div className="bar">{extra}<span>{clip.name}</span>{loopField}<span className="gap" /><Button>Put in the song</Button></div>
      {toolbar}{strip}{roll}{note}
    </section>
  );
}

function drawRoll(c: CanvasRenderingContext2D, w: number, h: number, { track, clip, notes, loop, origin, end, bars, range: [from, to], at, picked, place, step, yOf, rowH, top, heard, boxed }: {
  track: Track; clip: Clip; notes: N[]; loop: number; origin: number; end: number; bars: Bar[]; range: [number, number]; at: number; picked: string[]; place?: { at: number; pitch: number; long: number }; step: number | "bar";
  yOf: (p: number) => number; rowH: number; top: number; heard?: number; boxed?: { x: number; y: number; w: number; h: number };
}) {
  const pad = track.rows ? HEADS : KEYS, roll = h - STRIP, beat = (w - pad) / (to - from), x = (b: number) => pad + (b - from) * beat, paint = trackPaint(track.colour), drums = track.rows;
  c.save();
  c.beginPath(); c.rect(0, 0, w, roll); c.clip();
  c.fillStyle = colours.ink;
  if (drums) drums.forEach((_, i) => { c.globalAlpha = i % 2 ? 0.03 : 0.06; c.fillRect(0, i * rowH, w, rowH); });
  else for (let p = Math.ceil(top); p > top - roll / ROW - 1; p--) { if (BLACK.includes(((p % 12) + 12) % 12)) { c.globalAlpha = 0.05; c.fillRect(0, yOf(p), w, ROW); } if (p % 12 === 0) { c.globalAlpha = 0.12; c.fillRect(0, yOf(p) + ROW - 1, w, 1); } }
  c.globalAlpha = 1;
  c.save(); c.translate(pad, 0); drawBars(c, w - pad, roll, bars, { from, to }); c.restore();
  const s = typeof step === "number" ? step : 0;
  if (drums && s * beat >= 7) for (const b of bars) for (let q = 0; q < b.long - 0.001; q += s) { const a = b.at + q; if (a < clip.at - 0.001 || a >= end || a > to || a + s < from) continue; c.fillStyle = colours.ink; c.globalAlpha = Math.abs(q % 1) < 0.01 ? 0.13 : 0.06; for (let i = 0; i < drums.length; i++) c.fillRect(x(a) + 1, i * rowH + 3, s * beat - 2, rowH - 6); }
  c.globalAlpha = 1;
  c.save(); c.beginPath(); c.rect(pad - 2, 0, w, roll); c.clip();
  const strip: { x: number; loud: number; on: boolean; mine: boolean }[] = [];
  for (let k = Math.max(0, Math.floor((from - origin) / loop)); origin + k * loop < Math.min(end, to); k++) {
    const base = origin + k * loop;
    if (base > clip.at + 0.01) { c.fillStyle = colours.dim; c.globalAlpha = 0.5; c.fillRect(x(base), 0, 1, roll); c.globalAlpha = 1; }
    for (const n of notes) {
      if (n.at >= loop) continue;
      const a = base + n.at, z = Math.min(a + n.long, base + loop, end);
      if (a < clip.at - 0.001 || a >= end || z <= from || a > to) continue;
      const on = at >= a && at < z && n.waiting !== "new", mine = picked.includes(n.id), box = { x: x(a), y: yOf(n.pitch) + (drums ? 3 : 1), w: Math.max(drums ? 5 : 3, (z - a) * beat - 1), h: (drums ? rowH - 6 : ROW - 2) };
      if (a >= from) strip.push({ x: x(a), loud: n.loud, on, mine: mine || (!!drums && place?.pitch === n.pitch) });
      c.globalAlpha = n.waiting === "new" ? 0.45 : 0.6 + 0.4 * n.loud;
      c.fillStyle = on ? paint.colour : paint.editor.note;
      c.fillRect(box.x, box.y, box.w, box.h);
      c.globalAlpha = 1;
      if (n.waiting) { c.strokeStyle = n.waiting === "new" ? paint.colour : colours.ink; c.lineWidth = 1.5; c.setLineDash([3, 2]); c.strokeRect(box.x - 0.5, box.y - 0.5, box.w + 1, box.h + 1); c.setLineDash([]); }
      if (mine) drawSelected(c, { x: box.x - 2, y: box.y - 2, w: Math.max(8, box.w + 4), h: box.h + 4 });
    }
  }
  c.restore();
  // Outside the clip there's nothing to edit.
  c.fillStyle = colours.ground; c.globalAlpha = 0.7;
  if (clip.at > from) c.fillRect(pad, 0, x(clip.at) - pad, roll);
  if (end < to) c.fillRect(x(end), 0, w - x(end), roll);
  c.globalAlpha = 1;
  if (boxed) { c.fillStyle = colours.ink; c.globalAlpha = 0.1; c.fillRect(boxed.x, boxed.y, boxed.w, boxed.h); c.globalAlpha = 1; c.strokeStyle = colours.ink; c.lineWidth = 1; c.strokeRect(boxed.x + 0.5, boxed.y + 0.5, boxed.w, boxed.h); }
  if (place) drawPlace(c, { x: x(place.at) + 1, y: yOf(place.pitch) + (drums ? 3 : 1), w: Math.max(6, place.long * beat - 2), h: (drums ? rowH - 6 : ROW - 2) });
  c.font = `${letters.normal} 12px ${letters.font}`;
  if (drums) drums.forEach((name, i) => { c.fillStyle = heard === drums.length - 1 - i ? colours.ink : colours.raised; c.fillRect(0, i * rowH + 1, pad - 3, rowH - 2); c.fillStyle = heard === drums.length - 1 - i ? colours.dark : colours.ink; c.fillText(name, 7, i * rowH + rowH / 2 + 4); });
  else {
    c.fillStyle = colours.well; c.fillRect(0, 0, KEYS, roll);
    for (let p = Math.ceil(top); p > top - roll / ROW - 1; p--) {
      const black = BLACK.includes(((p % 12) + 12) % 12);
      c.fillStyle = heard === p ? colours.ink : black ? colours.ground : colours.raised;
      c.fillRect(0, yOf(p) + 0.5, black ? KEYS - 12 : KEYS - 2, ROW - 1);
    }
    c.fillStyle = colours.ink;
    for (let p = Math.ceil(top); p > top - roll / ROW - 1; p--) if (p % 12 === 0) { c.fillStyle = heard === p ? colours.dark : colours.ink; c.fillText(key(p), 5, yOf(p) + 10.5); }
  }
  c.restore();
  // Velocity, one bar for each note.
  c.fillStyle = colours.line; c.fillRect(0, roll, w, 1);
  const anyMine = strip.some((v) => v.mine);
  for (const v of strip.sort((a, b) => Number(a.mine) - Number(b.mine))) {
    const tall = Math.max(2, v.loud * (STRIP - 6));
    c.globalAlpha = anyMine && !v.mine ? 0.4 : 1;
    c.fillStyle = v.on ? paint.colour : v.mine && !drums ? colours.ink : paint.editor.note;
    c.fillRect(v.x, h - tall - 1, 4, tall);
  }
  c.globalAlpha = 1;
  c.fillStyle = colours.well; c.fillRect(0, roll + 1, pad - 1, STRIP);
  c.font = `${letters.normal} 12px ${letters.font}`;
  c.fillStyle = colours.dim; c.fillText(drums ? "Velocity" : "Vel", 5, roll + 22);
  if (at >= from && at <= to) drawPlayhead(c, x(at), 0, h);
}
