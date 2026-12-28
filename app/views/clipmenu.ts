// What can be done with a clip from its menu, in Song and in the Clips grid: one list, in the order it's shown. Add yours here. A
// line's keys work without the menu too, while the clip has the keyboard.
import type { MenuItem } from "../look/index.ts";
import { notYet, type Act } from "./model.ts";

/** On the timeline. What it does is to every selected clip, but for Open. */
export interface InSong { view: "Song"; act: Act; id?: string; open: () => void; rename: () => void; duplicate: () => void; split: () => void; copy: () => void; toClips: () => void; sample?: Sampled; remove: () => void }
export interface InClips { view: "Clips"; act: Act; id?: string; open: () => void; launch: () => void; rename: () => void; duplicate: () => void; cut: () => void; copy: () => void; paste?: () => void; sample?: Sampled; remove: () => void; select?: MenuItem; many?: number }

/** Turning one clip into a sample: `ask` asks what should become of the ring. `empty`: it has no notes. */
interface Sampled { empty: boolean; ask: () => void }

/** `song` and `clips`: what it does in each. Without one, it isn't there. `cannot`: its name in `Act`, while dawai may not do it yet. */
interface Line { name: string; keys?: string; cannot?: string; song?: (clip: InSong) => void; clips?: (clip: InClips) => void }

const SAMPLE = "Bounce to sample…";

const LINES: readonly Line[] = [
  { name: "Launch", keys: "↩", cannot: "launch", clips: (c) => c.launch() },
  { name: "Open without launching", keys: "⌥↩", clips: (c) => c.open() },
  { name: "Open", keys: "↩", song: (c) => c.open() },
  { name: "Rename", keys: "⌘R", song: (c) => c.rename(), clips: (c) => c.rename() },
  { name: "Duplicate", keys: "⌘D", song: (c) => c.duplicate(), clips: (c) => c.duplicate() },
  { name: "Split", keys: "⌘E", song: (c) => c.split() },
  { name: "Cut", keys: "⌘X", clips: (c) => c.cut() },
  { name: "Copy", keys: "⌘C", song: (c) => c.copy(), clips: (c) => c.copy() },
  { name: "Paste", keys: "⌘V", clips: (c) => c.paste?.() }, // only there once something is copied
  { name: "Copy to Clips", song: (c) => c.toClips() },
  { name: SAMPLE, song: (c) => c.sample?.ask(), clips: (c) => c.sample?.ask() }, // only there for one clip
  { name: "Remove", keys: "⌫", song: (c) => c.remove(), clips: (c) => c.remove() },
];

export function clipMenu(clip: InSong | InClips): MenuItem[] {
  const lines = LINES.flatMap(({ name, keys, cannot, song, clips }): MenuItem[] => {
    const does = clip.view === "Song" ? song && (() => song(clip)) : clips && !(name === "Paste" && !clip.paste) ? () => clips(clip) : undefined;
    if (name === SAMPLE) return clip.sample ? [{ name, cannot: notYet(clip.act, clip.view === "Song" ? "sample" : "sampleRound") ?? (clip.sample.empty ? "This clip has no notes." : undefined), onPress: does! }] : [];
    return does ? [{ name, keys, ...(cannot && { cannot: notYet(clip.act, cannot) }), onPress: does }] : [];
  });
  if (clip.view === "Clips" && clip.many) {
    // Of several selected, what's done to one alone is only what's about the one the menu is on.
    const all = lines.filter((l) => l.name !== "Duplicate" && l.name !== SAMPLE).map((l) => (l.name === "Remove" ? { ...l, name: `Remove ${clip.many}` } : l));
    return selecting(all, clip.select);
  }
  const all = clip.view === "Clips" ? selecting(lines, clip.select) : lines;
  return clip.id === undefined ? all : [...all, ...playerMenu(clip.act, clip.id, "Add player")];
}

/** "Select" or "Deselect" stands after "Rename". */
function selecting(lines: MenuItem[], select: MenuItem | undefined) {
  const after = lines.findIndex((l) => l.name === "Rename") + 1;
  return select ? [...lines.slice(0, after), select, ...lines.slice(after)] : lines;
}

/** The two ready-made players, for one clip. */
export function playerMenu(act: Act, clip: string, heading: string): MenuItem[] {
  return ([["vary", "Vary the notes"], ["repeat", "Repeat some notes"]] as const).map(([which, name], i) => ({ name, ...(i === 0 && { heading }), cannot: notYet(act, "addPlayer"), onPress: () => act.addPlayer(clip, which) }));
}
