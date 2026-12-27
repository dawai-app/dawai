// The line in each device's small picture, drawn from where its knobs point, 0 to 1. A knob over Hz, ms, beats or a ratio
// goes by times, so where it points is already a logarithm. The ranges are the nodes' own, in crates/nodes/src/all.
// It shows which way a knob goes and roughly how far. It isn't a measurement.

export const WIDE = 100, HIGH = 36;
const TOP = 3, BASE = HIGH - TOP, MID = HIGH / 2, REACH = MID - TOP;

/** Where a knob points, 0 to 1. A choice or a whole number points at one of its steps. */
export type At = (setting: string) => number;

const limit = (v: number, low = -1, high = 1) => Math.max(low, Math.min(high, v));
const to = (from: number, until: number, v: number) => from + (until - from) * v;
const line = (points: [number, number][]) => points.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");
/** A line across the picture. `f` takes 0 to 1 from the left, and gives -1 at the foot to 1 at the top. */
const curve = (f: (x: number) => number, steps = 100) => line(Array.from({ length: steps + 1 }, (_, i) => [(i / steps) * WIDE, MID - limit(f(i / steps)) * REACH]));
/** The same "random" number each time, -1 to 1. */
const noise = (n: number) => { const x = Math.sin(n * 127.1) * 43758.5; return (x - Math.floor(x)) * 2 - 1; };
/** Upright lines from the foot, or from the middle for those that go both ways. */
const ticks = (all: [number, number][], from = BASE) => all.map(([x, h]) => `M${x.toFixed(1)} ${from}V${(from - h).toFixed(1)}`).join("");

const cycle = (t: number) => t - Math.floor(t);
/** One wave of each shape, at `t` waves along. */
const WAVES = {
  sine: (t: number) => Math.sin(2 * Math.PI * t),
  triangle: (t: number) => 1 - 4 * Math.abs(cycle(t + 0.25) - 0.5),
  saw: (t: number) => 2 * cycle(t + 0.5) - 1,
  square: (t: number, width = 0.5) => (cycle(t) < width ? 1 : -1),
};
const lfo = (at: At, waves: number) => curve((x) => [WAVES.sine, WAVES.triangle, WAVES.saw, WAVES.square][Math.round(at("shape") * 3)]!(x * waves + at("start")) * at("depth"), 200);

/** A frequency along the picture: 20 Hz at the left and 20 kHz at the right. */
const hz = (x: number) => 20 * 1000 ** x;
const db = (power: number) => 10 * Math.log10(power);
const tone = (dB: number) => limit((dB + 6) / 30);
/** A level in and a level out, from `floor` dB at the foot and the left to 0 at the top and the right. */
const transfer = (floor: number, f: (dB: number) => number) => curve((x) => (2 * (f(floor * (1 - x)) - floor)) / -floor - 1);

const BENDS: ((v: number) => number)[] = [
  (v) => Math.tanh(v),
  (v) => limit(v),
  (v) => Math.sin((v * Math.PI) / 2),
];

export const SHAPES: Record<string, (at: At) => string> = {
  saw: (at) => {
    const copies = 1 + Math.round(at("copies") * 6), apart = at("detune") * 0.2;
    return curve((x) => { let sum = 0; for (let i = 0; i < copies; i++) sum += WAVES.saw(x * 4 * (1 + (copies > 1 ? apart * (i / (copies - 1) - 0.5) : 0))); return sum / copies; }, 200);
  },
  tone: (at) => { const wave = [WAVES.sine, WAVES.triangle, WAVES.square][Math.round(at("wave") * 2)]!, width = to(0.05, 0.95, at("width")); return curve((x) => wave(x * 3, width), 200); },
  fm: (at) => { const ratio = 0.25 * 64 ** at("ratio"); return curve((x) => Math.sin(x * 4 * Math.PI + at("bite") * 4 * Math.sin(x * 4 * Math.PI * ratio)), 200); },
  noise: (at) => {
    const kind = Math.round(at("kind") * 2);
    if (kind === 2) return curve((x) => (Math.abs(noise(Math.round(x * 100))) > 0.85 ? noise(Math.round(x * 100) + 7) : 0));
    return curve((x) => { const i = Math.round(x * 100); return kind ? (noise(i) + noise(i - 1) + noise(i - 2) + noise(i - 3)) / 2.5 : noise(i); });
  },
  kick: (at) => { const tail = to(0.04, 0.7, at("tail")); return curve((x) => Math.sin(2 * Math.PI * (to(1.5, 6, at("tune")) * x + at("punch") * 5 * (1 - Math.exp(-x * 7)))) * Math.exp(-x / tail), 200); },
  metal_noise: (at) => { const decay = to(0.03, 0.8, at("decay")), fine = Math.round(to(40, 140, at("tone"))); return curve((x) => noise(Math.round(x * fine)) * Math.exp(-x / decay), 140); },
  pluck: (at) => {
    const decay = to(0.08, 1.2, at("decay")), where = to(0.05, 0.5, at("position"));
    return curve((x) => { let sum = 0; for (let n = 1; n <= 8; n++) sum += (Math.sin(n * Math.PI * where) / n ** to(2.6, 0.9, at("brightness"))) * Math.sin(2 * Math.PI * n * x * 4); return sum * 1.6 * Math.exp(-x / decay); }, 200);
  },
  grains: (at) => {
    const many = 2 + Math.round(at("density") * 6), size = to(0.04, 0.3, at("size"));
    const middles = Array.from({ length: many }, (_, i) => limit(at("place") + (i / many) * 0.5 + noise(i + 2) * at("scatter") * 0.5, 0, 1));
    return curve((x) => middles.reduce((sum, m) => sum + (Math.abs(x - m) < size / 2 ? Math.cos((Math.PI * (x - m)) / size) ** 2 : 0), 0) * Math.sin(x * 220), 300);
  },
  filter: (at) => {
    // As the filter itself has it: every 20 % of resonance doubles the peak.
    const kind = Math.round(at("kind") * 2), peak = 2 ** (at("resonance") * 5 - 1), cut = at("cutoff");
    return curve((x) => {
      const r = 1000 ** (x - cut), under = (1 - r * r) ** 2 + (r / peak) ** 2;
      return tone(db((kind === 0 ? 1 : kind === 1 ? (r / peak) ** 2 : r ** 4) / under));
    });
  },
  eq: (at) => {
    const gain = (s: string) => at(s) * 30 - 15, wide = (s: string) => 1 + at(s) * 47;
    const cut = 20 * 50 ** at("low_cut"), lows = 20 * 50 ** at("low_at"), highs = 1000 * 20 ** at("high_at");
    const bell = (f: number, side: string) => gain(side) * 2 ** -(((24 * Math.log2(f / hz(at(`${side}_at`)))) / wide(`${side}_width`)) ** 2);
    return curve((x) => {
      const f = hz(x), lowCut = at("low_cut") > 0.001 ? -db(1 + (cut / f) ** 4) : 0;
      return (lowCut + gain("low") / (1 + (f / lows) ** 4) + bell(f, "low_mid") + bell(f, "high_mid") + gain("high") / (1 + (highs / f) ** 4)) / 18;
    });
  },
  drive: (at) => {
    const shape = Math.round(at("shape") * 3), push = 10 ** ((at("amount") * 36) / 20), steps = Math.round(to(12, 1, at("amount")));
    const bend = shape === 3 ? (v: number) => Math.round(v * steps) / steps : (v: number) => BENDS[shape]!(v * push);
    return curve((x) => to(x * 2 - 1, bend(x * 2 - 1), at("mix")), 200);
  },
  compressor: (at) => {
    const from = at("threshold") * 60 - 60, ratio = 20 ** at("ratio"), more = at("makeup") * 24;
    return transfer(-60, (dB) => (dB < from ? dB : from + (dB - from) / ratio) + more);
  },
  limiter: (at) => { const push = at("push") * 36 - 12, ceiling = at("ceiling") * 24 - 24; return transfer(-36, (dB) => Math.min(dB + push, ceiling)); },
  gate: (at) => { const from = at("threshold") * 60 - 60; return transfer(-60, (dB) => (dB < from ? -60 : dB)); },
  delay: (at) => {
    // Below 0 % each repeat is the other way up.
    const apart = to(4, 24, at("time")), back = at("feedback") * 2.4 - 1.2;
    return `M0 ${MID}H${WIDE}` + ticks(Array.from({ length: 24 }, (_, i): [number, number] => [3 + i * apart, limit(back ** i) * REACH]).filter(([x, h]) => x < WIDE && Math.abs(h) > 0.3), MID);
  },
  echo: (at) => {
    const apart = to(6, 30, at("time")), back = at("feedback") * 1.2;
    return ticks(Array.from({ length: 16 }, (_, i): [number, number] => [4 + i * apart, limit(back ** i, 0, 1) * (BASE - TOP)]).filter(([x, h]) => x < WIDE && h > 0.3));
  },
  room: (at) => {
    const first = 2 + at("wait") * 25, apart = to(1.2, 4, at("size")), long = to(3, 60, at("decay"));
    return `M0 ${BASE}H${WIDE}` + ticks(Array.from({ length: 80 }, (_, i): [number, number] => [first + i * apart, Math.abs(to(0.35, 1, Math.abs(noise(i + 3)))) * Math.exp(-(i * apart) / long) * (BASE - TOP) * to(0.3, 1, at("mix"))]).filter(([x, h]) => x < WIDE && h > 0.4));
  },
  chorus: (at) => curve((x) => Math.sin(x * 12.6) * 0.8) + curve((x) => Math.sin(x * 12.6 + at("depth") * 2.5 * Math.sin(x * 6.3 * to(2, 0.3, at("cycle")))) * 0.8 * at("mix") * (1 + at("feedback") * 0.4 - 0.2)),
  phaser: (at) => {
    const dips = 1 + Math.round(at("dips") * 5), centre = Math.log(50 / 20) / Math.log(1000) + at("centre") * (Math.log(200) / Math.log(1000)), narrow = 1 + Math.max(0, 0.5 - at("feedback")) * 4;
    return curve((x) => { let dip = 0; for (let i = 0; i < dips; i++) dip = Math.max(dip, Math.exp(-(((x - centre - (i - (dips - 1) / 2) * 0.13) * 30 * narrow) ** 2))); return 0.45 - dip * 1.4 * at("mix") + Math.max(0, at("feedback") - 0.5) * (1 - dip) * 0.8; }, 200);
  },
  width: (at) => { const side = at("width") * 46; return `M50 ${BASE}L${(50 - side).toFixed(1)} 6M50 ${BASE}L${(50 + side).toFixed(1)} 6M50 ${BASE}V6`; },
  stutter: (at) => {
    const long = to(8, 50, at("slice")), fade = at("fade");
    return Array.from({ length: Math.ceil(WIDE / long) }, (_, i) => line(Array.from({ length: 13 }, (_, n): [number, number] => [i * long + (n / 12) * long * 0.9, MID - noise(n + 1) * REACH * (1 - fade * (n / 12))]))).join("");
  },
  envelope: (at) => {
    // Each time gets a share of the width, and the note is held for a stretch between.
    const attack = 2 + at("attack") * 28, decay = attack + 2 + at("decay") * 28, held = decay + 10, end = held + 2 + at("release") * 24;
    const top = BASE - at("depth") * (BASE - TOP), rests = BASE - at("sustain") * (BASE - top);
    return line([[2, BASE], [2 + attack, top], [2 + decay, rests], [2 + held, rests], [2 + end, BASE]]);
  },
  lfo: (at) => lfo(at, to(6, 1, at("cycle"))),
  free_lfo: (at) => lfo(at, to(1, 6, at("speed"))),
};
