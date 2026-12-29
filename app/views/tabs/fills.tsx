// Stutter fills, along the song: four rows, one for each length of slice. Painting one asks for nothing until it's let go. By
// keyboard there's a place that the arrows move, and the fill there is the selected one.
import { cutAt, dimAfter } from "../end.ts";
import { useEffect, useId, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent as Press } from "react";
import { Drawing, colours, drawGrid, drawPlace, drawPlayhead, drawSelected, keyName, letters, trackPaint } from "../../look/index.ts";
import { follow } from "../drag.ts";
import { atLeast, fillAt, joined, put } from "../fills.ts";
import { stepOf } from "../grid.tsx";
import { useKept } from "../kept.ts";
import { RATES, type Fill } from "../model.ts";
import { tab, type TabPart } from "../slot.ts";
import { near, nextLine, snapTo, stepLong } from "../snap.ts";
import { Zooming } from "../timeline.ts";

const TICK = 1 / 960; // beats
const STILL = 6; // pixels. Moved less than this to the side, a fill keeps its time

export default tab({
  order: 40,
  along: "Stutter",
  name: () => "Stutter",
  Show: Fills,
});

/** A place in the lane: where along the song and on which row. `per`: pixels to a beat. */
interface Where { beat: number; rate: Fill["rate"]; per: number }
/** Where the keys are. */
interface Place { at: number; rate: Fill["rate"] }

function Fills({ track, song, grid, kept, act, inSong, alongSong }: TabPart) {
  const { line, at } = inSong, box = useRef<HTMLDivElement>(null), stop = useRef<() => void>(undefined), pointer = useRef<number>(undefined), presses = useRef<[number?, number?]>([]);
  const latest = useRef({ track, song, act, line });
  latest.current = { track, song, act, line };
  const key = `fills ${track.id}`;
  // So the spoken line below is told again when either changes. The canvas looks for itself.
  useKept<number | undefined>(kept, `${key} picked`, undefined);
  useKept<Place | undefined>(kept, `${key} place`, undefined);
  const [drafted] = useKept<readonly Fill[] | undefined>(kept, `${key} draft`, undefined), empty = !(drafted ?? track.fills).length, hint = useId();
  /** What's shown until dawai has answered, and the start of the selected one. */
  const draft = () => kept.get<readonly Fill[] | undefined>(`${key} draft`, undefined), picked = () => kept.get<number | undefined>(`${key} picked`, undefined);
  const pick = (from: number | undefined) => kept.set(`${key} picked`, from);
  const fills = () => latest.current.track.fills, chosen = () => shown().find((f) => f.from === picked());
  /** As they're seen. Keys go on from these, also before dawai has answered. */
  const shown = () => draft() ?? fills();
  const place = () => kept.get<Place | undefined>(`${key} place`, undefined);
  const stand = (at: Place | undefined) => kept.set(`${key} place`, at);
  /** Changes by key are asked one after another, so each is about what the one before left. */
  const changes = useRef<Promise<unknown>>(Promise.resolve()), asking = useRef(0);

  const where = (m: { clientX: number; clientY: number }): Where => {
    const r = box.current!.getBoundingClientRect(), { line } = latest.current, [from, to] = line.view;
    const x = m.clientX - r.left, per = alongSong ? line.beat : r.width / (to - from);
    return { beat: alongSong ? line.beatAt(x) : from + x / per, rate: Math.max(0, Math.min(3, Math.floor(((m.clientY - r.top) / r.height) * 4))) as Fill["rate"], per };
  };
  const snapped = (beat: number, per: number, free: boolean, down = false) => snapTo(latest.current.song, beat, free ? 0 : stepOf(grid, per), down);
  /** Asks for something. It's an edit, so the view stops following the playhead. The draft stays until the answer. */
  const land = async (shown: readonly Fill[] | undefined, what: () => unknown) => {
    const { line } = latest.current;
    if (line instanceof Zooming) line.following = false;
    kept.set(`${key} draft`, shown);
    asking.current++;
    try { await (changes.current = changes.current.then(what)); } finally {
      asking.current--;
      if (kept.get(`${key} draft`, undefined) === shown) kept.set(`${key} draft`, undefined);
    }
  };

  function press(e: Press<HTMLDivElement>) {
    if (e.button || e.ctrlKey || stop.current) return;
    e.currentTarget.focus({ preventScroll: true });
    stand(undefined);
    const start = where(e), hit = fillAt(fills(), start.beat, start.rate, start.per), had = picked();
    presses.current = [presses.current[1], hit?.fill.from];
    pick(hit?.fill.from);
    const from = snapped(start.beat, start.per, e.metaKey, true), one = (m: Where) => atLeast(stepLong(latest.current.song, from, stepOf(grid, m.per)), m.rate);
    const made = (m: { clientX: number; clientY: number; metaKey: boolean }): Fill => {
      const w = where(m), to = snapped(w.beat, w.per, m.metaKey);
      if (!hit) return { from, beats: atLeast(Math.max(to - from, one(w)), start.rate), rate: start.rate };
      const f = hit.fill, end = f.from + f.beats;
      if (hit.hold === "end") return { ...f, beats: atLeast(to - f.from, f.rate) };
      if (hit.hold === "start") { const begin = Math.min(to, end - RATES[f.rate].beats); return { ...f, from: near(begin), beats: near(end - begin) }; }
      // Moved only up or down, it keeps its timing.
      const moved = Math.abs(m.clientX - e.clientX) < STILL ? f.from : snapped(f.from + w.beat - start.beat, w.per, m.metaKey), rate = w.rate === start.rate ? f.rate : w.rate;
      // One that keeps its row keeps its length to the tick: a cut half can be a tick short of a slice.
      return { ...f, from: moved, rate, beats: rate === f.rate ? f.beats : atLeast(f.beats, rate) };
    };
    let shown: Fill | undefined;
    const { line } = latest.current;
    if (line instanceof Zooming) line.held = true;
    stop.current = follow(e, {
      move: (m) => { shown = made(m); pick(shown.from); kept.set(`${key} draft`, put(fills(), shown, hit?.fill)); },
      over: (how) => {
        stop.current = undefined;
        if (line instanceof Zooming) line.held = false;
        if (how === "dropped") { pick(had); return void kept.set(`${key} draft`, undefined); }
        const { act, track } = latest.current;
        if (how === "click") {
          if (hit) return;
          if (had !== undefined) return; // a click elsewhere only takes the selection away
          shown = made(e.nativeEvent);
          pick(shown.from);
        }
        const now = shown!;
        void land(put(fills(), now, hit?.fill), () => (hit ? act.changeFill(track.id, hit.fill, now) : act.putFill(track.id, now)));
      },
    });
  }

  function remove(f: Fill | undefined) {
    if (!f) return;
    pick(undefined);
    const { id } = latest.current.track; // now: what's asked may wait, and by then another track can be shown
    void land(put(shown(), f).filter((x) => x !== f), () => latest.current.act.removeFill(id, f));
  }
  /** Removes the fill, if the first of the two presses was on it already. */
  function twice(_: MouseEvent) {
    const [first, second] = presses.current;
    if (first !== undefined && first === second) remove(chosen());
  }
  const step = (at: number) => { const by = stepOf(grid, latest.current.line.beat); return by ? stepLong(latest.current.song, at, by) : 0.25; };
  const lineBy = (at: number, way: 1 | -1) => nextLine(latest.current.song, at, stepOf(grid, latest.current.line.beat), way);
  /** Where the keys go on from: the place, or the selected fill, or else the playhead, or what's first in sight. */
  const from = (): Place => {
    const was = place() ?? chosen();
    if (was) return "from" in was ? { at: was.from, rate: was.rate } : was;
    const { line } = latest.current, now = at(), [first, last] = line.view;
    return { at: snapped(now >= first && now < last ? now : first, line.beat, false, true), rate: 2 };
  };
  const reveal = (beat: number) => { const { line } = latest.current; if (line instanceof Zooming) line.reveal(beat); };
  /** The place goes there, and the fill under it is selected. */
  const goTo = (to: Place) => {
    stand(to);
    pick(shown().find((f) => f.rate === to.rate && to.at >= f.from - TICK / 2 && to.at < f.from + f.beats - TICK / 2)?.from);
    reveal(to.at);
  };
  function change(was: Fill, now: Fill) {
    if (now.from === was.from && now.beats === was.beats && now.rate === was.rate) return;
    pick(now.from);
    if (place()) stand({ at: now.from, rate: now.rate });
    reveal(now.from);
    const { id } = latest.current.track;
    void land(put(shown(), now, was), () => latest.current.act.changeFill(id, was, now));
  }
  function arrow(mod: string, way: string) {
    const along = way === "←" ? -1 : way === "→" ? 1 : 0, up = way === "↑" ? -1 : way === "↓" ? 1 : 0; // the rows go down
    const here = from(), f = chosen(), row = (rate: number) => Math.max(0, Math.min(3, rate + up)) as Fill["rate"];
    if (mod === "⌥") {
      if (!f) return;
      const rate = row(f.rate);
      change(f, { ...f, from: along ? lineBy(f.from, along) : f.from, rate, beats: rate === f.rate ? f.beats : atLeast(f.beats, rate) });
    } else if (mod === "⌥⇧") {
      if (f && along) change(f, { ...f, beats: atLeast(f.beats + along * step(f.from + f.beats - (along < 0 ? TICK : 0)), f.rate) });
    } else if (mod === "⌘") { // to the next edge of a fill on this row
      const edges = shown().filter((x) => x.rate === here.rate).flatMap((x) => [x.from, x.from + x.beats]).filter((x) => (x - here.at) * along > TICK / 2);
      if (edges.length) goTo({ ...here, at: along > 0 ? Math.min(...edges) : Math.max(...edges) });
    } else if (mod === "") {
      if (!place() && !f) return goTo(here); // the first press only shows where it is
      goTo({ at: along ? lineBy(here.at, along) : here.at, rate: row(here.rate) });
    }
  }
  /** Selects the fill at the place, or puts one there. */
  function add() {
    const here = from();
    goTo(here);
    if (chosen()) return;
    const now: Fill = { from: here.at, beats: atLeast(step(here.at), here.rate), rate: here.rate };
    pick(now.from);
    const { id } = latest.current.track;
    void land(put(shown(), now), () => latest.current.act.putFill(id, now));
  }
  function keys(e: KeyboardEvent) {
    const name = keyName(e), f = chosen(), arrows = /^([⌥⇧⌘]*)([←→↑↓])$/.exec(name);
    // A key that's held down doesn't ask again while a request has no answer.
    const free = !stop.current && !(e.repeat && asking.current);
    if (arrows) { if (!stop.current && (!arrows[1]!.startsWith("⌥") || free)) arrow(arrows[1]!, arrows[2]!); }
    else if (name === "↩") { if (free && !e.repeat) add(); }
    else if (name === "⌫") { if (free && !e.repeat) remove(f); }
    else if (name === "ESCAPE" && (f || place())) { pick(undefined); stand(undefined); }
    else if (name === "⌘E" && f) { // where the pointer is, if that's inside it, and otherwise in the middle
      const x = pointer.current, inside = x !== undefined && x > f.from && x < f.from + f.beats;
      const cut = inside ? x : snapTo(latest.current.song, f.from + f.beats / 2, 0);
      const { id } = latest.current.track;
      if (free && !e.repeat) void land(undefined, () => latest.current.act.cutFill(id, cut));
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
  function hover(e: Press<HTMLDivElement>) {
    const w = where(e), hit = fillAt(fills(), w.beat, w.rate, w.per);
    pointer.current = snapped(w.beat, w.per, e.metaKey);
    if (!stop.current) e.currentTarget.style.cursor = !hit ? "crosshair" : hit.hold === "move" ? "grab" : "ew-resize";
  }
  // What's dragged goes when the lane does.
  useEffect(() => () => stop.current?.(), [key]);

  const paint = trackPaint(track.colour);
  /** The selected fill or the place, in words for who can't see them. */
  const said = () => {
    const f = chosen(), here = place();
    if (f) return `${RATES[f.rate].name} stutter at beat ${+(f.from + 1).toFixed(2)}, ${+f.beats.toFixed(2)} beats`;
    return here ? `${RATES[here.rate].name}, beat ${+(here.at + 1).toFixed(2)}` : "";
  };
  /** Where the fill that's sounding starts. */
  const sounds = () => { const now = at(); return track.paused ? undefined : (draft() ?? track.fills).find((f) => now >= f.from && now < f.from + f.beats)?.from; };
  return (
    <div ref={box} className="lane fills" role="application" tabIndex={0} aria-label="Stutter" aria-describedby={empty ? hint : undefined} onPointerDown={press} onPointerMove={hover} onDoubleClick={twice} onKeyDown={keys}>
      <Drawing label={`Stutter: ${track.fills.length || "none"}`} when={() => [track.fills, track.colour, track.paused, kept.changes, sounds(), alongSong && cutAt(song, line), line.bars(), ...line.view]}
        moves={() => [at(), ...line.moves()]} draw={(c, w, h) => {
          const view = line.view, wide = view[1] - view[0], row = h / 4, sounding = sounds();
          const x = (b: number) => (alongSong ? line.x(b) : ((b - view[0]) * w) / wide), long = alongSong ? line.beat : w / wide;
          c.fillStyle = colours.ink;
          for (let r = 0; r < 4; r += 2) {
            c.globalAlpha = 0.05;
            c.fillRect(0, r * row, w, row);
          }
          c.globalAlpha = 1;
          drawGrid(c, { x: 0, y: 0, w, h }, view, line.bars());
          const all = shown(), selected = picked(), here = place();
          all.forEach((f, i) => {
            const before = all[i - 1], goes = joined(before, f), on = f.from === sounding;
            const colour = on ? paint.colour : paint.editor.note, slice = RATES[f.rate].beats, top = f.rate * row + 3, left = x(f.from), right = x(f.from + f.beats);
            if (right < 0 || left > w) return;
            c.fillStyle = colour;
            // Only the hits that are in sight: one that's never let go has no end of them.
            const step = slice * long;
            for (let n = Math.max(0, Math.floor(-left / step)); n * slice < f.beats - 1e-6 && left + n * step < w; n++) {
              c.globalAlpha = 1 - (0.45 * ((n * slice) % 4)) / 4;
              c.fillRect(left + n * step, top, Math.max(1, Math.min(slice, f.beats - n * slice) * long - 1), row - 6);
            }
            c.globalAlpha = 1;
            // One catch that goes on at another speed: an upright joins them. A fresh grab starts with a pale edge.
            if (goes && before!.rate !== f.rate) {
              const up = Math.min(before!.rate, f.rate) * row + 3, low = Math.max(before!.rate, f.rate) * row + row - 3;
              c.fillRect(left - 3, up, 5, low - up);
            }
            if (!goes) {
              c.fillStyle = colours.ink;
              c.fillRect(left, top, 2, row - 6);
            }
            if (f.says) {
              c.font = `${letters.normal} 12px ${letters.font}`;
              c.fillStyle = colours.ink;
              c.fillText(f.says, left + 5, top + row / 2 + 1);
            }
            if (f.from === selected) drawSelected(c, { x: left - 2, y: top - 2, w: right - left + 3, h: row - 2 });
          });
          if (here) drawPlace(c, { x: x(here.at) + 1, y: here.rate * row + 4, w: Math.max(6, step(here.at) * long - 2), h: row - 8 });
          const cut = alongSong ? cutAt(song, line) : undefined;
          if (cut !== undefined) dimAfter(c, x(cut), w, h);
          c.font = `${letters.normal} 12px ${letters.font}`;
          RATES.forEach(({ name }, r) => {
            c.fillStyle = colours.well;
            c.fillRect(0, r * row + row / 2 - 8, 36, 16);
            c.fillStyle = colours.dim;
            c.fillText(name, 7, r * row + row / 2 + 4);
          });
        }}
        over={(c, w, h) => {
          const view = line.view, now = at();
          if (now >= view[0] && now <= view[1]) drawPlayhead(c, alongSong ? line.x(now) : ((now - view[0]) * w) / (view[1] - view[0]), 0, h);
        }} />
      {empty && <div className="fills-hint" id={hint}>
        <p>Drag along a row to add a stutter.</p>
        <span className="spoken">Arrows move, Return adds a stutter.</span>
      </div>}
      <span className="spoken" role="status">{said()}</span>
    </div>
  );
}
