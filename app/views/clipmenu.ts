// What can be done with a clip from its menu, in Song and in the Clips grid: one list, in the order it's shown. Add yours here. A
// line's keys work without the menu too, while the clip has the keyboard.
import type { MenuItem } from "../look/index.ts";
import { notYet, type Act } from "./model.ts";

/** On the timeline. What it does is to every selected clip, but for Open. */
export interface InSong { view: "Song"; act: Act; open: () => void; rename: () => void; duplicate: () => void; split: () => void; copy: () => void; toClips: () => void; remove: () => void }
export interface InClips { view: "Clips"; act: Act; open: () => void; launch: () => void }

/** `song` and `clips`: what it does in each. Without one, it isn't there. `cannot`: its name in `Act`, while dawai may not do it yet. */
interface Line { name: string; keys?: string; cannot?: string; song?: (clip: InSong) => void; clips?: (clip: InClips) => void }

const LINES: readonly Line[] = [
  { name: "Launch", keys: "↩", cannot: "launch", clips: (c) => c.launch() },
  { name: "Open without launching", keys: "⌥↩", clips: (c) => c.open() },
  { name: "Open", keys: "↩", song: (c) => c.open() },
  { name: "Rename", keys: "⌘R", song: (c) => c.rename() },
  { name: "Duplicate", keys: "⌘D", song: (c) => c.duplicate() },
  { name: "Split", keys: "⌘E", song: (c) => c.split() },
  { name: "Copy", keys: "⌘C", song: (c) => c.copy() },
  { name: "Copy to Clips", song: (c) => c.toClips() },
  { name: "Delete", keys: "⌫", song: (c) => c.remove() },
];

export function clipMenu(clip: InSong | InClips): MenuItem[] {
  return LINES.flatMap(({ name, keys, cannot, song, clips }) => {
    const does = clip.view === "Song" ? song && (() => song(clip)) : clips && (() => clips(clip));
    return does ? [{ name, keys, ...(cannot && { cannot: notYet(clip.act, cannot) }), onPress: does }] : [];
  });
}
