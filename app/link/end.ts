// What's said when something lands after an end that's set for the song, without having been dragged there.
import type { Said } from "../views/model.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref } from "./messages.ts";

const SAYS = "It’s after the end marker, so it isn’t heard.";

export function endWarning({ dawai, change, say, unsay }: { dawai: Dawai; change: Dawai["edit"]; say: (m: Said) => void; unsay?: (id: string) => void }) {
  const end = () => dawai.song.is("song", "song")?.end;
  const warn = (number?: number) => say({ id: "after end", text: SAYS, ...(number !== undefined && { change: number }), actions: [{ name: "Remove end marker", onPress: () => { unsay?.("after end"); void change([{ set: "song", field: "end" }]); } }] });
  return {
    /** Something that begins at `from`, by that change. */
    from: (from: number, number?: number) => { if (from >= (end() ?? Infinity) - 0.001) warn(number); },
    /** Clips that were just made, by their ids. */
    clips: (ids: readonly (string | undefined)[], number?: number) => {
      const at = end();
      if (at !== undefined && ids.some((id) => ((id === undefined ? undefined : dawai.song.is(id as Ref, "clip")?.at) ?? -Infinity) >= at - 0.001)) warn(number);
    },
  };
}
