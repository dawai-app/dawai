// Mock-up: automation lanes and stutter fills in an open track. Both sit on the timeline, under the notes.
import { useRef, useState } from "react";
import { Actions, ActionsAt, Button, Choices, Drawing, Field, List, Notice, Row, colours, drawPlace, drawPlayhead, drawSelected, letters, mix, trackPaint, type MenuItem } from "../../look/index.ts";
import { moss } from "../../gallery/song.ts";
import { stepOf, type Grid } from "../../views/grid.tsx";
import { snapTo, stepLong } from "./grid.tsx";
import type { Bar, Clip, Track } from "./song.ts";
import { drawBars } from "./timeline.tsx";

const ask = new URLSearchParams(location.search), state = ask.get("auto") ?? "usual";
const clamp = (n: number, a = 0, b = 1) => Math.max(a, Math.min(b, n)), near = (n: number) => Math.round(n * 960) / 960;
const TOP = 22; // room for the words above a line

interface Point { id: string; at: number; v: number; then: "line" | "hold" }
interface Curve { song: Point[]; clip?: Point[] }
/** `song` is only given below Clips: a clip has its own bars there, so the song's line needs other ones. */
interface Where { track: Track; clip?: Clip; bars: Bar[]; range: () => [number, number]; beat: () => number; grid: Grid; song?: { bars: Bar[]; range: () => [number, number]; beat: () => number } }
const TICK = 1 / 960;
let made = 0;
const pts = (...list: [number, number, ("hold" | "line")?][]): Point[] => list.map(([at, v, then = "line"]) => ({ id: "p" + ++made, at, v, then }));
const hz = (v: number) => { const f = 40 * 400 ** v; return f > 999 ? `${(f / 1000).toFixed(1)} kHz` : `${Math.round(f)} Hz`; }, percent = (v: number) => `${Math.round(v * 100)} %`, db = (v: number) => (v < 0.01 ? "off" : `${(v * 36 - 30).toFixed(1)} dB`);
const SETTINGS: { group: string; name: string; text: (v: number) => string; shared?: boolean }[] = [
  { group: "Track", name: "Level", text: db }, { group: "Track", name: "Pan", text: (v) => (Math.abs(v - 0.5) < 0.01 ? "middle" : `${Math.round(Math.abs(v - 0.5) * 200)} % ${v < 0.5 ? "left" : "right"}`) }, { group: "Track", name: "Mute", text: (v) => (v > 0.5 ? "on" : "off") },
  { group: "Saw", name: "Saw: Shape", text: percent }, { group: "Filter", name: "Filter: Cutoff", text: hz }, { group: "Filter", name: "Filter: Reso", text: percent }, { group: "Drive", name: "Drive: Amount", text: db },
  { group: "Sends", name: "Reverb: Level", text: db },
  ...["Energy", "Dirt", "Space"].map((name) => ({ group: "Shared by the whole song", name, text: percent, shared: true })), { group: "Shared by the whole song", name: "Master limiter: Push", text: db, shared: true },
];
/** What a line says at a place. Before its first point it's the first value, and after its last, the last. */
function valueAt(points: Point[], at: number) {
  const i = points.findLastIndex((p) => p.at <= at + 1e-6), a = points[i], b = points[i + 1];
  if (!a) return points[0]?.v ?? STORED;
  return !b || a.then === "hold" ? a.v : a.v + ((b.v - a.v) * (at - a.at)) / (b.at - a.at);
}
/** The other end of a sudden jump: two points one tick apart. They look and act like one upright line. */
const partner = (all: Point[], p: Point) => all.find((k) => k.id !== p.id && Math.abs(k.at - p.at) < 1.5 * TICK);
/** Puts one point down. On another's place, the two make a jump. If there's a jump there already, it takes the nearer end's place. */
function land(rest: Point[], p: Point, from: number): Point[] {
  const there = rest.filter((k) => Math.abs(k.at - p.at) < 1.5 * TICK), k = there[0];
  if (!k) return [...rest, p];
  if (there.length > 1) { const gone = from < p.at ? there[0]! : there[1]!; return [...rest.filter((q) => q !== gone), { ...p, at: gone.at }]; }
  return from < k.at && k.at > 0 ? [...rest, { ...p, at: near(k.at - TICK) }] : k.at > 0 ? [...rest.filter((q) => q !== k), { ...k, at: near(p.at - TICK) }, p] : [...rest, { ...p, at: TICK }];
}
/** The number a person types, turned into a value, whatever the setting's own words are. */
function typed(text: string, say: (v: number) => string) {
  const read = (t: string) => parseFloat(t.replace("−", "-")) * (/k/i.test(t) ? 1000 : 1), want = read(text);
  if (Number.isNaN(want)) return;
  let best = 0, off = Infinity;
  for (let i = 0; i <= 1000; i++) { const d = Math.abs(read(say(i / 1000)) - want); if (d < off) [best, off] = [i / 1000, d]; }
  return best;
}
/** In order. The first end of a jump holds until the second. */
const sorted = (p: Point[]) => [...p].sort((a, b) => a.at - b.at).map((k, i, all) => (all[i + 1] && all[i + 1]!.at - k.at < 1.5 * TICK ? { ...k, then: "hold" as const } : k));
/** Takes points away. If a jump loses its second end, the first goes on to the next point as that one did. */
const without = (all: Point[], ids: string[]) => all.filter((p) => !ids.includes(p.id)).map((p) => { const q = partner(all, p); return q && q.at > p.at && ids.includes(q.id) ? { ...p, then: q.then } : p; });
const STORED = 0.5; // what the knob says, for a setting with no line

export function Automation(w: Where) {
  const [curves, set] = useState<Record<string, Curve>>(() : Record<string, Curve> => state === "empty" ? {} : {
    "Filter: Cutoff": { song: pts([0, 0.35], [8, 0.35], [16, 0.5], [20 - TICK, 0.42], [20, 0.8], [24, 0.9, "hold"], [32, 0.4], [60, 0.6]), clip: state === "clip" ? pts([0, 0.2], [4, 0.75], [8, 0.3], [12, 0.8], [15.9, 0.2]) : undefined },
    Energy: { song: pts([0, 0.2, "hold"], [16, 0.2], [24, 0.85], [32, 0.35]) },
  });
  const [lanes, setLanes] = useState(state === "empty" ? ["Filter: Cutoff"] : ["Filter: Cutoff", "Energy"]);
  const pickFor = (now: string | undefined, choose: (name: string) => void): MenuItem[] => {
    const has = SETTINGS.filter((s) => curves[s.name]?.song.length || curves[s.name]?.clip), item = (s: (typeof SETTINGS)[number], heading?: string): MenuItem => ({ name: s.name, ticked: s.name === now, heading, onPress: () => choose(s.name) });
    return [...has.map((s, i) => item(s, i ? undefined : "Has automation")), ...SETTINGS.filter((s) => !has.includes(s)).map((s, i, all) => item(s, all[i - 1]?.group === s.group ? undefined : s.group))];
  };
  const lane = (name: string, i: number) => <Lane key={i + name} {...w} name={name} curve={curves[name] ?? { song: [] }} title={i === 0} setCurve={(c) => set({ ...curves, [name]: c })} menu={pickFor(name, (to) => setLanes(lanes.map((l, k) => (k === i ? to : l))))} onClose={w.song ? undefined : () => setLanes(lanes.filter((_, k) => k !== i))} />;
  if (w.song) return lane(lanes[0]!, 0);
  return (
    <>
      {lanes.map(lane)}
      <div className="pair-row"><div className="lane-head"><Actions small button="Add lane" label="Add a lane" items={pickFor(undefined, (to) => setLanes([...lanes, to]))} /></div><span /></div>
    </>
  );
}

function Lane({ track, clip, song, grid, name, curve, title, setCurve, menu, onClose, ...clips }: Where & { name: string; curve: Curve; title: boolean; setCurve: (c: Curve) => void; menu: MenuItem[]; onClose?: () => void }) {
  const setting = SETTINGS.find((s) => s.name === name)!, first = name === "Filter: Cutoff";
  const [edits, setEdits] = useState<"Song" | "Clip">(curve.clip ? "Clip" : "Song"), [picked, pick] = useState<string[]>([]), [held, hold] = useState(first && state === "held" ? 0.62 : undefined), [at, menuAt] = useState<{ x: number; y: number }>(), [, look] = useState(0);
  const [shut, close] = useState(false), lane = useRef<HTMLDivElement>(null), draft = useRef<Point[]>(undefined), place = useRef<number>(undefined), grabbed = useRef<string>(undefined), past = useRef<Curve[]>([]);
  const { bars, range, beat } = song && (edits === "Song" || setting.shared) ? song : clips, [typing, type] = useState<string>();
  const onClip = edits === "Clip" && !!clip && !setting.shared, origin = onClip ? clip.at - clip.from : 0, loop = onClip ? clip.loop : Infinity, points = (onClip ? curve.clip : curve.song) ?? [];
  const px = () => { const [a, b] = range(); return (lane.current?.clientWidth ?? 800) / (b - a); }, tall = () => (lane.current?.clientHeight ?? 88) - TOP - 6;
  const step = () => stepOf(grid, px()), y = (v: number) => TOP + (1 - v) * tall(), into = (b: number) => (loop === Infinity ? b : (((b - origin) % loop) + loop) % loop), live = () => draft.current ?? points;
  const save = (p: Point[]) => { past.current.push(curve); setCurve(onClip ? { ...curve, clip: sorted(p) } : { ...curve, song: sorted(p) }); };
  const inClip = (b: number) => !onClip || (b >= clip.at && b < clip.at + clip.long);

  /** Moves points: sideways with the other end of any jump, up and down on their own. `to` is where the later end of the grabbed one goes. */
  const shifted = (from: Point[], list: string[], id: string, to: number | undefined, up: number) => {
    const g = from.find((k) => k.id === id)!, lead = Math.max(g.at, partner(from, g)?.at ?? 0), by = to === undefined ? 0 : to - lead;
    const pulled = by ? from.filter((k) => list.includes(k.id) || list.includes(partner(from, k)?.id ?? "")) : from.filter((k) => list.includes(k.id)), rest = from.filter((k) => !pulled.includes(k));
    const now = pulled.map((k) => ({ ...k, at: Math.max(0, near(k.at + by)), v: list.includes(k.id) ? clamp(k.v + up) : k.v }));
    return sorted(!by ? [...rest, ...now] : now.length === 1 ? land(rest, now[0]!, g.at) : [...rest.filter((k) => !now.some((q) => Math.abs(q.at - k.at) < TICK * 1.5)), ...now]);
  };
  const press = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button) return;
    const el = e.currentTarget, r = el.getBoundingClientRect(), beatOf = (m: { clientX: number }) => range()[0] + (m.clientX - r.left) / px(), valueOf = (m: { clientY: number }) => clamp(1 - (m.clientY - r.top - TOP) / tall()), b = beatOf(e);
    if (!inClip(b)) return;
    place.current = undefined;
    const base = b - into(b), over = e.clientY - r.top, hit = points.find((p) => Math.hypot((base + p.at - b) * px(), y(p.v) - over) < 9);
    // The upright of a jump, between its ends: takes hold of both, and only goes sideways.
    const upright = hit ? undefined : points.find((p, i) => { const q = points[i + 1]; return q && partner(points, p) === q && Math.abs(base + q.at - b) * px() < 6 && over > Math.min(y(p.v), y(q.v)) && over < Math.max(y(p.v), y(q.v)); });
    let last = near(into(b)), drawn: Point[] = [];
    const p: Point = hit ?? upright ?? { id: "p" + ++made, at: near(into(snapTo(b, e.metaKey ? 0 : step(), bars))), v: valueOf(e), then: "line" };
    const free = e.altKey, start = hit || upright || free ? points : sorted(land(points, p, into(b))), list = upright ? [p.id, partner(points, p)!.id] : picked.includes(p.id) && !(picked.length === 2 && picked.includes(partner(points, p)?.id ?? "")) ? picked : [p.id]; // an end of a jump moves up and down by itself
    if (!free) { pick(list); grabbed.current = p.id; draft.current = start; }
    look((n) => n + 1);
    el.setPointerCapture(e.pointerId);
    const go = (m: PointerEvent) => {
      const v = valueOf(m), here = clamp(beatOf(m), onClip ? base : 0, onClip ? base + loop - 0.01 : 1e9);
      if (free) {
        const now = near(into(here));
        if (drawn.length && Math.abs(now - last) * px() < 5) return;
        const [l, h] = [Math.min(last, now), Math.max(last, now)];
        drawn = [...drawn.filter((k) => k.at === last || k.at < l || k.at > h), { id: "p" + ++made, at: now, v, then: "line" }];
        last = now;
        // The line outside the stroke stays as it was: its old value is kept just before and just after.
        const lo = Math.min(...drawn.map((k) => k.at)), hi = Math.max(...drawn.map((k) => k.at)), after = points.findLast((k) => k.at <= hi)?.then ?? "line";
        draft.current = sorted([...points.filter((k) => k.at < lo - TICK || k.at > hi + TICK), ...(lo > 0 ? [{ id: "before", at: near(lo - TICK), v: valueAt(points, lo - TICK), then: "line" as const }] : []), ...drawn, { id: "after", at: near(hi + TICK), v: valueAt(points, hi + TICK), then: after }]);
      }
      else draft.current = shifted(start, list, p.id, Math.abs(m.clientX - e.clientX) > 4 ? near(snapTo(here, m.metaKey ? 0 : step(), bars) - base) : undefined, upright ? 0 : v - p.v);
      look((n) => n + 1);
    };
    const stop = (keep: boolean) => { el.removeEventListener("pointermove", go); el.removeEventListener("pointerup", up); removeEventListener("keydown", esc, true); const d = draft.current; draft.current = undefined; grabbed.current = undefined; if (keep && d) save(d); look((n) => n + 1); };
    const up = () => { if (free) draft.current = draft.current?.map((k) => (k.id === "before" || k.id === "after" ? { ...k, id: "p" + ++made } : k)); stop(true); }, esc = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); stop(false); } };
    el.addEventListener("pointermove", go);
    el.addEventListener("pointerup", up);
    addEventListener("keydown", esc, true);
  };
  const keys = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).matches("input")) return;
    const side = { ArrowLeft: -1, ArrowRight: 1 }[e.key] ?? 0, up = { ArrowUp: 1, ArrowDown: -1 }[e.key] ?? 0, cmd = e.metaKey || e.ctrlKey, one = stepLong(step(), bars, place.current ?? range()[0]);
    if (e.altKey && (side || up) && picked.length) { const g = points.find((p) => p.id === picked[0])!; save(shifted(points, picked, g.id, side ? Math.max(0, near(Math.max(g.at, partner(points, g)?.at ?? 0) + side * one)) : undefined, up * 0.05)); }
    else if (e.key === "Enter" && picked.length && !cmd) type("");
    else if (cmd && e.key === "z") { const was = past.current.pop(); if (was) setCurve(was); }
    else if (cmd && e.key === "Enter" && picked.length) { const r = lane.current!.getBoundingClientRect(); menuAt({ x: r.left + 40, y: r.bottom }); }
    else if (side) {
      // From point to point.
      const now = points.find((p) => p.id === picked[0])?.at ?? into(range()[0]) - (side > 0 ? 0.01 : -0.01), next = side > 0 ? points.find((p) => p.at > now) : points.findLast((p) => p.at < now);
      if (next) { pick(e.shiftKey ? [...picked, next.id] : [next.id]); place.current = undefined; }
    } else if (e.key === "Enter" && !picked.length) { const b = into(snapTo(beat(), step(), bars)), p: Point = { id: "p" + ++made, at: near(b), v: valueAt(points, b), then: "line" }; save([...points.filter((k) => k.at !== p.at), p]); pick([p.id]); }
    else if ((e.key === "Delete" || e.key === "Backspace") && picked.length) { save(without(points, picked)); pick([]); }
    else if (e.key === "Escape" && picked.length) pick([]);
    else return;
    look((n) => n + 1);
    e.preventDefault();
    e.stopPropagation();
  };
  // Recording: the line grows behind the playhead for as long as the knob is held.
  const recording = first && state === "recording", from = 17.5;
  const one = points.find((p) => p.id === picked[0]), says = one ? `${setting.text(one.v)}, beat ${+(one.at + 1).toFixed(2)}${partner(points, one) ? `, a jump ${partner(points, one)!.at > one.at ? "to" : "from"} ${setting.text(partner(points, one)!.v)}` : ""}` : "", clipWins = !!curve.clip && !onClip && !song;
  const mover = held !== undefined ? "Held by you" : first && state === "ramp" ? "Ramp by Moss" : first && state === "player" ? "Player: Restless" : undefined;
  const pointMenu: MenuItem[] = one ? [
    { name: "Straight to the next", ticked: one.then === "line", onPress: () => save(points.map((p) => (picked.includes(p.id) ? { ...p, then: "line" } : p))) }, { name: "Hold until the next", ticked: one.then === "hold", onPress: () => save(points.map((p) => (picked.includes(p.id) ? { ...p, then: "hold" } : p))) },
    { name: "Type a value…", keys: "Enter", heading: "And", onPress: () => type("") }, { name: "Delete", keys: "Delete", onPress: () => { save(without(points, picked)); pick([]); } },
  ] : [];
  return (
    <div className="pair-row lane-row">
      <div className="lane-head">
        {title && <h3>Automation</h3>}
        <span className="line-up"><Actions small button={<span className="lane-name">{name}</span>} label="Which setting this lane shows" items={menu} />{onClose && <Button small kind="quiet" label={`Close ${name}`} onPress={onClose}>Close</Button>}</span>
        {clip && !setting.shared && (curve.clip || curve.song.length > 0) && <Choices label={`Which ${name} line to edit`} options={["Song", "Clip"] as const} value={edits} onChoose={(v) => { setEdits(v); pick([]); if (v === "Clip" && !curve.clip) setCurve({ ...curve, clip: [] }); }} />}
      </div>
      <div className="stacked">
      {first && state === "waiting" && <div className="agent-row"><List label="An agent’s change here"><Row flat who={moss} what="Filter: Cutoff rises to 8.0 kHz, bars 6 to 8" when="in 1 bar" actions={[{ name: "Cancel", label: "Cancel: Filter: Cutoff rises", onPress: () => {} }]} /></List></div>}
      <div className="over">
      {mover && <div className="mover"><span>{mover}: {setting.text(held ?? (state === "ramp" ? 0.4 : 0.7))}</span>{held !== undefined && <Button small onPress={() => hold(undefined)}>Back to automation</Button>}</div>}
      {typing !== undefined && one && <div className="type-value" onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); type(undefined); lane.current?.focus(); } }}><Field label="Value" value={typing} onChange={type} onEnter={() => { const v = typed(typing, setting.text); if (v !== undefined) save(points.map((p) => (picked.includes(p.id) ? { ...p, v } : p))); type(undefined); lane.current?.focus(); }} /></div>}
      <div ref={lane} className="lane edit auto" role="application" tabIndex={0} aria-label={`${name} automation, ${points.length} points. Left and right go from point to point, Enter adds one`} onPointerDown={press} onKeyDown={keys}
        onDoubleClick={() => { if (picked.length) { save(without(points, picked)); pick([]); } }}
        onContextMenu={(e) => { e.preventDefault(); if (picked.length) menuAt({ x: e.clientX, y: e.clientY }); }}>
        <span className="spoken" role="status">{says}</span>
        <Drawing draw={(c, w, h) => {
          const [a, z] = range(), beatW = w / (z - a), x = (b: number) => (b - a) * beatW, { colour, tint } = setting.shared ? { colour: colours.dim, tint: mix(colours.dim, colours.ground, 0.16) } : trackPaint(track.colour), at = beat(); // a shared one belongs to no track
          drawBars(c, w, h, bars, { from: a, to: z });
          const line = (list: Point[], base: number, l: number, r: number, faint: boolean) => {
            if (!list.length || r <= l) return;
            c.save(); c.beginPath(); c.rect(x(l), 0, x(r) - x(l), h); c.clip();
            c.beginPath();
            c.moveTo(x(l), y(valueAt(list, l - base)));
            list.forEach((p, i) => { const b = base + p.at; if (b < l || b > r) return; if (list[i - 1]?.then === "hold") c.lineTo(x(b), y(list[i - 1]!.v)); c.lineTo(x(b), y(p.v)); });
            c.lineTo(x(r), y(valueAt(list, r - base - 0.0001)));
            c.strokeStyle = faint ? mix(colour, colours.well, 0.35) : mix(colour, colours.well, 0.8);
            c.lineWidth = faint ? 1.5 : 2;
            c.stroke();
            if (!faint) { c.lineTo(x(r), h); c.lineTo(x(l), h); c.fillStyle = tint; c.globalAlpha = 0.6; c.fill(); c.globalAlpha = 1; }
            c.restore();
          };
          const mine = live(), over = !!mover;
          if (onClip) {
            if (!song) line(curve.song, 0, a, z, true); // below Clips a clip has no place in the song, so there is nothing to compare
            if (clip.at > a) { c.fillStyle = colours.ground; c.globalAlpha = 0.6; c.fillRect(0, 0, x(clip.at), h); c.globalAlpha = 1; }
            if (clip.at + clip.long < z) { c.fillStyle = colours.ground; c.globalAlpha = 0.6; c.fillRect(x(clip.at + clip.long), 0, w, h); c.globalAlpha = 1; }
            for (let b = origin; b < Math.min(z, clip.at + clip.long); b += loop) line(mine, b, Math.max(a, clip.at, b), Math.min(z, clip.at + clip.long, b + loop), over);
          } else {
            const l = clipWins ? clip!.at : z, r = clipWins ? clip!.at + clip!.long : z;
            line(mine, 0, a, Math.min(z, Math.max(a, l)), over);
            if (clipWins) { line(mine, 0, Math.max(a, l), Math.min(z, r), true); line(mine, 0, Math.min(z, r), z, over); for (let b = clip!.at - clip!.from; b < Math.min(z, r); b += clip!.loop) line(curve.clip!, b, Math.max(a, l, b), Math.min(z, r, b + clip!.loop), false); }
          }
          for (let b = onClip ? origin : 0; b < z; b += loop) {
            for (const p of mine) {
              const q = b + p.at; if (q < a - 0.2 || q > z || (onClip && (q < clip.at || q >= clip.at + clip.long)) || (recording && q > from && q < at)) continue;
              c.fillStyle = over ? colours.edge : colours.ink;
              c.beginPath(); c.arc(x(q), y(p.v), 4, 0, 7); c.fill();
              if (picked.includes(p.id)) drawSelected(c, { x: x(q) - 8, y: y(p.v) - 8, w: 16, h: 16 });
            }
            if (loop === Infinity) break;
          }
          c.font = `${letters.normal} 12px ${letters.font}`;
          const label = (text: string, l: number, t: number, strong = false) => { if (strong) c.font = `${letters.strong} 12px ${letters.font}`; const wide = c.measureText(text).width + 12; const left = clamp(l, 0, w - wide); c.fillStyle = colours.well; c.fillRect(left, t, wide, 18); c.fillStyle = strong && recording ? colours.alarm : colours.ink; c.fillText(text, left + 6, t + 13); c.font = `${letters.normal} 12px ${letters.font}`; };
          if (recording) {
            c.fillStyle = colours.well; c.fillRect(x(from), TOP - 2, x(at) - x(from), h);
            c.beginPath();
            for (let q = from; q <= at; q += 0.05) { const v = 0.55 + 0.3 * Math.sin((q - from) * 2.4); if (q === from) c.moveTo(x(q), y(v)); else c.lineTo(x(q), y(v)); }
            c.strokeStyle = colour; c.lineWidth = 2.5; c.stroke();
            label("Recording", x(at) - 76, 2, true);
          }
          if (held !== undefined || mover) {
            const v = held ?? (state === "ramp" ? 0.4 : 0.7), to = held !== undefined ? w : x(at);
            c.strokeStyle = colours.ink; c.lineWidth = 2; c.beginPath(); c.moveTo(x(at), y(v)); c.lineTo(to, y(v)); c.stroke();
            if (state === "ramp") { c.setLineDash([5, 4]); c.beginPath(); c.moveTo(x(at), y(v)); c.lineTo(x(at + 8), y(0.9)); c.stroke(); c.setLineDash([]); }
          }
          if (first && state === "waiting") { c.setLineDash([5, 4]); c.strokeStyle = colour; c.lineWidth = 2; c.beginPath(); c.moveTo(x(20), y(0.45)); c.lineTo(x(24), y(0.88)); c.lineTo(x(32), y(0.88)); c.stroke(); c.setLineDash([]); }
          if (clipWins && clip!.at < z) label("The clip’s line plays here", Math.max(0, x(clip!.at)) + 2, 2);
          if (!mine.length && !recording) { c.fillStyle = colours.dim; c.fillText(onClip ? "This clip has no line of its own. Click to start one." : "Nothing is automated yet. Turn a knob while recording moves, or draw here.", 8, h / 2 + 4); }
          const g = mine.find((p) => p.id === (grabbed.current ?? picked[0]));
          if (g) { const base = onClip ? origin + Math.max(0, Math.floor((a - origin) / loop)) * loop : 0; label(setting.text(g.v), x(base + g.at) + 12, clamp(y(g.v) - 9, 2, h - 20)); }
          if (place.current !== undefined) drawPlace(c, { x: x(place.current), y: 4, w: 10, h: h - 8 });
          drawPlayhead(c, x(at), 0, h);
        }} />
      </div>
      </div>
      </div>
      {first && state === "recorded" && !shut && <Notice actions={[{ name: "Undo", onPress: () => close(true) }, { name: "Show it", onPress: () => close(true) }]}>Recorded 1 setting, bars 5–6.</Notice>}
      {at && <ActionsAt at={at} label="Point" items={pointMenu} onClose={() => menuAt(undefined)} />}
    </div>
  );
}

/* ---- Stutter fills ---- */

const RATES = [["1/4", 1], ["1/8", 0.5], ["1/16", 0.25], ["1/32", 0.125]] as const;
interface Fill { id: string; at: number; long: number; row: number; fresh?: boolean } // `fresh`: it grabs again, though it touches the one before

export function Fills({ track, bars, range, beat, grid, song }: Where) {
  const FILL = song ? 48 : 24; // there is room for bigger rows below Clips
  const [fills, set] = useState<Fill[]>(state === "empty" ? [] : [{ id: "f1", at: 14, long: 1, row: 1 }, { id: "f2", at: 15, long: 1, row: 2 }, { id: "f3", at: 16, long: 1, row: 3 }, { id: "f4", at: 20, long: 1, row: 2 }, { id: "f5", at: 21, long: 1, row: 2, fresh: true }]);
  const [picked, pick] = useState<string[]>([]), [said, say] = useState<string>(), [, look] = useState(0), lane = useRef<HTMLDivElement>(null), draft = useRef<Fill[]>(undefined), place = useRef<{ at: number; row: number }>(undefined), past = useRef<Fill[][]>([]);
  const px = () => { const [a, b] = range(); return (lane.current?.clientWidth ?? 800) / (b - a); }, step = () => stepOf(grid, px());
  /** Only one at a time: a new one takes the place of what's under it. */
  const put = (all: Fill[], f: Fill) => [...all.filter((k) => k.id !== f.id).flatMap((k) => { const end = k.at + k.long, stop = f.at + f.long; if (end <= f.at || k.at >= stop) return [k]; return [...(k.at < f.at ? [{ ...k, long: f.at - k.at }] : []), ...(end > stop ? [{ ...k, id: k.id + "x" + ++made, at: stop, long: end - stop }] : [])]; }), f].sort((a, b) => a.at - b.at);
  const save = (f: Fill[]) => { past.current.push(fills); if (!fills.length && f.length) say(`Added a Stutter to ${track.name}.`); set(f); };
  const press = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button) return;
    const el = e.currentTarget, r = el.getBoundingClientRect(), beatOf = (m: { clientX: number }) => range()[0] + (m.clientX - r.left) / px(), rowOf = (m: { clientY: number }) => clamp(Math.floor((m.clientY - r.top) / FILL), 0, 3), b = beatOf(e), row = rowOf(e), hit = fills.find((f) => f.row === row && b >= f.at && b < f.at + f.long);
    place.current = undefined;
    const start = snapTo(b, e.metaKey ? 0 : step(), bars, true), one = Math.max(RATES[row]![1], stepLong(step(), bars, b)), f: Fill = hit ?? { id: "f" + ++made, at: start, long: one, row };
    const kind = !hit ? "end" : (hit.at + hit.long - b) * px() < 7 ? "end" : (b - hit.at) * px() < 7 ? "start" : "move";
    pick([f.id]);
    if (!hit) draft.current = put(fills, f);
    el.setPointerCapture(e.pointerId);
    const go = (m: PointerEvent) => {
      const to = snapTo(beatOf(m), m.metaKey ? 0 : step(), bars), end = f.at + f.long;
      if (hit && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 4) return;
      draft.current = put(fills, kind === "end" ? { ...f, long: Math.max(0.125, near(to - f.at)) } : kind === "start" ? { ...f, at: Math.min(to, end - 0.125), long: Math.max(0.125, near(end - to)) } : { ...f, at: snapTo(f.at + beatOf(m) - b, m.metaKey ? 0 : step(), bars), row: rowOf(m) });
      look((n) => n + 1);
    };
    const stop = (keep: boolean) => { el.removeEventListener("pointermove", go); el.removeEventListener("pointerup", up); removeEventListener("keydown", esc, true); const d = draft.current; draft.current = undefined; if (keep && d) save(d); look((n) => n + 1); };
    const up = () => stop(true), esc = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); stop(false); } };
    el.addEventListener("pointermove", go);
    el.addEventListener("pointerup", up);
    addEventListener("keydown", esc, true);
    look((n) => n + 1);
  };
  const keys = (e: React.KeyboardEvent) => {
    const side = { ArrowLeft: -1, ArrowRight: 1 }[e.key] ?? 0, down = { ArrowUp: -1, ArrowDown: 1 }[e.key] ?? 0, cmd = e.metaKey || e.ctrlKey, p = place.current ?? { at: snapTo(range()[0], step(), bars), row: 2 }, one = stepLong(step(), bars, p.at), f = fills.find((k) => k.id === picked[0]);
    if (f && e.altKey && e.shiftKey && side) save(put(fills, { ...f, long: Math.max(0.125, near(f.long + side * one)) }));
    else if (f && e.altKey && (side || down)) { const next = { ...f, at: Math.max(0, near(f.at + side * one)), row: clamp(f.row + down, 0, 3) }; save(put(fills, next)); place.current = { at: next.at, row: next.row }; }
    else if (cmd && e.key === "z") { const was = past.current.pop(); if (was) set(was); }
    else if (cmd && e.key === "e" && f) { const at = p.at > f.at && p.at < f.at + f.long ? p.at : near(f.at + f.long / 2); save([...fills.filter((k) => k !== f), { ...f, long: near(at - f.at) }, { ...f, id: "f" + ++made, at, long: near(f.at + f.long - at), fresh: true }].sort((a, b) => a.at - b.at)); }
    else if (side || down) { const next = place.current ? { at: Math.max(0, near(p.at + side * one)), row: clamp(p.row + down, 0, 3) } : p; place.current = next; const on = fills.find((k) => k.row === next.row && next.at >= k.at && next.at < k.at + k.long); pick(on ? [on.id] : []); }
    else if (e.key === "Enter" && !f) { const made1 = { id: "f" + ++made, at: p.at, long: Math.max(one, RATES[p.row]![1]), row: p.row }; save(put(fills, made1)); pick([made1.id]); }
    else if ((e.key === "Delete" || e.key === "Backspace") && f) { save(fills.filter((k) => k !== f)); pick([]); }
    else if (e.key === "Escape" && (f || place.current)) { pick([]); place.current = undefined; }
    else return;
    look((n) => n + 1);
    e.preventDefault();
    e.stopPropagation();
  };
  const f = fills.find((k) => k.id === picked[0]);
  return (
    <div className="pair-row lane-row">
      <div className="lane-head"><h3>Stutter fills</h3><div className="rates">{RATES.map(([name]) => <span key={name} style={{ height: FILL }}>{name}</span>)}</div></div>
      <div ref={lane} className="lane edit fills-edit" style={{ height: FILL * 4 }} role="application" tabIndex={0} aria-label={`Stutter fills: ${fills.length || "none"}. Arrows move the place, Enter adds`} onPointerDown={press} onKeyDown={keys} onDoubleClick={() => { if (f) { save(fills.filter((k) => k !== f)); pick([]); } }}>
        <span className="spoken" role="status">{f ? `${RATES[f.row]![0]} fill, beat ${+(f.at + 1).toFixed(2)}, ${f.long} beats` : ""}</span>
        <Drawing draw={(c, w, h) => {
          const [a, z] = range(), beatW = w / (z - a), x = (b: number) => (b - a) * beatW, paint = trackPaint(track.colour), at = beat(), all = draft.current ?? fills;
          c.fillStyle = colours.ink;
          for (let i = 0; i < 4; i += 2) { c.globalAlpha = 0.05; c.fillRect(0, i * FILL, w, FILL); }
          c.globalAlpha = 1;
          drawBars(c, w, h, bars, { from: a, to: z });
          all.forEach((k, i) => {
            const before = all[i - 1], touches = before && Math.abs(before.at + before.long - k.at) < 0.001, joined = touches && !k.fresh, on = at >= k.at && at < k.at + k.long, colour = on ? paint.colour : paint.editor.note, slice = RATES[k.row]![1], t = k.row * FILL + 3;
            c.fillStyle = colour;
            for (let q = 0; q < k.long - 0.001; q += slice) { c.globalAlpha = 1 - (0.45 * q) / k.long; c.fillRect(x(k.at + q), t, Math.max(1, Math.min(slice, k.long - q) * beatW - 1), FILL - 6); }
            c.globalAlpha = 1;
            // One catch that goes on at another speed: an upright joins them.
            if (joined && before.row !== k.row) { c.fillStyle = colour; const up = Math.min(before.row, k.row) * FILL + 3, low = Math.max(before.row, k.row) * FILL + FILL - 3; c.fillRect(x(k.at) - 3, up, 5, low - up); }
            // A fresh grab starts with a pale edge.
            if (!joined) { c.fillStyle = colours.ink; c.fillRect(x(k.at), t, 2, FILL - 6); }
            if (picked.includes(k.id)) drawSelected(c, { x: x(k.at) - 2, y: t - 2, w: k.long * beatW + 3, h: FILL - 2 });
          });
          if (place.current) drawPlace(c, { x: x(place.current.at) + 1, y: place.current.row * FILL + 4, w: Math.max(6, stepLong(step(), bars, place.current.at) * beatW - 2), h: FILL - 8 });
          drawPlayhead(c, x(at), 0, h);
        }} />
      </div>
      {said && <Notice actions={[{ name: "Undo", onPress: () => { set([]); say(undefined); } }]}>{said}</Notice>}
    </div>
  );
}
