// The mixer as the panel below, in Song and in Sound: its bar, and the mixer (panel.tsx). Sound has no track's name in the
// bar, as the track's graph is above, and it's all the panel has there.
import { andOn, useEscape, MixerButton, PanelName, Toggle } from "../editor.tsx";
import type { Keeping } from "../kept.ts";
import { drawn, type Track } from "../model.ts";
import type { Part } from "../slot.ts";
import { useBox } from "../tabs/sound.tsx";
import { lettersOf } from "./letters.ts";
import { Mixer } from "./panel.tsx";

export interface BelowPart {
  part: Omit<Part, "track" | "kept">; keeping: Keeping; selected?: string;
  /** A track was pressed, or with `device` one of its devices. */
  onPress: (track: string, device?: string) => void;
  onHide: () => void;
}

export function MixerPanel({ part: { song, now, act }, keeping, selected, under, onPress, onHide }: BelowPart & { under: "Song" | "Sound" }) {
  const tracks = drawn(song), track = (selected === "main" ? song.master : tracks.find((t) => t.id === selected)) ?? (tracks[0] as Track | undefined);
  // The device of Master's that's chosen.
  const [{ box }] = useBox(keeping.of("sound", "main"));
  useEscape(true, onHide);
  return (
    <section className="editor panel-open mx-panel" aria-label="Mixer">
      <div className="bar" role="group" aria-label="Below">
        {under === "Song" && track && <PanelName track={track} letter={lettersOf(song).get(track.id)} open={false} onPress={() => onPress(track.id)} />}
        <MixerButton open onPress={onHide} />
        <span className="gap" />
        <Toggle open onPress={onHide} />
      </div>
      <Mixer song={song} now={now} act={act} selected={track?.id} device={box} onPress={onPress} />
    </section>
  );
}

/** The panel below Sound while it's shut: its bar. */
export const ShutMixer = ({ onShow }: { onShow: () => void }) => (
  <section className="panel-shut" aria-label="Panel below">
    <MixerButton onPress={() => andOn(onShow, "mixer")} />
    <span className="gap" />
    <Toggle open={false} onPress={onShow} />
  </section>
);
