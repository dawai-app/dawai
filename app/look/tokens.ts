// Every colour, size and space in dawai. CSS gets them as variables, and anything drawn on a canvas or by the GPU
// reads them from here. tokens.test.ts checks that everything is readable.

export const colours = {
  well: "#0c1816", // sunk: where notes, meters and typed text sit
  ground: "#142421", // behind everything
  raised: "#20362f", // something to press, a box, a panel that floats
  lifted: "#2d4a41", // raised and pointed at, or selected
  line: "#2a423a", // between things
  edge: "#6f897e", // round something that must be found, such as a field
  ink: "#f3eede", // text, and the playhead
  dim: "#a9bbb1", // text that can wait
  dark: "#10130f", // text and notes on a bright colour
  alarm: "#ff6c72", // recording, clipping, failed. Always with a word beside it, or "!" where there's no room
} as const;

/** Track colours, in the order new tracks get them: the first eight are the easiest to tell apart. */
export const trackColours = [
  "#fd7f44", "#ffb340", "#f2dd5a", "#5ad173", "#50cbdc", "#9099ff", "#eb8ede", "#f88fae",
  "#b0de49", "#4fd9b4", "#5ab7f9", "#c699f8",
] as const;

export const space = { hair: 2, small: 4, base: 8, wide: 12, gap: 16, far: 24 } as const;
export const sizes = {
  small: 24, // the smallest thing to press
  control: 28,
  radius: 3,
} as const;

export const letters = {
  font: '"Archivo Variable", "Helvetica Neue", sans-serif',
  small: 12, // nothing is smaller
  body: 13,
  name: 14,
  big: 22, // the song's position, and nothing else
  normal: 430,
  strong: 620,
  narrow: 90, // width in %, for notes in tight places
  wide: 110, // for track names and the position
} as const;

const parts = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

/** `amount` of `over` laid on `under`. */
export function mix(over: string, under: string, amount: number) {
  const a = parts(over), b = parts(under);
  return "#" + a.map((v, i) => Math.round(v * amount + b[i]! * (1 - amount)).toString(16).padStart(2, "0")).join("");
}

/** WCAG contrast, from 1 to 21. */
export function contrast(a: string, b: string) {
  const light = (hex: string) =>
    parts(hex)
      .map((v) => v / 255)
      .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
      .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i]!, 0);
  const [x, y] = [light(a), light(b)].sort((p, q) => q - p);
  return (x! + 0.05) / (y! + 0.05);
}

export interface Paint { fill: string; note: string; text: string }

/** How anything belonging to a track is painted. `lit`: it's sounding. `rest`: it isn't. */
export function trackPaint(track: number) {
  const colour = trackColours[track % trackColours.length]!;
  return {
    colour,
    lit: { fill: colour, note: colours.dark, text: colours.dark } satisfies Paint,
    rest: { fill: mix(colour, colours.ground, 0.36), note: mix(colour, "#ffffff", 0.8), text: colours.ink } satisfies Paint,
    editor: { fill: colours.well, note: mix(colour, colours.well, 0.58), text: colours.ink } satisfies Paint, // notes in the piano roll; a sounding one gets `colour`
    tint: mix(colour, colours.ground, 0.16), // behind something waiting, or an open track
  };
}

/** The variables one track's things use. Put it in the `style` of the outermost one. */
export function trackVars(track: number) {
  const p = trackPaint(track);
  return { "--track": p.colour, "--rest": p.rest.fill, "--rest-note": p.rest.note, "--tint": p.tint } as Record<string, string>;
}

export function cssVariables() {
  const vars: [string, string | number][] = [
    ...Object.entries(colours).map(([k, v]) => [k, v] as [string, string]),
    ...Object.entries(space).map(([k, v]) => ["space-" + k, v + "px"] as [string, string]),
    ...Object.entries(sizes).map(([k, v]) => ["size-" + k, v + "px"] as [string, string]),
    ["font", letters.font],
    ...(["small", "body", "name", "big"] as const).map((k) => ["text-" + k, letters[k] + "px"] as [string, string]),
    ...(["normal", "strong"] as const).map((k) => ["weight-" + k, letters[k]] as [string, number]),
    ...(["narrow", "wide"] as const).map((k) => ["width-" + k, letters[k] + "%"] as [string, string]),
  ];
  return `:root{${vars.map(([k, v]) => `--${k}:${v}`).join(";")}}`;
}
