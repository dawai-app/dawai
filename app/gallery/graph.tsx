// The large graph on the song that a program sends, as Sound will show it: ?graph, or ?graph&pretend= one of those in
// pretend.tsx. It stands in the window's place, with no more of the window than the graph needs.
import { useCallback, useEffect, useState } from "react";
import { Notices } from "../look/index.ts";
import { Connects, useConnecting } from "../views/connecting.tsx";
import { GraphView } from "../views/graph/large.tsx";
import { Keeping } from "../views/kept.ts";
import type { Open, Opened } from "../views/slot.ts";
import { slots } from "../views/slots.ts";
import type { Window } from "../views/window.tsx";

export function Graph({ song, now, act, trouble, said = [], onSaid = () => {}, first }: Parameters<typeof Window>[0]) {
  const [selected, select] = useState(first?.selected), [opened, setOpened] = useState<Opened>();
  const [keeping] = useState(() => new Keeping());
  const open = useCallback<Open>((what) => { select(what.track); setOpened({ ...what }); }, []);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]);
  const { connecting, bar, menus } = useConnecting({ song, act, over: !!trouble, open, selected, onList() {}, onNamed() {}, onFade() {} });
  const macroAt = useCallback(() => undefined, []);
  return (
    <Connects value={connecting}>
      <div style={{ height: "100vh", display: "flex", flexDirection: "column" }}>
        <main className="view" style={{ flex: 1 }}>
          {bar}
          <GraphView part={{ song, now, act, open, grid: { by: "zoom", triplets: false }, onGrid() {} }} keeping={keeping} selected={selected} onSelect={select} opened={opened}
            tabs={slots.tabs} tab="sound" onTab={() => {}} tall={{ tall: undefined, onTall() {} }} open onOpen={() => {}} macroAt={macroAt} />
        </main>
      </div>
      <Notices messages={said} onGone={onSaid} />
      {menus}
    </Connects>
  );
}
