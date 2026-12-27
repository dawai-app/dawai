// The mixer in the panel below, on the song that a program sends: ?lowmixer&pretend= one of those in pretend.tsx, under Sound,
// or with &view=Song under Song. It stands in the window's place, with no more of the window than the mixer needs: the graph
// above is the window's own, and so is the one a track's name opens under Song. Song itself is only a blank here.
import { useCallback, useEffect, useState } from "react";
import { Notices } from "../look/index.ts";
import { Connects, useConnecting } from "../views/connecting.tsx";
import { GraphView } from "../views/graph/large.tsx";
import { LowGraph } from "../views/graph/low.tsx";
import { Keeping } from "../views/kept.ts";
import { Mixer, PanelBar, usePanelKeys, type Shows } from "../views/mixer/panel.tsx";
import { drawn, type Track } from "../views/model.ts";
import { Guard } from "../views/row.tsx";
import type { Open, Opened, TabPart } from "../views/slot.ts";
import { slots } from "../views/slots.ts";
import { openSound } from "../views/tabs/sound.tsx";
import type { Window } from "../views/window.tsx";
import "../views/views.css";
import "./lowgraph.css";
import "./lowmixer.css";

export function LowMixer({ song, now, act, trouble, said = [], onSaid = () => {}, first }: Parameters<typeof Window>[0]) {
  const under = new URLSearchParams(location.search).get("view") === "Song" ? "Song" : "Sound";
  const [selected, select] = useState(first?.selected), [device, setDevice] = useState<string>(), [opened, setOpened] = useState<Opened>();
  const [panel, setPanel] = useState<{ shown: Shows; open: boolean }>({ shown: "mixer", open: true });
  const [keeping] = useState(() => new Keeping()), [barEnd, setBarEnd] = useState<Element | null>(null);
  const open = useCallback<Open>((what) => { select(what.track); setOpened({ ...what }); }, []);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]);
  const onShow = (shown: Shows, on: boolean) => setPanel({ shown, open: on });
  usePanelKeys({ ...panel, onShow });
  const { connecting, bar, menus } = useConnecting({ song, act, over: !!trouble, open, selected, onList() {}, onNamed() {}, onFade() {} });
  const tracks = drawn(song);
  const track = ((selected === "main" ? song.master : tracks.find((t) => t.id === selected)) ?? tracks[0]) as Track | undefined;
  const press = (to: string, box?: string) => {
    select(to);
    setDevice(box);
    if (box !== undefined) openSound(open, to, { box });
    if (under === "Song") setPanel({ shown: "track", open: true });
  };
  const tab: TabPart | undefined = track && {
    song, now, act, open, grid: { by: "zoom", triplets: false }, onGrid() {}, track, barEnd, kept: keeping.of("sound", track.id), alongSong: false,
    opened: opened?.track === track.id ? opened : undefined, addClip: () => void act.addClip(track.id), inSong: { line: keeping.near(song, now.beat()), at: now.beat },
  };
  return (
    <Connects value={connecting}>
      <div className="low-page">
        <main className="view">
          {bar}
          {under === "Sound"
            ? <GraphView part={{ song, now, act, open, grid: { by: "zoom", triplets: false }, onGrid() {} }} keeping={keeping} selected={track?.id} onSelect={(id) => { select(id); setDevice(undefined); }} opened={opened}
                tabs={slots.tabs} tab="sound" onTab={() => {}} tall={{ tall: undefined, onTall() {} }} open onOpen={() => {}} macroAt={() => undefined} />
            : <p className="dim low-song">Song</p>}
        </main>
        <section className={"low-panel mixer-panel" + (panel.open ? "" : " shut")} aria-label={panel.shown === "mixer" ? "Mixer" : track?.name ?? "Track"}>
          <PanelBar {...panel} onShow={onShow} track={under === "Song" ? track : undefined} />
          {!panel.open ? null : panel.shown === "mixer"
            ? <Mixer song={song} now={now} act={act} selected={track?.id} device={device} onPress={press} />
            : <><span className="bar-end" ref={setBarEnd} />{tab && <Guard key={tab.track.id} name="Sound"><LowGraph {...tab} /></Guard>}</>}
        </section>
      </div>
      <Notices messages={said} onGone={onSaid} />
      {menus}
    </Connects>
  );
}
