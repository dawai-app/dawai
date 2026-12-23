// Where a beat is on the screen, and the other way round. Everything drawn along the song asks here, so it all lines up.
import { useLayoutEffect, useSyncExternalStore, type RefObject } from "react";
import type { BarStart } from "../look/index.ts";
import { barAt, barsIn, startOf } from "./bars.ts";
import type { Song } from "./model.ts";

type View = readonly [from: number, to: number]; // in beats

/** A stretch of beats, as wide as its lane. While nothing moves, `view` and `bars()` are the very same lists, so pictures
 *  can be kept. Read it while drawing: none of it goes through React, except what's asked for with `useSeen`. */
export class Stretch {
  /** How many pixels it has. `useWide` keeps it right. */
  #wide = 0;
  #view: View = [0, 4];
  #between: (view: View) => readonly BarStart[];
  #bars: readonly BarStart[] | undefined;
  readonly #watching = new Set<() => void>();

  /** `between`: every bar with any of itself in a stretch. `wide`: how many pixels it has, when that's known already. */
  constructor(between: (view: View) => readonly BarStart[], view?: View, wide = 0) {
    this.#between = between;
    this.#wide = wide;
    if (view) this.#view = view;
  }

  /** The beats it shows. */
  get view() { return this.#view; }
  get wide() { return this.#wide; }
  set wide(px: number) {
    if (px === this.#wide) return;
    this.#wide = px;
    this.tell();
  }
  /** How wide one beat is, in pixels. */
  get beat() { return this.#wide / (this.#view[1] - this.#view[0]); }
  /** Where a beat is, in pixels from the left. */
  x(beat: number) { return (beat - this.#view[0]) * this.beat; }
  /** The beat at a place, in pixels from the left. */
  beatAt(x: number) { return this.#view[0] + x / (this.beat || 1); }
  shows(beat: number) { return beat >= this.#view[0] && beat < this.#view[1]; }
  bars() { return (this.#bars ??= this.#between(this.#view)); }
  /** All that can change where things are drawn along it, for a `Drawing`'s `moves`. */
  moves(): readonly unknown[] { return [this.#view, this.bars(), this.#wide]; }

  show(from: number, to: number) {
    if (from === this.#view[0] && to === this.#view[1]) return;
    this.#view = [from, to];
    this.#bars = undefined;
    this.tell();
  }

  /** Calls `look` whenever something here changes, until what it returns is called. */
  watch = (look: () => void) => {
    this.#watching.add(look);
    return () => { this.#watching.delete(look); };
  };
  protected tell() { this.#watching.forEach((look) => look()); }
  protected use(between: (view: View) => readonly BarStart[]) {
    this.#between = between;
    this.#bars = undefined;
  }
}

const EMPTY = 8; // bars after the last with music, and how many more come each time the playhead reaches the last of them
const LEAST = 1; // beat across the whole width, zoomed all the way in

/** The song's own: it can be zoomed and scrolled, and it follows the playhead. There's one, which the window keeps. */
export class Timeline extends Stretch {
  #song: Pick<Song, "bars" | "time">;
  #playhead: number;
  #playing: boolean | undefined;
  #last = 0;
  #end = 0;
  #zoomed = false;
  #away = 0;
  /** While playing, the view turns a page when the playhead leaves it. */
  following = true;

  constructor(song: Pick<Song, "bars" | "time">, playhead = 0) {
    super((view) => barsIn(song, view));
    this.#song = song;
    this.#playhead = playhead;
    this.#measure();
  }

  /** The last bar there is, empty ones too, and where it ends. */
  get last() { return this.#last; }
  get end() { return this.#end; }
  /** Whether it shows less than the whole song. */
  get zoomed() { return this.#zoomed; }
  /** The bar the playhead is in while it's out of view: below 0 when it's to the left. Otherwise 0. */
  get away() {
    const [from, to] = this.view, at = this.#playhead;
    return !this.#zoomed || (at >= from && at < to) ? 0 : barAt(this.#song, at) * (at < from ? -1 : 1);
  }

  /** The song may have changed. The view stays where it was, unless it shows all of it. */
  set song(song: Pick<Song, "bars" | "time">) {
    const { bars, time } = this.#song;
    if (song.bars === bars && song.time === time) return;
    this.#song = song;
    this.use((view) => barsIn(song, view));
    this.#measure();
    this.tell();
  }

  /** Once a frame: where the playhead is. */
  step(playhead: number, playing: boolean) {
    if (playing && this.#playing === false) this.following = true;
    this.#playing = playing;
    this.#playhead = playhead;
    this.#measure();
    if (playing && this.following && !this.shows(playhead)) this.#turn();
    if (this.away !== this.#away) { // it left the view, or reached another bar out there
      this.#away = this.away;
      this.tell();
    }
  }

  zoom(by: number, round = this.shows(this.#playhead) ? this.#playhead : (this.view[0] + this.view[1]) / 2) {
    const [from, to] = this.view, long = Math.max(LEAST, (to - from) * by);
    this.#place(round - ((round - from) / (to - from)) * long, long);
    if (!this.shows(this.#playhead)) this.following = false; // looking somewhere else
  }

  scroll(beats: number) {
    const [from, to] = this.view;
    this.#place(from + beats, to - from);
    if (this.view[0] !== from) this.following = false;
  }

  /** The whole song, and the empty bars after it. */
  whole() {
    this.#zoomed = false;
    super.show(0, this.#end);
  }

  follow() {
    this.following = true;
    this.#turn();
  }

  /** So that a place the keyboard went to can be seen. */
  reveal(beat: number) {
    if (!this.shows(beat)) this.#turn(beat);
  }

  /** Four bars, from the one that beat is in. */
  open(at = this.#playhead) {
    const bar = Math.max(1, barAt(this.#song, at)), from = startOf(this.#song, bar);
    this.#place(from, startOf(this.#song, bar + 4) - from);
    if (!this.shows(this.#playhead)) this.following = false;
  }

  override show(from: number, to: number) {
    this.#zoomed = true;
    super.show(from, to);
  }

  #place(from: number, long: number) {
    if (long >= this.#end - 0.001) return this.whole();
    const most = Math.max(this.#end, this.view[1]); // an agent may have made the song shorter than what's being looked at
    const start = Math.max(0, Math.min(most - long, from));
    this.show(start, start + long);
  }

  /** A page that starts with the bar the playhead is in. When that bar is longer than the page, the right part of it. */
  #turn(beat = this.#playhead) {
    if (!this.#zoomed) return;
    const long = this.view[1] - this.view[0], bar = startOf(this.#song, barAt(this.#song, Math.max(0, beat)));
    this.#place(bar + Math.floor(Math.max(0, beat - bar) / long) * long, long);
  }

  #measure() {
    const usual = Math.max(0, this.#song.bars) + EMPTY, past = barAt(this.#song, this.#playhead) - usual;
    this.#last = usual + (past < 0 ? 0 : EMPTY * (1 + Math.floor(past / EMPTY)));
    const end = startOf(this.#song, this.#last + 1);
    if (end === this.#end) return;
    this.#end = end;
    if (!this.#zoomed) this.whole();
    this.tell();
  }
}

/** Something worked out from a stretch, such as whether it's zoomed. React looks again only when the answer changes. */
export const useSeen = <T extends string | number | boolean>(line: Stretch, look: () => T) => useSyncExternalStore(line.watch, look);

/** Keeps stretches as wide as the element they're drawn in. */
export function useWide(ref: RefObject<HTMLElement | null>, ...lines: Stretch[]) {
  useLayoutEffect(() => {
    const e = ref.current;
    if (!e) return;
    const measure = () => lines.forEach((line) => { line.wide = e.clientWidth; });
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(e);
    return () => watch.disconnect();
  }, lines);
}
