// How the window is arranged: which panels are open. It's kept in the app's own browser storage, never in the song, so it's
// the same for every song. Everything the window remembers of its arrangement goes through `remembered` and `remember`.
import { useCallback, useRef, useState, useSyncExternalStore } from "react";

export const KEPT = "dawai.window";
/** Under this width there's only room for one of the two panels. `views.css` says the same. */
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

const narrowNow = () => matchMedia(NARROW).matches;
const watch = (changed: () => void) => {
  const query = matchMedia(NARROW);
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
};

const PANELS = ["browser", "agents"] as const;

/** The browser at the left and Agents at the right. `tracks`: how many the song has, or nothing while there's no song.
 *  Each goes by what the person last pressed for it, and until then by the window and the song as they were when the song
 *  came. In a narrow window there's one at most: opening one shuts the other, and of two that were open in a wide one, the
 *  browser shows. Only what was pressed is remembered, so what a narrow window shuts by itself is open again in a wide one. */
export function useSides(tracks: number | undefined): [Sides, (side: keyof Sides, open: boolean) => void] {
  const narrow = useSyncExternalStore(watch, narrowNow);
  const [is, change] = useState<Sides>();
  if (!is && tracks !== undefined) {
    const kept = remembered(), first: Sides = { browser: !narrow || tracks <= 1, agents: false };
    for (const side of PANELS) if (typeof kept[side] === "boolean") first[side] = kept[side];
    change(first);
  }
  const all = is ?? { browser: false, agents: false };
  const shown = narrow && all.browser && all.agents ? { browser: true, agents: false } : all;
  const now = useRef(shown);
  now.current = shown;
  const set = useCallback((side: keyof Sides, open: boolean) => {
    if (now.current[side] === open) return;
    const next = { ...now.current, [side]: open };
    if (open && narrowNow()) next[side === "browser" ? "agents" : "browser"] = false;
    now.current = next; // two in one press build on each other
    remember({ [side]: open });
    change(next);
  }, []);
  return [shown, set];
}
