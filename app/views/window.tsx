// The whole window: the frame, one of the three views in it, and the keys that work everywhere.
import { useCallback, useEffect, useRef, useState } from "react";
import { useFrame } from "../look/index.ts";
import { AgentsPanel, Frame, Macros, Road, TopBar, changeRow, type Panel } from "./frame.tsx";
import type { Act, Now, Song, Tab, View } from "./model.ts";
import { ClipsView, SongView, SoundView } from "./views.tsx";
import "./views.css";

export function Window({ song, now, act, first = {} }: {
  song: Song;
  now: Now;
  act: Act;
  first?: { view?: View; selected?: string; tab?: Tab; open?: string }; // where it starts
}) {
  const [view, setView] = useState<View>(first.view ?? "Song"), [tab, setTab] = useState<Tab>(first.tab ?? "Notes");
  const [selected, select] = useState(first.selected), [open, setOpen] = useState(first.open), [slot, setSlot] = useState(0);
  const [panel, setPanel] = useState<Panel>("Agents"), [wanted, want] = useState<{ change: string }>();
  // Runs once the Agents panel is showing.
  useEffect(() => {
    if (wanted) document.getElementById(changeRow(wanted.change))?.focus({ focusVisible: true } as FocusOptions);
  }, [wanted]);
  const macros = useRef(new Map<string, HTMLElement | null>());
  const macroAt = useCallback((id: string) => macros.current.get(id), []);

  // What's sounding can change at each beat, so the views look again then. Everything that moves in between is drawn.
  const [, look] = useState(0), last = useRef(-1);
  useFrame(() => {
    const beat = Math.floor(now.beat());
    if (beat !== last.current) look((last.current = beat));
  });

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).matches("input, textarea, select") || e.altKey) return;
      if (e.metaKey || e.ctrlKey) {
        if (e.key === ".") act.stopAgents();
        else return;
      } else {
        const key = e.key.toLowerCase(), to = ({ 1: "Song", 2: "Clips", 3: "Sound" } as Record<string, View>)[key]; // caps lock may be on
        if (to) setView(to);
        else if (e.repeat && [" ", "m", "s"].includes(key)) {} // held down: once is enough
        else if (key === " ") act.play();
        else if (key === "m" && selected) act.mute(selected);
        else if (key === "s" && selected) act.solo(selected);
        else if (key === "k") [...macros.current.values()][0]?.querySelector<HTMLElement>("[role=slider]")?.focus();
        else return;
      }
      e.preventDefault();
    };
    // Space would also press the focused button when it comes back up.
    const release = (e: KeyboardEvent) => e.key === " " && !(e.target as HTMLElement).matches("input, textarea, select") && e.preventDefault();
    addEventListener("keydown", press);
    addEventListener("keyup", release);
    return () => {
      removeEventListener("keydown", press);
      removeEventListener("keyup", release);
    };
  }, [act, selected]);

  const shared = { song, now, act, selected, onSelect: select, tab, onTab: setTab };
  return (
    <Frame
      top={<TopBar song={song} now={now} view={view} act={act} onView={setView} />}
      macros={<Macros song={song} act={act} knobs={(id, e) => macros.current.set(id, e)} />}
      road={<Road song={song} now={now} onOpen={(change) => { setPanel("Agents"); want({ change }); }} />}
      side={<AgentsPanel song={song} act={act} />}
      panel={panel}
      onPanel={setPanel}
    >
      {view === "Song" && <SongView {...shared} open={open} onOpen={setOpen} />}
      {view === "Clips" && <ClipsView {...shared} openSlot={slot} onSlot={setSlot} />}
      {view === "Sound" && <SoundView {...shared} macroAt={macroAt} />}
    </Frame>
  );
}
