// What a track or a clip that's removed but still heard shows and can do, the same in all three views.
import { Mark, useMenu } from "../look/index.ts";
import { cancelWords, notYet, type Act, type Leaving, type Track } from "./model.ts";

export const cancelItem = (act: Act, leaving: Leaving) => ({ name: cancelWords(leaving), cannot: notYet(act, "cancel"), onPress: () => act.cancel(leaving.change) });

/** What a screen reader hears after its name: "goes at bar 20, asked for by Moss". */
export const saidLeaving = ({ words, who }: Leaving) => `${words[0]!.toLowerCase()}${words.slice(1)}, asked for by ${who.name}`;

/** "▲ Goes at bar 20". Pressing it shows the change in About to land. */
export function Goes({ track, act }: { track: Track; act: Act }) {
  const { who, words, change } = track.leaving!;
  return (
    <button type="button" className="goes-words" title={words} aria-label={`${track.name} ${saidLeaving(track.leaving!)}. Show it in About to land`} onClick={() => act.showChange?.(change)}>
      <Mark who={who} />
      <span>{words}</span>
    </button>
  );
}

/** The menu of a name that has none of its own: only Cancel, while the track is on its way out. */
export function useLeavingMenu(act: Act, { name, leaving }: Track) {
  return useMenu(name, leaving && [cancelItem(act, leaving)]);
}
