// The Sounds tab: dawai's instruments and effects and the song's recordings, each with Add. It says where one will go.
import { useState, type KeyboardEvent } from "react";
import { Day, List, Row } from "../look/index.ts";
import type { Act, Given, Song } from "./model.ts";

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track.
 *  `onEffect`: a new box, last on a track. */
export function SoundsPanel({ song, selected, act, onBack, onAdded, onEffect }: { song: Song; selected?: string; act: Act; onBack: () => void; onAdded: (track: string) => void; onEffect: (track: string, box: string) => void }) {
  const on = song.tracks.find((t) => t.id === selected), to = on?.free ? on : undefined; // an effect goes on any track
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const add = async (row: string, what: Given, effect: boolean) => {
    setRefused(undefined);
    const track = effect ? on : to, made = await act.addSound(what, track?.id);
    if (made?.wrong) setRefused({ row, text: `${made.wrong} Nothing was added.` });
    else if (!made?.id) return;
    else if (effect) onEffect(track!.id, made.id);
    else if (!track) onAdded(made.id);
  };
  const row = (id: string, name: string, about: string, what: Given, effect = false) => (
    <Row key={id} flat title="" what={<><span className={"sound" in what ? "name own" : "name"} title={name}>{name}</span><span className="dim" title={about}>{about}</span></>}
      refusal={refused?.row === id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined}
      actions={[{ name: "Add", label: `Add ${name}`, cannot: effect && !on ? "Select a track first." : undefined, onPress: () => void add(id, what, effect) }]} />
  );
  const keys = (e: KeyboardEvent) => {
    if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onBack(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && (e.target as HTMLElement).matches("[data-item]")) { e.preventDefault(); if (!e.repeat) (e.target as HTMLElement).querySelector("button")!.click(); }
  };
  const recordings = song.recordings ?? [], sounds = song.sounds ?? [];
  const instruments = sounds.filter((s) => s.sort !== "effect"), effects = sounds.filter((s) => s.sort === "effect");
  return (
    <div className="sounds" onKeyDown={keys}>
      <p className="goes" role="status">{to ? `Adds to ${to.name}` : "Adds a new track"}</p>
      <List label="Sounds" empty="There are no sounds to add yet.">
        {instruments.length > 0 && <Day>Instruments</Day>}
        {instruments.map((s) => row(s.id, s.name, s.about, { sound: s.id }))}
        {effects.length > 0 && <Day>Effects<span className="where" role="status">{on ? `At the end of ${on.name}` : "Select a track first."}</span></Day>}
        {effects.map((s) => row(s.id, s.name, s.about, { sound: s.id }, true))}
        {recordings.length > 0 && <Day>In this song</Day>}
        {recordings.map((r) => row(r.id, r.name, "Recording", { sample: r.id }))}
      </List>
    </div>
  );
}
