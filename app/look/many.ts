// Draws a great many notes at once, on the GPU. Each picture that has to be drawn again in a frame asks for its notes
// here. They're drawn together at the end of that frame, and each then copies its own part into its canvas. It looks the
// same as drawNotes, which is used for a few notes, and for all of them where there's no WebGL2.
import { afterSteps, attempt, reportOnce } from "./clock.ts";
import { drawNotes, type Area, type Note } from "./draw.tsx";

/** A clip's notes on a timeline: from beat `from` until `until`, again every `every` beats. `into`: how many beats of it
 *  went by before `from`, when it starts partway. `pitches`: lowest and highest to fit. */
export interface Run { notes: Note[]; from: number; until: number; every: number; into?: number; pitches: [number, number] }

/** Where the first time through starts, which can be before the run does. Its edges cut what comes too early. */
const start = (r: Run) => r.from - (r.into ?? 0);

const cut = new WeakMap<Note[], { every: number; notes: Note[] }>();
/** The notes of a loop that long, as they're heard: each ends where the loop does, and none starts after it. It's the same
 *  list until the notes or the loop change. */
export function heard(notes: Note[], every: number) {
  const was = cut.get(notes);
  if (was?.every === every) return was.notes;
  const fits = notes.every((n) => n.at + n.long <= every);
  const now = fits ? notes : notes.filter((n) => n.at < every).map((n) => (n.at + n.long <= every ? n : { ...n, long: every - n.at }));
  cut.set(notes, { every, notes: now });
  return now;
}

/** What to draw. `tallest`: how high a note gets at most, in pixels, 12 without it. `edge`: pixels left empty at both ends of each run. Keep `runs` the same array until something in it
 *  changes: that's how it's known. */
export interface Notes { runs: readonly Run[]; area: Area; view: readonly [number, number]; edge: number; tallest?: number; note: string; lit?: { run: number; note: string } }

const FEW = 4000; // in one frame: up to here drawNotes is quick enough, and the GPU is never started
const EACH = 8, ACROSS = 1024; // numbers for each note, and how many notes are in a row of the texture they're kept in
const TALLEST = 4096; // of what's drawn together, in the screen's own pixels. More than that goes in turns

const VERTEX = `#version 300 es
precision highp sampler2D;
uniform sampler2D notes; // two dots each, a and b below
uniform vec4 area; // all in the screen's own pixels
uniform vec2 view; // the first beat, and how wide a beat is
uniform vec3 size; // of the whole canvas, and where this picture starts in it
uniform float dot; // one CSS pixel
uniform float wide; // this picture
uniform float edge;
uniform float tallest;
uniform vec4 rest, lit;
flat out vec4 box, ink;
flat out vec2 ends;
void main() {
  // Six corners for each note, read from the texture: drawing them as instances is slow when they're this small.
  int n = gl_VertexID / 6, corner = int[6](0, 1, 2, 2, 1, 3)[gl_VertexID % 6];
  ivec2 where = ivec2(n % ${ACROSS} * 2, n / ${ACROSS});
  vec4 a = texelFetch(notes, where, 0); // starts, lasts, how far down its middle is (0 to 1), how many rows
  vec4 b = texelFetch(notes, where + ivec2(1, 0), 0); // loudness, its run's start and end, which run
  float x = area.x + (a.x - view.x) * view.y, y = area.y + a.z * area.w;
  float tall = max(2. * dot, min(area.w / a.w * .8, tallest));
  box = vec4(x, y - tall / 2., x + max(2. * dot, a.y * view.y - dot), y + tall / 2.);
  ends = vec2(max(0., area.x + (b.y - view.x) * view.y) + edge, min(wide, area.x + (b.z - view.x) * view.y) - edge);
  ink = vec4(b.w == lit.w ? lit.rgb : rest.rgb, 1.) * (.6 + .4 * b.x);
  vec2 from = floor(vec2(max(box.x, ends.x), box.y)), to = ceil(vec2(min(box.z, ends.y), box.w));
  vec2 at = to.x > from.x ? mix(from, to, vec2(corner & 1, corner >> 1)) : from;
  gl_Position = vec4(at.x / size.x * 2. - 1., 1. - (at.y + size.z) / size.y * 2., 0., 1.);
}`;
// How much of the pixel the note covers, as a 2D canvas works it out.
const FRAGMENT = `#version 300 es
precision highp float;
uniform vec3 size;
flat in vec4 box, ink;
flat in vec2 ends;
out vec4 colour;
void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y - size.z);
  vec2 over = clamp(min(p + .5, box.zw) - max(p - .5, box.xy), 0., 1.);
  float inside = clamp(min(p.x + .5, ends.y) - max(p.x - .5, ends.x), 0., 1.);
  colour = ink * over.x * over.y * inside;
}`;

interface Gpu { gl: WebGL2RenderingContext; canvas: OffscreenCanvas; at: (name: string) => WebGLUniformLocation | null; kept: WeakMap<readonly Run[], { texture: WebGLTexture; count: number }> }
let gpu: Gpu | undefined, tryAt = 0, losses = 0;
/** Changes when the GPU is taken away: what was drawn just then may have no notes in it. */
export const gpuLost = () => losses;

function startGpu(): Gpu | undefined {
  const canvas = new OffscreenCanvas(1, 1), gl = canvas.getContext("webgl2", { antialias: false, depth: false });
  if (!gl) return undefined; // none now, but there may be later
  const program = gl.createProgram();
  for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, text);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    if (!gl.isContextLost()) {
      tryAt = Infinity; // it never will
      reportError(new Error(`Notes can't be drawn on the GPU: ${gl.getProgramInfoLog(program)}`));
    }
    return undefined;
  }
  gl.useProgram(program);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.enable(gl.SCISSOR_TEST);
  // The Mac can take the GPU away, after sleep for one. Then everything is drawn again, on a new one.
  canvas.addEventListener("webglcontextlost", () => { gpu = undefined; tryAt = 0; losses++; }, { once: true });
  const places = new Map<string, WebGLUniformLocation | null>();
  const at = (name: string) => { if (!places.has(name)) places.set(name, gl.getUniformLocation(program, name)); return places.get(name)!; };
  return { gl, canvas, at, kept: new WeakMap() };
}

const counts = new WeakMap<readonly Run[], number>();
function count(runs: readonly Run[]) {
  let n = counts.get(runs);
  if (n === undefined) {
    n = 0;
    for (const r of runs) for (let loop = start(r); loop < r.until; loop += r.every) n += heard(r.notes, r.every).length;
    counts.set(runs, n);
  }
  return n;
}

/** Every note where it is on the timeline, repeats too. Sent once, and kept until the runs change. */
function send({ gl, kept }: Gpu, runs: readonly Run[]) {
  let mine = kept.get(runs);
  if (mine) return mine;
  const all = new Float32Array(Math.ceil(count(runs) / ACROSS) * ACROSS * EACH);
  let n = 0;
  runs.forEach((r, run) => {
    const { from, until, every, pitches: [low, high] } = r, notes = heard(r.notes, every);
    const rows = high - low + 1;
    for (let loop = start(r); loop < until; loop += every) {
      for (const k of notes) {
        all[n++] = loop + k.at;
        all[n++] = k.long;
        all[n++] = (high - k.pitch + 0.5) / rows;
        all[n++] = rows;
        all[n++] = k.loud;
        all[n++] = from;
        all[n++] = until;
        all[n++] = run;
      }
    }
  });
  mine = { texture: gl.createTexture(), count: n / EACH };
  gl.bindTexture(gl.TEXTURE_2D, mine.texture);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, ACROSS * 2, all.length / EACH / ACROSS, 0, gl.RGBA, gl.FLOAT, all);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  kept.set(runs, mine);
  return mine;
}

const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as [number, number, number];

export type Put = (c: CanvasRenderingContext2D) => void;
interface Job { canvas: HTMLCanvasElement; notes: Notes; many: number; paint: (put: Put) => void; failed: () => void }
let jobs: Job[] = [];

/** Calls `paint` at the end of this frame, with something that puts the notes on `canvas` when it's called. If that goes
 *  wrong it calls `failed`, and the others are still drawn. */
export function withNotes(canvas: HTMLCanvasElement, notes: Notes, paint: (put: Put) => void, failed: () => void) {
  const many = count(notes.runs); // first: it fails here if the notes are wrong
  if (!jobs.length) afterSteps(drawAll);
  jobs.push({ canvas, notes, many, paint, failed });
}

function drawAll() {
  const todo = jobs;
  jobs = [];
  const few = todo.reduce((sum, j) => sum + j.many, 0) <= FEW;
  if (!few && !gpu && performance.now() >= tryAt) {
    tryAt = performance.now() + 10_000;
    gpu = startGpu();
  }
  while (todo.length) {
    let n = 0, tall = 0;
    while (n < todo.length && (!n || tall + todo[n]!.canvas.height <= TALLEST)) tall += todo[n++]!.canvas.height;
    const some = todo.splice(0, n);
    let drawn: Drawn | undefined;
    if (!few && gpu) try {
      drawn = drawSome(gpu, some, tall);
    } catch (e) {
      reportOnce(gpu, e); // they're drawn the other way
    }
    some.forEach(({ canvas: { width, height }, canvas, notes, paint, failed }, i) => {
      const put: Put = drawn ? (c) => {
        c.save();
        c.setTransform(1, 0, 0, 1, 0, 0);
        c.drawImage(drawn.all, 0, drawn.tops[i]!, width, height, 0, 0, width, height);
        c.restore();
      } : (c) => oneByOne(c, notes);
      if (!attempt(canvas, () => paint(put))) failed();
    });
    drawn?.all.close();
  }
}

/** Every picture's notes, one picture above the other, and how far down each starts. */
interface Drawn { all: ImageBitmap; tops: number[] }

function drawSome(on: Gpu, some: Job[], tall: number): Drawn {
  const { gl, canvas, at } = on, wide = Math.max(...some.map((j) => j.canvas.width));
  if (canvas.width < wide) canvas.width = wide; // it only grows: a new size is slow
  if (canvas.height < tall) canvas.height = tall;
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.scissor(0, 0, canvas.width, canvas.height);
  gl.clear(gl.COLOR_BUFFER_BIT);
  let top = 0;
  const tops = some.map(({ canvas: mine, notes: { runs, area, view: [from, to], edge, tallest = 12, note, lit } }) => {
    const d = devicePixelRatio || 1, { texture, count } = send(on, runs);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.scissor(0, canvas.height - top - mine.height, mine.width, mine.height);
    gl.uniform4f(at("area"), area.x * d, area.y * d, area.w * d, area.h * d);
    gl.uniform2f(at("view"), from, (area.w * d) / (to - from));
    gl.uniform3f(at("size"), canvas.width, canvas.height, top);
    gl.uniform1f(at("dot"), d);
    gl.uniform1f(at("wide"), mine.width);
    gl.uniform1f(at("edge"), edge * d);
    gl.uniform1f(at("tallest"), tallest * d);
    gl.uniform4f(at("rest"), ...rgb(note), 0);
    gl.uniform4f(at("lit"), ...rgb(lit?.note ?? note), lit?.run ?? -1);
    gl.drawArrays(gl.TRIANGLES, 0, count * 6);
    top += mine.height;
    return top - mine.height;
  });
  return { all: canvas.transferToImageBitmap(), tops }; // taken once: a canvas on the GPU is copied each time another one draws it
}

function oneByOne(c: CanvasRenderingContext2D, { runs, area, view: [from, to], edge, tallest, note, lit }: Notes) {
  const beat = area.w / (to - from);
  runs.forEach((r, i) => {
    const l = Math.max(0, area.x + (r.from - from) * beat) + edge, right = Math.min(area.x + area.w, area.x + (r.until - from) * beat) - edge;
    if (right <= l) return;
    c.save();
    c.beginPath();
    c.roundRect(l, area.y - 9, right - l, area.h + 18, 3); // as the clip itself: a plain rectangle's edges get rounded to whole dots
    c.clip();
    const notes = heard(r.notes, r.every), first = start(r) + Math.max(0, Math.floor((from - start(r)) / r.every)) * r.every;
    for (let loop = first; loop < Math.min(r.until, to); loop += r.every) drawNotes(c, notes, area, [from - loop, to - loop], r.pitches, { fill: "", text: "", note: i === lit?.run ? lit.note : note }, tallest);
    c.restore();
  });
}
