// What the window keeps for a tab while it's away: its zoom, scroll and selection, and where its beats are.
import { useLayoutEffect, useSyncExternalStore } from "react";
import { barsIn, page } from "./bars.ts";
import type { Clip, Song, Track } from "./model.ts";
import type { TabPart } from "./slot.ts";
import { ClipLine, Stretch, type ClipBars } from "./timeline.ts";

/** One tab's things for one track, by name. */
export class Kept {
  readonly #things = new Map<string, unknown>();
  readonly #watching = new Set<() => void>();
  /** How often something in it was changed, for a `Drawing`'s `moves`. */
  changes = 0;

  /** The first time it's asked for, it's `first`. */
  get<T>(name: string, first: T): T {
    if (!this.#things.has(name)) this.#things.set(name, first);
    return this.#things.get(name) as T;
  }
  /** While something moves, such as a scroll: nothing is drawn again for it. */
  put(name: string, to: unknown) {
    this.#things.set(name, to);
    this.changes++;
  }
  set(name: string, to: unknown) {
    this.put(name, to);
    this.#watching.forEach((look) => look());
  }
  watch = (look: () => void) => {
    this.#watching.add(look);
    return () => { this.#watching.delete(look); };
  };
}

/** Like `useState`, but it's still there after the tab was away. */
export function useKept<T>(kept: Kept, name: string, first: T): [T, (to: T) => void] {
  return [useSyncExternalStore(kept.watch, () => kept.get(name, first)), (to) => kept.set(name, to)];
}

/** Runs `show` with what the tab was opened at, before anything is drawn, and once each time it's opened. */
export function useOpened<At>({ opened }: TabPart, show: (at: At) => void) {
  useLayoutEffect(() => { if (opened) show(opened.at as At); }, [opened]);
}

/** Tells a track's clips apart. */
export const clipId = (track: Track, clip: Clip) => { if (clip.id) return clip.id; const slot = track.clips.indexOf(clip); return slot < 0 ? clip.name : String(slot); };

/** One without bars of its own has the song's, where it starts on the timeline, or else the song's first. */
export function clipBars(song: Pick<Song, "time"> & { tracks?: Song["tracks"] }, clip?: Clip): ClipBars {
  const from = clip && !clip.bar ? song.tracks?.flatMap((t) => t.placed).find((p) => p.clip === clip)?.from ?? 0 : 0;
  const { length, beat } = clip?.bar ?? barsIn(song, [from, from + 1])[0]!;
  return { long: clip?.beats ?? 4, bar: length, beat };
}

/** All of it, for one window. */
export class Keeping {
  /** The clip that the editor shows now, as `clipId` has it. */
  shown: string | undefined;
  readonly #kept = new Map<string, Kept>();
  readonly #clips = new Map<string, ClipLine>();
  #near: { time: Song["time"]; page: number; line: Stretch } | undefined;
  #last: Stretch | undefined;

  /** For one slot on one track. */
  of(slot: string, track: string) {
    const key = `${slot} ${track}`;
    let kept = this.#kept.get(key);
    if (!kept) this.#kept.set(key, (kept = new Kept()));
    return kept;
  }

  /** A clip, below Clips and Sound: always the same one, so its zoom and place are kept, also when it gets longer or shorter.
   *  Whoever shows it says when it changes, and how wide it is. */
  clip(song: Pick<Song, "time"> & { tracks?: Song["tracks"] }, track?: Track, clip?: Clip) {
    const key = JSON.stringify([track?.id, track && clip && clipId(track, clip)]);
    let line = this.#clips.get(key);
    if (!line) this.#clips.set(key, (line = new ClipLine(clipBars(song, clip), this.#last?.wide)));
    return (this.#last = line);
  }

  /** The song's bars round the playhead, 16 at a time. */
  near(song: Song, beat: number) {
    if (this.#near?.time !== song.time) {
      const [from, to] = page(song, beat, 16);
      this.#near = { time: song.time, page: from, line: this.#new((r) => barsIn(song, r), [from, to]) };
    }
    return this.#near.line;
  }
  /** Once a frame. It moves on only when the playhead reaches the next 16, so a tab can look elsewhere meanwhile. */
  step(song: Song, beat: number) {
    const [from, to] = page(song, beat, 16), near = this.#near;
    if (!near || near.time !== song.time || near.page === from) return;
    near.page = from;
    near.line.show(from, to);
  }

  /** As wide as the last from the start, so what's worked out from its width, such as the name on the Grid button, doesn't
   *  change and change back. */
  #new = (...[bars, view]: ConstructorParameters<typeof Stretch>) => new Stretch(bars, view, this.#last?.wide);
}
