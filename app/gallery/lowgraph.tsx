// The low graph on the song that a program sends, in a panel of the height it gets below Song and Clips: ?lowgraph, or
// ?lowgraph&pretend= one of those in pretend.tsx. The line above it is only the gallery's: the window has its own.
import { useCallback, useEffect, useState } from "react";
import { Notices } from "../look/index.ts";
import { Connects, useConnecting } from "../views/connecting.tsx";
import { LowGraph } from "../views/graph/low.tsx";
import { Keeping } from "../views/kept.ts";
import { drawn, type Track } from "../views/model.ts";
import { Guard } from "../views/row.tsx";
import type { Open, Opened, TabPart } from "../views/slot.ts";
import type { Window } from "../views/window.tsx";
import "./lowgraph.css";

export function Low({ song, now, act, trouble, said = [], onSaid = () => {}, first }: Parameters<typeof Window>[0]) {
  const [selected, select] = useState(first?.selected), [opened, setOpened] = useState<Opened>();
  const [keeping] = useState(() => new Keeping()), [barEnd, setBarEnd] = useState<Element | null>(null);
  const open = useCallback<Open>((what) => { select(what.track); setOpened({ ...what }); }, []);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]);
  const { connecting, bar, ask: lit, menus } = useConnecting({ song, act, over: !!trouble, open, selected, onList() {}, onNamed() {}, onFade() {} });
  const tracks = drawn(song);
  const track = ((selected === "main" ? song.master : tracks.find((t) => t.id === selected)) ?? tracks[0]) as Track | undefined;
  const tab: TabPart | undefined = track && {
    song, now, act, open, grid: { by: "zoom", triplets: false }, onGrid() {}, track, barEnd, kept: keeping.of("sound", track.id), alongSong: false,
    opened: opened?.track === track.id ? opened : undefined, addClip: () => void act.addClip(track.id), inSong: { line: keeping.near(song, now.beat()), at: now.beat },
  };
  return (
    <Connects value={connecting}>
      <div className="low-page">
        <main className="view">{bar}</main>
        <section className="low-panel" aria-label={track?.name ?? "Track"}>
          <div className="low-bar">
            {[...tracks, ...(song.master ? [song.master] : [])].map((t) => <button type="button" key={t.id} aria-pressed={t.id === track?.id} onClick={() => select(t.id)}>{t.name}</button>)}
            <span className="bar-end" ref={setBarEnd} />
          </div>
          {tab ? <Guard key={tab.track.id} name="Sound"><LowGraph {...tab} /></Guard> : <p className="dim">No tracks yet</p>}
        </section>
      </div>
      <Notices messages={said} onGone={onSaid} />
      {lit}{menus}
    </Connects>
  );
}
