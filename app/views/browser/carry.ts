// Where a row of the browser can be let go, and what's said meanwhile. The drag itself is the one that moves devices:
// graph/move.tsx. Say only what's certain: whether dawai takes it is its own to say, at the drop.
import { NEW, type Place } from "../graph/places.ts";
import { nearestPlace, trackAt, type Aim } from "../graph/move.tsx";
import { channels, type Song, type Track } from "../model.ts";

/** Where it was let go: a track, or without one a new track. `instead`: it takes the place of the track's sound. `place`:
 *  an effect goes exactly there, and not to the end. */
export interface Drop { to?: string; instead?: boolean; place?: Place }

/** It has no sound of its own, and others play through it. */
const playsOthers = (t: Track) => !t.free && !t.nodes.some((n) => n.holds || !n.takes);

export function aimFor(song: Song, effect: boolean, pointer: { x: number; y: number }, drop: (at: Drop) => void): Aim {
  const under = document.elementFromPoint(pointer.x, pointer.y);
  if (!under) return {};
  const button = under.closest("button");
  if (button && ["+ Track", "Add a track"].includes(button.textContent!)) {
    return effect ? { says: "Effects need a track", cannot: true, over: button } : { says: "New track", over: button, go: () => drop({}) };
  }
  // A graph of one track: the whole of it stands for that track, and an effect goes in exactly where it's let go.
  const patch = under.closest(".patch"), graph = patch?.querySelector<HTMLElement>("[data-graph]");
  const found = trackAt(under), id = graph?.dataset.graph ?? found?.id, track = id === undefined ? undefined : channels(song).find((t) => t.id === id);
  if (!track) return {};
  const named = patch ?? found!.at;
  // A column of Clips or of the mixer is drawn as several things, one under another.
  const columns = !patch && named.closest(".clips, .mx");
  const mark: Aim = columns ? { around: around([...columns.querySelectorAll(`[data-drop-track="${CSS.escape(track.id)}"]`), named]) } : { over: named };
  if (effect) {
    // An open rack is drawn as a frame with its devices beside it, so there are places between them.
    const open = (rack: string) => !!graph!.querySelector(`[data-rack][data-box-id="${CSS.escape(rack)}"]:not([data-part])`);
    const nearest = graph && nearestPlace(graph, track, NEW, pointer, false, open);
    return { says: `To ${track.name}`, ...(nearest ? { line: nearest.line, over: nearest.ground } : mark), go: () => drop({ to: track.id, place: nearest?.place }) };
  }
  if (track.id === "main" || playsOthers(track as Track)) return { says: `Only effects can go on ${track.name}`, cannot: true, ...mark };
  const { free } = track as Track;
  return { says: free ? `To ${track.name}` : `Replaces the sound on ${track.name}`, ...mark, go: () => drop({ to: track.id, instead: !free }) };
}

/** The room that all of them take together. */
function around(all: readonly Element[]) {
  const boxes = all.map((e) => e.getBoundingClientRect()), left = Math.min(...boxes.map((b) => b.left)), top = Math.min(...boxes.map((b) => b.top));
  return { left, top, width: Math.max(...boxes.map((b) => b.right)) - left, height: Math.max(...boxes.map((b) => b.bottom)) - top };
}
