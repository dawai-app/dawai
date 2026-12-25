// The Sounds tab: the sounds that come with dawai and the song's recordings, each with Add. It says first where one will go.
import { useState, type KeyboardEvent } from "react";
import { Day, List, Row } from "../look/index.ts";
import type { Act, Given, Song } from "./model.ts";

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track. */
export function SoundsPanel({ song, selected, act, onBack, onAdded }: { song: Song; selected?: string; act: Act; onBack: () => void; onAdded: (track: string) => void }) {
  const to = song.tracks.find((t) => t.id === selected && t.free);
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const add = async (row: string, what: Given) => {
    setRefused(undefined);
    const made = await act.addSound(what, to?.id);
    if (made?.wrong) setRefused({ row, text: made.wrong });
    else if (made?.id && !to) onAdded(made.id);
  };
  const row = (id: string, name: string, about: string, what: Given) => (
    <Row key={id} flat title="" what={<><span className="name" title={name}>{name}</span><span className="dim">{about}</span></>}
      refusal={refused?.row === id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined}
      actions={[{ name: "Add", label: `Add ${name}`, onPress: () => void add(id, what) }]} />
  );
  const keys = (e: KeyboardEvent) => {
    if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onBack(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && (e.target as HTMLElement).matches("[data-item]")) { e.preventDefault(); if (!e.repeat) (e.target as HTMLElement).querySelector("button")!.click(); }
  };
  const recordings = song.recordings ?? [];
  return (
    <div className="sounds" onKeyDown={keys}>
      <p className="goes" role="status">{to ? `Adds to ${to.name}` : "Adds a new track"}</p>
      <List label="Sounds" empty="There are no sounds to add yet.">
        {(song.sounds?.length ?? 0) > 0 && <Day>Comes with dawai</Day>}
        {song.sounds?.map((s) => row(s.id, s.name, s.about, { sound: s.id }))}
        {recordings.length > 0 && <Day>In this song</Day>}
        {recordings.map((r) => row(r.id, r.name, "Recording", { sample: r.id }))}
      </List>
    </div>
  );
}
