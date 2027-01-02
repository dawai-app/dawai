// How loud the EQ makes each pitch, worked out as crates/nodes/src/all/eq.rs does it, for its drawn curve. A test on each
// side holds it to crates/nodes/eq-curve.txt. Nothing of the screen is in here.

/** The settings, each with its ends. A pitch goes by times, the rest evenly: as dawai's knobs do. */
export const EQ = {
  low_cut: [20, 1000, "pitch"], low: [-15, 15], low_at: [20, 1000, "pitch"],
  low_mid: [-15, 15], low_mid_at: [20, 20000, "pitch"], low_mid_width: [1, 48],
  high_mid: [-15, 15], high_mid_at: [20, 20000, "pitch"], high_mid_width: [1, 48],
  high: [-15, 15], high_at: [1000, 20000, "pitch"],
} as const;
export type EqId = keyof typeof EQ;
export type EqValues = Record<EqId, number>;

/** The values where the knobs point, each 0 to 1. */
export const eqValues = (at: (id: EqId) => number) => Object.fromEntries((Object.keys(EQ) as EqId[]).map((id) => {
  const [low, high, by] = EQ[id], x = at(id);
  return [id, by ? low * (high / low) ** x : low + (high - low) * x];
})) as EqValues;

const amp = (db: number) => 10 ** (db / 20);
const FLAT = Math.SQRT1_2;
/** A filter's edge as the tangent it works with. Edge::new keeps it below half the sample rate. */
const edge = (hz: number, rate: number) => Math.tan(Math.min((Math.PI * hz) / rate, 0.49 * Math.PI));

/** What comes out at `w`, the pitch against the filter's edge, when it gives `x + band * b + low * l + high * h`. `k`: one over
 *  its peak. Down to up: [real, imaginary]. */
function filter(w: number, k: number, x: number, b: number, l: number, h: number): [number, number] {
  const re = 1 - w * w, im = k * w, size = re * re + im * im;
  // Low is 1 / D, band is jw / D and high is -w² / D, where D is re + j·im.
  const top = [l - h * w * w, b * w];
  return [x + (top[0]! * re + top[1]! * im) / size, (top[1]! * re - top[0]! * im) / size];
}

/** How many dB louder a tone of this pitch comes out. */
export function eqDb(v: EqValues, hz: number, rate = 48000) {
  const tone = edge(hz, rate), share = Math.max(0, Math.min(1, (v.low_cut - 20) / 5));
  const parts = [filter(tone / edge(v.low_cut, rate), 1 / FLAT, 1 - share, 0, 0, share)];
  for (const [db, at, width] of [[v.low_mid, v.low_mid_at, v.low_mid_width], [v.high_mid, v.high_mid_at, v.high_mid_width]] as const) {
    const half = 2 ** (width / 24), peak = amp(db / 2) / (half - 1 / half);
    parts.push(filter(tone / edge(at, rate), 1 / peak, 1, (amp(db) - 1) / peak, 0, 0));
  }
  for (const [db, at, side] of [[v.low, v.low_at, -0.25], [v.high, v.high_at, 0.25]] as const) {
    const g = Math.min(edge(at, rate) * amp(db * side), Math.tan(0.49 * Math.PI));
    const end = amp(db) - 1;
    parts.push(filter(tone / g, 1 / FLAT, 1, (amp(db / 2) - 1) / FLAT, side < 0 ? end : 0, side < 0 ? 0 : end));
  }
  return parts.reduce((sum, [re, im]) => sum + 10 * Math.log10(Math.max(1e-12, re * re + im * im)), 0);
}
