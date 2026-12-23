// The arranging mock-ups. Run `npx vite --config drafts/arranging/vite.config.ts` in app/, then open port 5313.
// ?state=usual, picked, drag, waiting, full or empty. &still stops the playhead, for pictures.
import { useCallback, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { useFrame } from "../../look/index.ts";
import { moss, pico, you } from "../../gallery/song.ts";
import { AgentsPanel, Frame, Macros, Road, TopBar } from "../../views/frame.tsx";
import type { Act, Now, Song } from "../../views/model.ts";
import "../../views/views.css";
import "./draft.css";
import { barAt, barsUntil, sections, type Bar } from "./song.ts";
import { Timeline } from "./timeline.tsx";

const ask = new URLSearchParams(location.search), state = ask.get("state") ?? "usual", still = ask.has("still");
const all = barsUntil(2000);

function Page() {
  const [playing, play] = useState(!still || state === "waiting"), [jump, setJump] = useState<Bar | undefined>(state === "waiting" ? all[16] : undefined);
  const place = useRef({ beat: 18.3, since: performance.now() });
  const beat = useCallback(() => place.current.beat + (playing && !still ? ((performance.now() - place.current.since) / 1000) * (122 / 60) : 0), [playing]);
  const seek = useCallback((to: number) => { place.current = { beat: to, since: performance.now() }; }, []);
  const bar = useRef(0);
  useFrame(() => {
    const now = barAt(all, beat()).number;
    if (now !== bar.current && bar.current && jump && !still) { seek(jump.at); setJump(undefined); }
    bar.current = barAt(all, beat()).number;
  });
  const act = useMemo(() => new Proxy({}, { get: (_, name) => (name === "play" ? () => { const b = beat(); place.current = { beat: b, since: performance.now() }; play((p) => !p); } : name === "cancel" ? (id: string) => id === "jump" && setJump(undefined) : () => {}) }) as Act, [beat]);
  const now: Now = { playing, beat, clipAt: () => 0, meter: () => () => 0 };
  const agents = state === "empty" ? [] : [{ id: "c1", who: moss, text: "Lead: bring back “Bell line”", track: "lead", bar: 3 }];
  const song: Song = {
    name: "Sevens", bars: 200, beatsInBar: 4, tempo: 122, metre: "4/4", key: "F minor", sections: sections.map((s) => ({ name: s.name, bar: barAt(all, s.at).number - 1, bars: 8 })),
    tracks: [{ id: "lead", name: "Lead", colour: 5, clips: [], placed: [], level: 0.7, levelText: "", nodes: [], controls: [], fills: [] }],
    macros: [["Energy", 0.35], ["Dirt", 0.2], ["Space", 0.3]].map(([name, value]) => ({ id: name as string, name: name as string, value: value as number, text: `${Math.round((value as number) * 100)} %`, moves: [], movesMacros: [] })),
    coming: [...(jump ? [{ id: "jump", who: you, text: `jump to bar ${jump.number}`, bar: 1 }] : []), ...agents], happened: [], players: [], people: [{ ...you, is: "working" }, { ...moss, is: "working" }, { ...pico, is: "here" }],
  };
  return (
    <Frame top={<TopBar song={song} now={now} view="Song" act={act} onView={() => {}} />} macros={<Macros song={song} act={act} knobs={() => {}} />} road={<Road song={song} now={now} onOpen={() => {}} />} side={<AgentsPanel song={song} act={act} />} panel="Agents" onPanel={() => {}}>
      <Timeline beat={beat} playing={playing} seek={seek} waitingJump={jump} onSeek={setJump} />
    </Frame>
  );
}
createRoot(document.getElementById("root")!).render(<Page />);
