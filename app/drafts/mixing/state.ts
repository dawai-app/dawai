// The states this draft can show, with ?state=
export const STATES = {
  mixer: "Mixer", early: "No meters yet, some levels moved", moved: "Meters, some levels moved", soloed: "Moss soloed Bass", full: "30 tracks", empty: "No tracks",
  "limiter-off": "Limiter off", "no-limiter": "No limiter", stems: "Export stems",
} as const;
export type State = keyof typeof STATES;
export const st = (typeof location === "undefined" ? "mixer" : new URLSearchParams(location.search).get("state") ?? "mixer") as State;
export const is = (...s: State[]) => s.includes(st);
export const nothing = () => {};
export const signed = (n: number) => (Math.abs(n) < 0.05 ? "0.0" : (n > 0 ? "+" : "−") + Math.abs(n).toFixed(1)) + " dB";
