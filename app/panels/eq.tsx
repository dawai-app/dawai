// The EQ's panel: its curve, with a point for the low cut and for each band. A drag turns the same settings as the knobs do.
import { useRef } from "react";
import { middle, Shape, type Point, type Spot } from "../look/index.ts";
import { EQ, eqDb, eqValues, type EqId } from "../link/eq.ts";
import type { PanelPart } from "../views/panel.ts";
import type { Setting } from "../views/model.ts";
import "./eq.css";

const POINTS: { db?: EqId; at: EqId; name?: string }[] = [
  { at: "low_cut" }, { db: "low", at: "low_at" }, { db: "low_mid", at: "low_mid_at" }, { db: "high_mid", at: "high_mid_at" }, { db: "high", at: "high_at" },
];
/** Along the drawing: 20 Hz to 20 kHz, going by times. And up it: -15 to +15 dB. */
const across = (hz: number) => Math.log(hz / 20) / Math.log(1000);
const up = (db: number) => 0.5 + db / 30;
const MARKS = [{ x: across(100), text: "100 Hz" }, { x: across(1000), text: "1 kHz" }, { x: across(10000), text: "10 kHz" }, { y: 0.5, text: "0 dB" }];

// Where a cable swings it, the middle of that.
const heard = (s: Setting) => { const swing = s.cabled?.at(); return swing ? middle(swing) : s.at?.() ?? s.live ?? s.value; };
const line = (at: (id: EqId) => number): Point[] => {
  const v = eqValues(at);
  return Array.from({ length: 241 }, (_, i) => ({ x: i / 240, y: up(eqDb(v, 20 * 1000 ** (i / 240))) }));
};

export default function Eq({ colour, node, turn, together, reset }: PanelPart) {
  const sent = useRef(new Map<number, number>()); // what this drag has turned, by the setting's place
  const place = (id: EqId) => node.settings.findIndex((s) => s.id === id), setting = (id: EqId) => node.settings[place(id)];
  if (!(Object.keys(EQ) as EqId[]).every(setting)) return null;
  const left = (id: EqId) => setting(id)!.value, now = (id: EqId) => heard(setting(id)!);
  const moved = () => (Object.keys(EQ) as EqId[]).some((id) => Math.abs(now(id) - left(id)) > 0.001);
  const values = eqValues(left), band = (p: (typeof POINTS)[number]) => setting(p.db ?? p.at)!, opens = (id: EqId) => setting(id)!.read?.opens;
  const points: Spot[] = POINTS.map((p) => ({
    id: p.at, name: band(p).name, x: across(values[p.at]),
    roundX: acrossRound(p.at),
    ...(p.db ? { y: up(values[p.db]), roundY: setting(p.db)!.round, text: `${setting(p.at)!.text}, ${band(p).text}`, opens: `${opens(p.at)}, ${opens(p.db as EqId)}` } : { text: band(p).text, opens: opens(p.at), only: "across" }),
  }));

  /** A pitch's round values, along the drawing and not along its knob. */
  function acrossRound(id: EqId) {
    const [low, high] = EQ[id], round = setting(id)!.round;
    return round && ((x: number, way?: 1 | -1) => across(low * (high / low) ** round(Math.max(0, Math.min(1, Math.log((20 * 1000 ** x) / low) / Math.log(high / low))), way)));
  }
  // A drag turns both at once, so they're one change and one step to undo.
  function move(id: string, x: number, y: number, round?: boolean) {
    const p = POINTS.find((o) => o.at === id)!, [low, high] = EQ[p.at];
    const wanted: [EqId, number][] = [[p.at, Math.max(0, Math.min(1, Math.log((20 * 1000 ** x) / low) / Math.log(high / low)))], ...(p.db ? [[p.db, y] as [EqId, number]] : [])];
    // Only what the hand has moved: the other one keeps its automation.
    for (const [key, to] of wanted) if (sent.current.has(place(key)) || Math.abs(to - left(key)) > (round ? 1e-6 : 0.0005)) sent.current.set(place(key), to);
    together(() => sent.current.forEach((to, i) => turn(i, to)));
  }
  /** "400 Hz", "−3 dB", or both with a comma. A number with a sign or in dB is how much. */
  function type(id: string, text: string) {
    const p = POINTS.find((o) => o.at === id)!, turns: [number, number, number][] = [];
    for (const part of text.split(",").map((t) => t.trim()).filter(Boolean)) {
      const key = p.db && /db|^[+\-−]/i.test(part) ? p.db : p.at, s = setting(key)!, is = s.read?.(part, s.text);
      if (!is) return;
      if ("wrong" in is) return is.wrong;
      turns.push([place(key), is.at, is.exact]);
    }
    together(() => turns.forEach(([i, at, exact]) => turn(i, at, exact)));
  }
  /** Delete and double-click: the point's settings back to where they started. */
  function back(id: string) {
    const p = POINTS.find((o) => o.at === id)!;
    reset(() => [p.at, ...(p.db ? [p.db] : [])].forEach((key) => { const s = setting(key)!; if (s.start !== undefined && (s.value !== s.start || s.at?.() !== undefined)) turn(place(key), s.start); }));
  }

  return (
    // What a hand has turned is forgotten when it lets go, and when a new one begins. `onDone` says nothing of a drag or a held
    // key that ends where it began, or with Escape.
    <div className="eq-panel" data-watch={node.settings.find((s) => s.cabled)?.cabled!.of} data-off={node.off || undefined} onPointerDownCapture={() => sent.current.clear()} onPointerUp={() => sent.current.clear()} onKeyUp={() => sent.current.clear()}>
      <Shape label={node.name} track={colour} level={0.5} marks={MARKS} points={points}
        line={() => line(now)} left={() => (moved() ? line(left) : undefined)} moves={() => (Object.keys(EQ) as EqId[]).flatMap((id) => [now(id), left(id)])}
        onMove={move} onType={type} onReset={back} />
    </div>
  );
}
