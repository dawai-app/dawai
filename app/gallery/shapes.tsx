// The shared shapes: an envelope, a filter, an EQ, and a sample that's cut into slices.
import { useRef, useState } from "react";
import { Shape, Waveform, type Point, type Spot } from "../look/index.ts";
import { beat } from "./song.ts";

const limit = (v: number, low = 0, high = 1) => Math.max(low, Math.min(high, v)), STEPS = Array.from({ length: 161 }, (_, i) => i / 160);
const time = (v: number) => { const s = 0.001 * 2000 ** v; return s < 1 ? `${Math.round(s * 1000)} ms` : `${s.toFixed(1)} s`; };
const hz = (v: number) => { const f = 20 * 1000 ** v; return f < 1000 ? `${Math.round(f)} Hz` : `${(f / 1000).toFixed(1)} kHz`; };
const useSteps = () => { const [n, set] = useState(0); return { done: () => set((o) => o + 1), said: <span className="dim">{`Steps to undo: ${n}`}</span> }; };

/** Each time has up to a third of the width, less the part where it holds. */
export function Envelope({ first = [0.25, 0.6, 0.55, 0.7] }: { first?: number[] }) {
  const [[a, d, s, r], set] = useState(first as [number, number, number, number]), { done, said } = useSteps();
  const third = 0.28, ax = a * third, dx = ax + d * third, hx = dx + 0.16, rx = hx + r * third;
  const fall = (from: Point, to: Point): Point[] => STEPS.filter((_, i) => i % 8 === 0).map((t) => ({ x: from.x + (to.x - from.x) * t, y: to.y + ((from.y - to.y) * (Math.exp(-4 * t) - Math.exp(-4))) / (1 - Math.exp(-4)) }));
  const points: Spot[] = [{ id: "a", name: "Attack", text: time(a), x: ax, y: 1, only: "across" }, { id: "d", name: "Decay", text: `${time(d)} to ${Math.round(s * 100)} %`, x: dx, y: s }, { id: "r", name: "Release", text: time(r), x: rx, y: 0, only: "across" }];
  return <div style={{ width: 420 }}>
    <Shape label="Loudness of each note" track={3} points={points} onDone={done} line={[{ x: 0, y: 0 }, { x: ax, y: 1 }, ...fall({ x: ax, y: 1 }, { x: dx, y: s }), ...fall({ x: hx, y: s }, { x: rx, y: 0 })]}
      onMove={(id, x, y) => set(id === "a" ? [limit(x / third), d, s, r] : id === "d" ? [a, limit((x - ax) / third), y, r] : [a, d, s, limit((x - hx) / third)])}
      onType={(id, text) => {
        const n = parseFloat(text.replace("−", "-"));
        if (Number.isNaN(n)) return "A time, such as 80 ms";
        if (text.includes("%") && !text.includes("s")) return id === "d" ? set([a, d, limit(n / 100), r]) : "A time, such as 80 ms";
        const v = limit(Math.log(Math.max(1, /\ds|\d s/.test(text) && !/ms/.test(text) ? n * 1000 : n)) / Math.log(2000));
        set(id === "a" ? [v, d, s, r] : id === "d" ? [a, v, s, r] : [a, d, s, v]);
      }} />{said}
  </div>;
}

const dB = (v: number) => limit(0.5 + v / 48);
const TONES = [{ x: 0.233, text: "100 Hz" }, { x: 0.566, text: "1 kHz" }, { x: 0.9, text: "10 kHz" }];
const low = (cut: number, reso: number): Point[] => STEPS.map((x) => { const r = 1000 ** (x - cut), q = 0.5 * 20 ** reso; return { x, y: dB(-10 * Math.log10((1 - r * r) ** 2 + (r / q) ** 2)) }; });

/** `moved`: an LFO has it somewhere else for now. */
export function Filter({ moved }: { moved?: boolean }) {
  const [[cut, reso], set] = useState([0.52, 0.45]), { done, said } = useSteps();
  return <div style={{ width: 420 }}><Shape label="Filter" track={3} marks={TONES} line={low(limit(cut! + (moved ? 0.12 : 0)), reso!)} left={moved ? low(cut!, reso!) : undefined} onDone={done}
    points={[{ id: "f", name: "Cutoff", text: `${hz(cut!)}, resonance ${Math.round(reso! * 100)} %`, x: cut!, y: 0.375 + reso! * 0.542 }]} onMove={(_, x, y) => set([x, limit((y - 0.375) / 0.542)])} />{said}</div>;
}

export function Eq() {
  const [bands, set] = useState([["Low cut", 0.12, 0], ["Low", 0.3, 5], ["Lower middle", 0.45, -7], ["Upper middle", 0.68, 3], ["High", 0.86, -3]] as [string, number, number][]), { done, said } = useSteps();
  const line = STEPS.map((x) => ({ x, y: dB(bands.reduce((sum, [name, at, gain]) => sum + (name === "Low cut" ? -10 * Math.log10(1 + 1000 ** (4 * (at - x))) : name === "Low" ? gain / (1 + Math.exp((x - at) * 40)) : name === "High" ? gain / (1 + Math.exp((at - x) * 40)) : gain * Math.exp(-(((x - at) / 0.07) ** 2))), 0)) }));
  return <div style={{ width: 420 }}><Shape label="EQ" track={3} level={0.5} marks={[...TONES, { y: 0.5, text: "0 dB" }]} line={line} onDone={done}
    points={bands.map(([name, at, gain], i) => ({ id: name, name, text: i ? `${hz(at)}, ${gain < 0 ? "−" : "+"}${Math.abs(gain).toFixed(1)} dB` : hz(at), x: at, y: i ? dB(gain) : 0.5, only: i ? undefined : "across" }))}
    onMove={(id, x, y) => set((o) => o.map((b) => (b[0] === id ? [id, x, (y - 0.5) * 48] : b)))} />{said}</div>;
}

export function Slices({ many }: { many?: boolean }) {
  const [cuts, set] = useState(() => Array.from({ length: many ? 63 : 7 }, (_, i) => ({ id: `s${i}`, at: (i + 1) / (many ? 64 : 8) }))), [next, count] = useState(100), { done, said } = useSteps();
  const refused = useRef(false), peaks = Array.from({ length: 320 }, (_, i) => Math.exp(-((i % 40) / 14)) * (0.55 + 0.45 * Math.abs(Math.sin(i * 1.7))));
  if (!many) Object.assign(window, { cuts: set, refuse: (yes: boolean) => (refused.current = yes) }); // for the tests: someone else changes them, or one is refused
  const put = (at: number) => {
    if (refused.current) return;
    set((o) => [...o, { id: `s${next}`, at }].sort((a, b) => a.at - b.at)); count(next + 1); done(); };
  return <div style={{ width: 460 }}><Waveform name={many ? "Break, 64 slices" : "Break"} track={2} peaks={peaks} at={() => (beat() / 8) % 1} onMove={() => {}}
    handles={[{ name: "Start", at: 0, text: "0 s" }, { name: "End", at: 1, text: "3.9 s" }]}
    cuts={{ list: cuts.map((c) => ({ ...c, text: `${(c.at * 3.9).toFixed(2)} s` })), onMove: (id, at) => set((o) => o.map((c) => (c.id === id ? { id, at } : c))), onDone: done, onAdd: put, onRemove: (id) => { set((o) => o.filter((c) => c.id !== id)); done(); } }} />{said}</div>;
}
