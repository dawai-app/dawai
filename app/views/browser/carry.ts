// Where a row of the browser can be let go, and what's said meanwhile. The drag itself is the one that moves devices:
// graph/move.tsx. Say only what's certain: whether dawai takes it is its own to say, at the drop.
import { NEW, type Place } from "../graph/places.ts";
import { nearestPlace, notInNotes, trackAt, type Aim } from "../graph/move.tsx";
import { channels, type Song, type Track } from "../model.ts";

/** Where it was let go: a track, or without one a new track. `instead`: it takes the place of the track's sound. `place`:
 *  an effect goes exactly there, and not to the end. `row`: the sample also gets a clip in that row of the track's, "new"
 *  for one that's to be made. */
export interface Drop { to?: string; instead?: boolean; place?: Place; row?: string }

export type Sort = "effect" | "sample" | "instrument" | `rack ${"effect" | "control" | "instrument"}`;

/** It has no sound of its own, and others play through it. */
const playsOthers = (t: Track) => !t.free && !t.nodes.some((n) => n.holds || !n.takes);

export function aimFor(song: Song, sort: Sort, pointer: { x: number; y: number }, drop: (at: Drop) => void, once?: string /* an effect's name, when it can't go in a Notes box */): Aim {
  const under = document.elementFromPoint(pointer.x, pointer.y);
  if (!under) return {};
  // A rack of effects, or of only controls, goes where an effect does. An instrument rack goes where an instrument does.
  const rack = sort.startsWith("rack "), effect = sort === "effect" || sort === "rack effect" || sort === "rack control";
  const button = under.closest("button");
  if (button && ["+ Track", "Add a track"].includes(button.textContent!)) {
    return effect ? { says: "Effects need a track", cannot: true, over: button } : { says: "New track", over: button, go: () => drop({}) };
  }
  // A graph of one track: the whole of it stands for that track, and an effect goes in exactly where it's let go.
  const patch = under.closest(".patch"), graph = patch?.querySelector<HTMLElement>("[data-graph]");
  const found = trackAt(under), id = graph?.dataset.graph ?? found?.id, track = id === undefined ? undefined : channels(song).find((t) => t.id === id);
  if (!track) return {};
  const named = patch ?? found!.at;
  // A column of Clips or of the mixer is drawn as several things, one under another. A send's name stands apart at the
  // left, so it's marked by itself.
  const columns = !patch && !named.matches(".mx-to") && named.closest(".clips, .mx");
  const mark: Aim = columns ? { around: around(columns, named, track.id) } : { over: named };
  // It has no place in the sound, so no line is shown.
  if (sort === "rack control") return { says: `To ${track.name}`, ...mark, go: () => drop({ to: track.id }) };
  if (effect) {
    // A rack can't go into a Notes box or another rack: the line stands before or after it.
    if (rack) {
      const nearest = graph && nearestPlace(graph, track, NEW, pointer, false, undefined, true);
      return { says: `To ${track.name}`, ...(nearest ? { line: nearest.line, over: nearest.ground } : mark), go: () => drop({ to: track.id, place: nearest?.place }) };
    }
    // An open rack is drawn as a frame with its devices beside it, so there are places between them.
    const open = (rack: string) => !!graph!.querySelector(`[data-rack][data-box-id="${CSS.escape(rack)}"]:not([data-part])`);
    const nearest = graph && nearestPlace(graph, track, NEW, pointer, false, open);
    if (once && nearest && nearest.place.on !== track.id) return { says: notInNotes(once), cannot: true, over: nearest.ground };
    return { says: `To ${track.name}`, ...(nearest ? { line: nearest.line, over: nearest.ground } : mark), go: () => drop({ to: track.id, place: nearest?.place }) };
  }
  if (track.id === "main" || playsOthers(track as Track)) return { says: `Only effects can go on ${track.name}`, cannot: true, ...mark };
  const { free, clips, lingering } = track as Track;
  // An empty slot gets the sample and a clip that plays it.
  const slot = sort === "sample" && free ? under.closest<HTMLElement>(".clips [data-slot]") : null, r = Number(slot?.dataset.slot!.split(":")[1]);
  if (slot && !clips[r] && !lingering?.some((l) => l.slot === r)) return { says: `New clip on ${track.name}`, over: slot, go: () => drop({ to: track.id, row: song.rows?.[r]?.id ?? "new" }) };
  // An instrument rack takes the place of the rack that the sound is in, with its effects, and of every other sound.
  const sounds = track.nodes.filter((n) => !n.inside && (n.holds || !n.takes)), within = rack ? sounds.find((n) => n.rack !== undefined)?.rack : undefined;
  const old = song.racks?.find((r) => r.id === within)?.name, more = new Set(sounds.filter((n) => n.rack !== within).map((n) => n.rack ?? n.id)).size;
  const replaces = old === undefined ? "the sound" : `${old}${more ? ` and ${more} more` : ""}`;
  return { says: free ? `To ${track.name}` : `Replaces ${replaces} on ${track.name}`, ...mark, go: () => drop({ to: track.id, instead: !free }) };
}

/** The room a track's column takes, as far as it's seen: what has scrolled away, or given way in a low window, isn't
 *  outlined over what stands beside it. */
function around(columns: Element, named: Element, track: string) {
  const all = [...columns.querySelectorAll(`[data-drop-track="${CSS.escape(track)}"]:not(.mx-to)`), named];
  // What isn't shown measures nothing, at the window's corner.
  const boxes = all.filter((e) => e.getClientRects().length).map((e) => e.getBoundingClientRect());
  const views = [columns, named.closest(".mx-tracks") ?? columns].map((e) => e.getBoundingClientRect());
  // Clips keeps its scenes at the left, over whatever scrolls under them.
  const scenes = columns.querySelector(".corner")?.getBoundingClientRect();
  const left = Math.max(Math.min(...boxes.map((b) => b.left)), ...views.map((v) => v.left), scenes?.right ?? 0);
  const top = Math.max(Math.min(...boxes.map((b) => b.top)), ...views.map((v) => v.top));
  const right = Math.min(Math.max(...boxes.map((b) => b.right)), ...views.map((v) => v.right));
  const bottom = Math.min(Math.max(...boxes.map((b) => b.bottom)), ...views.map((v) => v.bottom));
  return { left, top, width: right - left, height: bottom - top };
}
