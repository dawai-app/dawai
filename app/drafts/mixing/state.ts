// The states this draft can show, with ?state=
export const STATES = {
  mixer: "Mixer", early: "No meters yet, some levels moved", moved: "Meters, some levels moved", held: "Levels held by hand", loop: "Send refused", deleted: "A destination was deleted", nowhere: "Goes nowhere", soloed: "Moss soloed Bass", full: "30 tracks", empty: "No tracks",
  measuring: "Measuring", measured: "Measured", first: "Measured once", stale: "Changed since", "measure-failed": "Measuring failed", pushing: "Finding Push", short: "Aim not reached", "limiter-off": "Limiter off", "no-limiter": "No limiter",
  export: "Export WAV", stems: "Export stems", exporting: "Exporting", "agent-exporting": "Moss is exporting", done: "Exported", "export-failed": "Export failed", "export-none": "Nothing to export",
} as const;
export type State = keyof typeof STATES;
export const st = (typeof location === "undefined" ? "mixer" : new URLSearchParams(location.search).get("state") ?? "mixer") as State;
export const is = (...s: State[]) => s.includes(st);
export const nothing = () => {};
export const signed = (n: number) => (Math.abs(n) < 0.05 ? "0.0" : (n > 0 ? "+" : "−") + Math.abs(n).toFixed(1)) + " dB";
