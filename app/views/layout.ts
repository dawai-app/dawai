// How the window is arranged: which panels are open. It's kept in the app's own browser storage, never in the song, so it's
// the same for every song. Everything the window remembers of its arrangement goes through `remembered` and `remember`.
import { useCallback, useRef, useState, useSyncExternalStore } from "react";

export const KEPT = "dawai.window";
/** Under this width there's only room for one of the two panels. `frame.css` says the same. */
const NARROW = "(width < 1200px)";

export function remembered(): Record<string, unknown> {
  try {
    return { ...(JSON.parse(localStorage.getItem(KEPT) ?? "{}") as object) };
  } catch {
    return {}; // the browser has none, or it's not ours
  }
}
export function remember(by: Record<string, unknown>) {
  try {
    localStorage.setItem(KEPT, JSON.stringify({ ...remembered(), ...by }));
  } catch {} // then it's forgotten when the window closes
}

/** The row behind "Pinned": shut until it's pressed, and then open until it's pressed again. */
export function usePinned(): [boolean, (open: boolean) => void] {
  const [is, change] = useState(() => remembered().pinned === true);
  const set = useCallback((open: boolean) => { remember({ pinned: open }); change(open); }, []);
  return [is, set];
}

export interface Sides { browser: boolean; agents: boolean }

/** Under this height the mixer and the panel below don't both fit under Clips. `clips.css` says the same. */
const LOW = "(height < 660px)";

const media = (says: string) => {
  const now = () => matchMedia(says).matches;
  const watch = (changed: () => void) => {
    const query = matchMedia(says);
    query.addEventListener("change", changed);
    return () => query.removeEventListener("change", changed);
  };
  return { now, use: () => useSyncExternalStore(watch, now) };
};
const narrow = media(NARROW), low = media(LOW);
export const useLow = low.use;

/** The views that have the panel below to open and shut. */
export type Below = "Song" | "Clips";

/** Whether the panel below is open, in each view by itself. Until the person says, it's open in Clips and shut in Song, and
 *  in a window that's narrow when it opens shut in both. Making it narrower later shuts nothing under a person's hand.
 *  `shown`: it starts open, and that isn't remembered. */
export function useBelow(shown?: boolean): [Record<Below, boolean>, (view: Below, open: boolean) => void] {
  const [small] = useState(narrow.now);
  const [pressed, change] = useState<Partial<Record<Below, boolean>>>(() => {
    const kept = remembered().below as Partial<Record<Below, boolean>> | undefined;
    return shown ? { Song: true, Clips: true } : { Song: kept?.Song, Clips: kept?.Clips };
  });
  const set = useCallback((view: Below, open: boolean) => {
    remember({ below: { ...(remembered().below as object), [view]: open } });
    change((was) => ({ ...was, [view]: open }));
  }, []);
  return [{ Song: pressed.Song ?? false, Clips: pressed.Clips ?? !small }, set];
}

/** The views whose panel below can show the mixer. */
export type Mixed = "Song" | "Sound";

/** Whether the panel below shows the mixer, in each view by itself. In Song it may be shut and still show the mixer the next
 *  time, so `useBelow` says whether it's open there. In Sound the mixer stands where the editor does. */
export function useMixer(): [Record<Mixed, boolean>, (view: Mixed, on: boolean) => void] {
  const [is, change] = useState<Record<Mixed, boolean>>(() => ({ Song: false, Sound: false, ...(remembered().mixer as Partial<Record<Mixed, boolean>> | undefined) }));
  const set = useCallback((view: Mixed, on: boolean) => {
    remember({ mixer: { ...(remembered().mixer as object), [view]: on } });
    change((was) => (was[view] === on ? was : { ...was, [view]: on }));
  }, []);
  return [is, set];
}

const PANELS = ["browser", "agents"] as const;

/** The browser at the left and Agents at the right. `tracks`: how many the song has, or nothing while there's no song.
 *  Each goes by what the person last pressed for it, and until then by the window and the song as they were when the song
 *  came. In a narrow window there's one at most: opening one shuts the other, and of two that were open in a wide one, the
 *  browser shows. Only what was pressed is remembered, so what a narrow window shuts by itself is open again in a wide one. */
export function useSides(tracks: number | undefined): [Sides, (side: keyof Sides, open: boolean) => void] {
  const small = narrow.use();
  // `shut`: the one a narrow window holds shut, since the other was opened.
  const [is, change] = useState<Sides & { shut?: keyof Sides }>();
  if (!is && tracks !== undefined) {
    const kept = remembered(), first: Sides = { browser: !small || tracks <= 1, agents: false };
    for (const side of PANELS) if (typeof kept[side] === "boolean") first[side] = kept[side];
    change(first);
  }
  const all: Sides & { shut?: keyof Sides } = is ?? { browser: false, agents: false };
  const shut = small ? all.shut ?? (all.browser && all.agents ? "agents" : undefined) : undefined;
  const shown: Sides = { browser: all.browser && shut !== "browser", agents: all.agents && shut !== "agents" };
  const now = useRef({ all, shown });
  now.current = { all, shown };
  const set = useCallback((side: keyof Sides, open: boolean) => {
    const { all, shown } = now.current;
    if (shown[side] === open) return;
    const next = { ...all, [side]: open };
    // A wide window holds nothing shut, so pressing there forgets it.
    if (!narrow.now()) next.shut = undefined;
    else if (open) next.shut = side === "browser" ? "agents" : "browser";
    now.current = { all: next, shown: { ...shown, [side]: open, ...(open && next.shut && { [next.shut]: false }) } }; // two in one press build on each other
    remember({ [side]: open });
    change(next);
  }, []);
  return [shown, set];
}
