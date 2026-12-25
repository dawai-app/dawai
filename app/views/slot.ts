// What a lane, a tab, a drawing over a track and a note tool are given, and what each gives back. Each is one file in
// lanes/, tabs/, over/ or tools/ with a `default` made by one of the four functions below. slots.ts finds them by name.
//
// None of them owns any of the song: they read it and send actions. If one fails, it says so and the rest carry on.
//
// One rule for keys, scrolling and dragged things: what you take, call `preventDefault` on. What you leave goes on: keys and
// dragged things to the window, and in Song, scrolling to the page or the timeline. There you only hear of a scroll that began
// on you. A box that scrolls by itself needs nothing. Listen for `wheel` with `passive: false`, not with `onWheel`.
import type { ReactNode } from "react";
import type { Snap } from "./grid.tsx";
import type { Kept } from "./kept.ts";
import type { Act, Clip, Now, Song, Track } from "./model.ts";
import type { Stretch, Timeline } from "./timeline.ts";

/** What every one of them gets, as one object, so more can be added without changing any. */
export interface Part extends Snap { song: Song; track: Track; now: Now; act: Act; open: Open; kept: Kept }

/** Opens a tab at something in it, such as a box: from a lane, the mixer, the Sound view or another tab. What `at` holds is up
 *  to the tab: use the function its file exports for it, such as `openSound`. Each call counts, also for the same place again. */
export type Open = (what: Opened) => void;
export interface Opened { tab: string; track: string; at?: unknown }

interface Listed {
  order: number; // where it comes among the others of its kind, lowest first
  for?: (track: Track) => boolean; // every track, without it
}

/* ---- A tab: below Clips and Sound, and a row of an open track in Song ---- */

export interface Tab extends Listed {
  name: (track: Track) => string; // such as "Steps" on drums and "Notes" on the rest
  row?: { order?: number; name?: string }; // where that's different in an open track
  /** It's about the clip, so the editor says which one. */
  ofClip?: boolean;
  Show: (p: TabPart) => ReactNode;
  /** In an open track, in place of `Show`: any number of `LaneRow`s, from row.tsx, each with what's beside it. */
  Rows?: (p: TabPart) => ReactNode;
  /** Its tools: under its name in an open track, and above it below Clips and Sound. */
  Tools?: (p: TabPart) => ReactNode;
}
/** Another tab takes its place by taking it away, so one that isn't showing draws nothing. What it should find again when it's
 *  back, such as its zoom, it keeps in `kept`: that's kept for each track, and it's the same in both places. */
export interface TabPart extends Part {
  /** Along the song: the bars round the playhead, or in an open track the window's `Timeline`. */
  inSong: Along;
  /** Along the clip being looked at, if there is one: from end to end, or in an open track where it is in the song. Below Clips
   *  and Sound the tab says how wide `line` is, with `useWide` on what it draws in, so it can keep room beside it. */
  inClip?: Along & {
    clip: Clip;
    id: string; // tells a track's clips apart, for what's kept for each
    from: number; // where it starts on `line`
    until: number; // and ends. In between it repeats
    into: number; // how far into its loop it starts
    heard: () => boolean; // it's what sounds on the track now. The playhead goes over it either way. Read it while drawing
  };
  openTrack: boolean; // it's a row of an open track, not below Clips or Sound
  /** In an open track: the rows show the clip that starts there on the song. */
  showClip?: (from: number) => void;
  /** What it was opened at, once: use `useOpened`. */
  opened?: Opened;
}
/** `line`: where a beat is. `at`: where the playhead is, in the same beats. Read both while drawing. */
export interface Along { line: Stretch; at: () => number }
export const tab = (tab: Tab) => tab;

/* ---- Lanes: more rows of an open track, for what has no tab ---- */

/** `Show` gives any number of `LaneRow`s, from row.tsx, each with what's beside it. What they show needn't be this track's. */
export interface Lanes extends Listed { name: string; Show: (p: LanePart) => ReactNode } // `order`: among the tabs' rows. `name`: said if it fails
export interface LanePart extends Part { line: Timeline }
export const lanes = (lanes: Lanes) => lanes;

/* ---- A drawing over a track's clips in Song. It can't be pressed ---- */

/** `still` is kept until something in its list changes, and is under everything that moves. `moving` is drawn again when the
 *  playhead, the view, the size, the song or `kept` changes.
 *  A flag can have both: its line in one, and its shape in the other. The playhead is drawn last, over all of them. */
export interface Over extends Listed {
  /** Said if it fails, such as "Flags". */
  name: string;
  /** `line.view` and `line.bars()` can go in the list as they are. The size is in it already. */
  still?: { when: (p: LanePart) => readonly unknown[]; draw: (c: CanvasRenderingContext2D, w: number, h: number, p: LanePart) => void };
  moving?: (c: CanvasRenderingContext2D, w: number, h: number, p: LanePart) => void;
  /** Whatever else `moving` reads that changes by itself: `now.meter(track.id)()`, or something of your own outside React. Without it that
   *  stands still while paused. */
  moves?: (p: LanePart) => readonly unknown[];
}
export const over = (over: Over) => over;

/* ---- Buttons beside the note tools ---- */

export interface Tools extends Listed { name: string; buttons: (p: ToolPart) => readonly ToolButton[] } // `name`: said if it fails
export interface ToolButton {
  id: string; // stays the same while its form is open
  name: string;
  about?: string; // what it does, said when it's pointed at
  off?: string; // why it can't be used now, such as "The grid is off"
  cannot?: string; // the same, for what dawai can't do yet: `notYet` in model.ts
  /** What it does at once. */
  press?: () => void;
  /** Or a small form it opens. It stays as it is while the song changes. Work that goes on after it's closed isn't kept in it. */
  Form?: (p: ToolPart & { close: () => void }) => ReactNode;
}
export interface ToolPart extends Part {
  step: () => string; // what the Grid menu says is in use now, such as "1/16 T". Asked when a button is pressed
  clip?: Clip; // the one being looked at
  stretch?: readonly [from: number, to: number]; // what's selected in it, in beats from where its loop begins
  notes?: readonly string[]; // the selected notes' ids
  bars?: readonly [from: number, to: number]; // what's selected on the timeline, in the song's beats, if this track is among them
}
export const tools = (tools: Tools) => tools;

/* ---- All of them ---- */

/** Each by its file's name, in order. */
export interface Slots {
  tabs: readonly (Tab & { id: string })[];
  lanes: readonly (Lanes & { id: string })[];
  over: readonly (Over & { id: string })[];
  tools: readonly (Tools & { id: string })[];
}

/** `files`: what's in each file, by its path. */
export const listed = <T extends Listed>(files: Record<string, T>) =>
  Object.entries(files).map(([path, what]) => ({ ...what, id: path.replace(/^.*\/|\.tsx?$/g, "") })).sort((a, b) => a.order - b.order || (a.id < b.id ? -1 : 1));
export const forTrack = <T extends Listed>(all: readonly T[], track: Track) => all.filter((x) => x.for?.(track) ?? true);
