// A track's name among what can be selected: plan/look.md, "Several at once". Shift-click selects it with the others, and its
// menu has "Select". Master can't be among them, nor can a track that's on its way out.
import { SELECTED_SAID, useMenu, useSelectable, useSeveral, type MenuItem } from "../look/index.ts";
import { cancelItem } from "./leaving.tsx";
import type { Act, Track } from "./model.ts";

export function useTrackSelect({ id, leaving }: Pick<Track, "id" | "leaving">) {
  const { store, keys } = useSeveral();
  const key = store && !leaving && id !== "main" ? `track:${id}` : undefined;
  useSelectable(key);
  const selected = key !== undefined && keys.includes(key);
  const several = selected && keys.length > 1 ? store!.about(keys) : undefined;
  const line: MenuItem | undefined = key === undefined ? undefined : { name: selected ? "Deselect" : "Select", onPress: () => store!.toggle(key) };
  /** The menu of one of several: the same for all of them. */
  const all: MenuItem[] | undefined = several && [
    ...(several.also ?? []).map((a) => ({ name: `${a.name} ${keys.length}`, cannot: a.cannot, onPress: a.onPress })),
    line!,
    ...(several.remove ? [{ name: `Remove ${keys.length}`, keys: "⌫", onPress: several.remove }] : []),
  ];
  return {
    line, all, selected,
    attrs: { "data-select": key, "data-selected": selected || undefined, "aria-describedby": selected ? SELECTED_SAID : undefined },
    /** A press on the name. With Shift it only selects, which the window has seen to. A plain one lets all go and opens. */
    press(e: { shiftKey: boolean }, open: () => void) {
      // While something is picked for a connection, presses are the picking's.
      if (!store?.off) {
        if (e.shiftKey && key !== undefined) return;
        store?.clear();
      }
      open();
    },
  };
}

/** A name that has no menu but this, and Cancel while the track is on its way out. */
export function useNameMenu(act: Act, track: Track) {
  const { line, all, attrs, press } = useTrackSelect(track);
  const { props, menu } = useMenu(track.name, track.leaving ? [cancelItem(act, track.leaving)] : all ?? (line && [line]));
  return { props: { ...props, ...attrs }, menu, press };
}
