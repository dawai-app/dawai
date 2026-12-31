// Where a beat is on the screen, and the other way round. Everything drawn along the song asks here, so it all lines up.
import { useLayoutEffect, useSyncExternalStore, type RefObject } from "react";
import { evenBars } from "../look/grid.ts";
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
  /** Where a hand has the song's end while it drags it, so that every lane along it shows that. */
  draftEnd: number | undefined;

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
  moves(): readonly unknown[] { return [this.#view, this.bars(), this.#wide, this.draftEnd]; }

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

const LEAST = 1; // beat across the whole width, zoomed all the way in

/** One that can be zoomed and scrolled, from 0 to its end, and that can follow the playhead. */
export abstract class Zooming extends Stretch {
  #playhead: number;
  #end = 0;
  #zoomed = false;
  /** Zoomed only so that nothing moved under the pointer: once it ends where the view does again, it's all of it. */
  #kept = false;
  /** While playing, the view turns a page when the playhead leaves it. */
  following: boolean;
  /** Something is being dragged along it: until it's let go, no page turns under the pointer. */
  held = false;

  constructor(between: (view: View) => readonly BarStart[], playhead: number, following: boolean) {
    super(between);
    this.#playhead = playhead;
    this.following = following;
  }

  /** Where it ends. */
  get end() { return this.#end; }
  /** Whether it shows less than all of it. */
  get zoomed() { return this.#zoomed; }
  protected get playhead() { return this.#playhead; }
  /** Where the bar with that beat starts. */
  protected abstract barFrom(beat: number): number;

  /** Once a frame: where the playhead is. */
  step(playhead: number, playing: boolean) {
    this.#playhead = playhead;
    if (playing && this.following && !this.held && !this.shows(playhead)) this.turn();
  }

  zoom(by: number, round = this.shows(this.#playhead) ? this.#playhead : (this.view[0] + this.view[1]) / 2) {
    const [from, to] = this.view, long = Math.max(LEAST, (to - from) * by);
    this.place(round - ((round - from) / (to - from)) * long, long);
    if (!this.shows(this.#playhead)) this.following = false; // looking somewhere else
  }

  scroll(beats: number) {
    const [from, to] = this.view;
    this.place(from + beats, to - from);
    if (this.view[0] !== from) this.following = false;
  }

  /** From its start to its end. */
  whole() {
    this.#zoomed = this.#kept = false;
    super.show(0, this.#end);
  }

  follow() {
    this.following = true;
    this.turn();
  }

  /** So that a place the keyboard went to can be seen. */
  reveal(beat: number) {
    if (!this.shows(beat)) this.turn(beat);
  }

  override show(from: number, to: number) {
    this.#kept = false;
    this.#zoomed = true;
    super.show(from, to);
  }

  /** From here on it doesn't stretch or shrink to fit the end. */
  protected keep() {
    if (this.#zoomed) return;
    this.#zoomed = this.#kept = true;
    this.tell();
  }

  protected place(from: number, long: number) {
    if (long >= this.#end - 0.001) return this.whole();
    const most = Math.max(this.#end, this.view[1]); // an agent may have made it shorter than what's being looked at
    const start = Math.max(0, Math.min(most - long, from));
    this.show(start, start + long);
  }

  /** A page that starts with the bar the playhead is in. When that bar is longer than the page, the right part of it. */
  protected turn(beat = this.#playhead) {
    if (!this.#zoomed) return;
    const long = this.view[1] - this.view[0], bar = this.barFrom(Math.max(0, beat));
    this.place(bar + Math.floor(Math.max(0, beat - bar) / long) * long, long);
  }

  /** What's shown stays where it was, unless it's all of it. */
  protected endAt(end: number) {
    if (end === this.#end) return;
    this.#end = end;
    if (!this.#zoomed || (this.#kept && end === this.view[1])) this.whole();
    this.tell();
  }
}

const EMPTY = 8; // bars after the last with music, and how many more come each time the playhead reaches the last of them

type Sung = Pick<Song, "bars" | "time" | "loop" | "end" | "endComing">;

/** Where the last bars that go round end, or will. They can be anywhere. */
const ends = ({ loop }: Sung) => Math.max(0, loop?.now?.to ?? 0, loop?.waiting?.to ?? 0);

/** The song's own. There's one, which the window keeps. */
export class Timeline extends Zooming {
  #song: Sung;
  #playing: boolean | undefined;
  #last = 0;
  #away = 0;

  constructor(song: Sung, playhead = 0) {
    super((view) => barsIn(song, view), playhead, true);
    this.#song = song;
    this.#measure(playhead);
  }

  /** The last bar there is, empty ones too. */
  get last() { return this.#last; }
  /** The bar the playhead is in while it's out of view: below 0 when it's to the left. Otherwise 0. */
  get away() {
    const [from, to] = this.view, at = this.playhead;
    return !this.zoomed || (at >= from && at < to) ? 0 : barAt(this.#song, at) * (at < from ? -1 : 1);
  }

  /** The song may have changed. The view stays where it was, unless it shows all of it. */
  set song(song: Sung) {
    const { bars, time, end, endComing } = this.#song, round = ends(this.#song);
    if (song.bars === bars && song.time === time && ends(song) === round && song.end === end && song.endComing?.at === endComing?.at) return;
    this.#song = song;
    this.use((view) => barsIn(song, view));
    this.#measure(this.playhead);
    this.tell();
  }

  override step(playhead: number, playing: boolean) {
    if (playing && this.#playing === false) this.following = true;
    this.#playing = playing;
    this.#measure(playhead);
    super.step(playhead, playing);
    if (this.away !== this.#away) { // it left the view, or reached another bar out there
      this.#away = this.away;
      this.tell();
    }
  }

  protected override barFrom(beat: number) { return startOf(this.#song, barAt(this.#song, beat)); }

  /** A click on the bar numbers takes the playhead there. If that adds or takes bars at the end, the view stays. */
  stay(there: number) {
    if (this.#lastWith(there) !== this.#last) this.keep();
  }

  #measure(playhead: number) {
    this.#last = this.#lastWith(playhead);
    this.endAt(startOf(this.#song, this.#last + 1));
  }

  #lastWith(playhead: number) {
    // The bars with music, or up to an end that's set or waits to be, whichever is later.
    const set = [this.#song.end, this.#song.endComing?.at].map((at) => (at === undefined ? 0 : barAt(this.#song, at - 0.001)));
    const usual = Math.max(0, this.#song.bars, ...set) + EMPTY, past = barAt(this.#song, playhead) - usual;
    // Bars that go round are always in it.
    const end = ends(this.#song), round = end ? barAt(this.#song, end) - 1 - usual : 0;
    return usual + EMPTY * Math.max(past < 0 ? 0 : 1 + Math.floor(past / EMPTY), Math.ceil(round / EMPTY));
  }
}

/** How long a clip is, and its bars, which are all the same. */
export interface ClipBars { long: number; bar: number; beat: number }

/** A clip's own, below Clips and Sound: whole until a person zooms in. A short loop would turn the page all the time, so it
 *  follows the playhead only when it's asked to. */
export class ClipLine extends Zooming {
  #is: ClipBars;

  constructor(is: ClipBars, wide = 0) {
    super((view) => evenBars(view, is.bar, is.beat), 0, false);
    this.#is = is;
    this.wide = wide;
    this.endAt(is.long);
  }

  /** The clip may have changed. */
  set clip(is: ClipBars) {
    const { long, bar, beat } = this.#is;
    if (is.long === long && is.bar === bar && is.beat === beat) return;
    this.#is = is;
    this.use((view) => evenBars(view, is.bar, is.beat));
    this.endAt(is.long);
    const [from, to] = this.view;
    if (!from && to >= is.long) this.whole();
    else if (from >= is.long) this.place(is.long - (to - from), to - from); // nothing of it was left in sight
    this.tell();
  }

  /** Or stops following. */
  override follow() {
    if (this.following) this.following = false;
    else super.follow();
  }

  protected override barFrom(beat: number) { return Math.floor(beat / this.#is.bar + 1e-9) * this.#is.bar; }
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
