// A made-up song for the gallery. It moves, but makes no sound.
import type { Note } from "../look/index.ts";

export const drums = (...rows: string[]): Note[] =>
  rows.flatMap((row, r) => [...row].flatMap((c, i) => (c === "." ? [] : [{ at: i / 4, long: 0.25, pitch: rows.length - 1 - r, loud: c === "x" ? 1 : 0.4 }])));
/** Its rows, top first, to go with `drums`: the lowest has note 0. */
export const rowsOf = (...names: string[]) => names.map((name, i) => ({ name, note: names.length - 1 - i }));
export const tune = (text: string): Note[] =>
  text.split(" ").map((n) => {
    const [at, pitch, long] = n.split(",").map(Number);
    return { at: at!, pitch: pitch!, long: long!, loud: 0.6 + ((pitch! * 7) % 5) / 10 };
  });

export const kick = drums("x...x...x...x...", "............o...");
export const hats = drums("xoooxoooxoooxooo", "......x.......x.");
export const bass = tune(".5,3,.4 1.5,3,.4 2.75,6,.6 4.5,3,.4 5.5,3,.9 7.25,1,.5 8.5,3,.4 9.5,3,.4 10.75,8,.6 12.5,6,.4 13.5,3,.9 15.25,1,.5");
export const chords = tune("0,8,3.4 0,11,3.4 0,15,3.4 4,6,3.4 4,10,3.4 4,13,3.4 8,3,3.4 8,8,3.4 8,11,3.4 12,5,3.4 12,8,3.4 12,13,3.4");

/** Beats since the page opened, at 122 bpm. With ?still it stands still, for pictures and checks. */
export const still = new URLSearchParams(location.search).has("still");
export const beat = () => (still ? 5.3 : (performance.now() / 1000) * (122 / 60));

export const you = { name: "You", shape: 0 };
export const moss = { name: "Moss", shape: 1 };
export const pico = { name: "Pico", shape: 2 };
