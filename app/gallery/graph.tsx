// The large graph on the song that a program sends, as Sound will show it: ?graph, or ?graph&pretend= one of those in
// pretend.tsx. It stands in the window's place, with no more of the window than the graph needs.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Notices } from "../look/index.ts";
import { Connects, useConnecting } from "../views/connecting.tsx";
import { GraphView } from "../views/graph/large.tsx";
import { Keeping } from "../views/kept.ts";
import type { Open, Opened } from "../views/slot.ts";
import { slots } from "../views/slots.ts";
import type { Window } from "../views/window.tsx";

// ?macros stands the song's macros above the graph, to point at, ?many=200 gives the song that many tracks, to time,
// and ?whole starts at the whole song.
const ask = new URLSearchParams(location.search);

export function Graph({ song: sent, now, act, trouble, said = [], onSaid = () => {}, first }: Parameters<typeof Window>[0]) {
  const song = useMemo(() => times(sent, Number(ask.get("many"))), [sent]), macros = useRef(new Map<string, HTMLElement>());
  const [selected, select] = useState(first?.selected), [opened, setOpened] = useState<Opened>();
  const [keeping] = useState(() => {
    const k = new Keeping();
    if (ask.has("whole")) k.of("graph", "").set("whole", true);
    return k;
  });
  const open = useCallback<Open>((what) => { select(what.track); setOpened({ ...what }); }, []);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]);
  const { connecting, bar, ask: lit, menus } = useConnecting({ song, act, over: !!trouble, open, selected, onList() {}, onNamed() {}, onFade() {} });
  const macroAt = useCallback((id: string) => macros.current.get(id), []);
  return (
    <Connects value={connecting}>
      <div style={{ height: "100vh", display: "flex", flexDirection: "column" }}>
        <main className="view" style={{ flex: 1 }}>
          {bar}
          {ask.has("macros") && <div style={{ flex: "none" }}>{song.macros.map((m) => <button key={m.id} type="button" style={{ minHeight: 28 }} ref={(e) => { if (e) macros.current.set(m.id, e); }}>{m.name}</button>)}</div>}
          <GraphView part={{ song, now, act, open, grid: { by: "zoom", triplets: false }, onGrid() {} }} keeping={keeping} selected={selected} onSelect={select} opened={opened}
            tabs={slots.tabs} tab="sound" onTab={() => {}} tall={{ tall: undefined, onTall() {} }} open onOpen={() => {}} macroAt={macroAt} />
        </main>
      </div>
      <Notices messages={said} onGone={onSaid} />
      {lit}{menus}
    </Connects>
  );
}

/** The song's tracks over and over, until there are so many. */
function times(song: Parameters<typeof Window>[0]["song"], many: number) {
  if (!many) return song;
  const tracks = Array.from({ length: many }, (_, i) => {
    const t = song.tracks[i % song.tracks.length]!, nth = Math.floor(i / song.tracks.length);
    return !nth ? t : { ...t, id: `${t.id}-${nth}`, name: `${t.name} ${nth + 1}`, nodes: t.nodes.map((n) => ({ ...n, id: `${n.id}-${nth}` })), goes: t.goes?.map((g) => ({ ...g, id: `${g.id}-${nth}` })) };
  });
  return { ...song, tracks };
}
