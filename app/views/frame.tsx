// What stays in place while the views change: the top bar, the macros, the next 8 bars and the panel on the right.
import { useRef, useState, type ReactNode } from "react";
import {
  Button, Choices, Drawing, Field, Heading, Knob, List, Menu, PastLine, Popover, Row, WaitingLabel, Who, colours, letters, useArrows, useFrame, type Person,
} from "../look/index.ts";
import type { Act, Now, Song, View } from "./model.ts";

function Position({ now, beatsInBar }: { now: Now; beatsInBar: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  useFrame(() => {
    const b = now.beat(), text = `${Math.floor(b / beatsInBar) + 1}.${Math.floor(b % beatsInBar) + 1}`;
    if (ref.current && ref.current.textContent !== text) ref.current.textContent = text;
  });
  return <span ref={ref} className="position" aria-label="Position" role="timer" />;
}

export function TopBar({ song, now, view, act, onView }: { song: Song; now: Now; view: View; act: Act; onView: (view: View) => void }) {
  const solo = song.tracks.filter((t) => t.soloed), away = song.tracks.some((t) => t.launched !== undefined);
  return (
    <header className="topbar">
      <Button kind="main" onPress={act.play}>{now.playing ? "Pause" : "Play"}</Button>
      <Position now={now} beatsInBar={song.beatsInBar} />
      <span className="facts"><span>{song.tempo} bpm</span><span>{song.metre}</span><span>{song.key}</span></span>
      <Choices tabs label="View" options={["Song", "Clips", "Sound"] as const} keys={["1", "2", "3"]} value={view} onChoose={onView} />
      {away && <Button onPress={act.backToSong}>Back to the song</Button>}
      {solo.length > 0 && <span className="solo-note"><b>Only {solo.length > 2 ? `${solo.length} tracks` : solo.map((t) => t.name).join(" and ")} {solo.length > 1 ? "are" : "is"} heard</b><Button onPress={act.clearSolo}>Clear solo</Button></span>}
      <span className="gap" />
      <People people={song.people} />
      <Button onPress={act.stopAgents}>Stop agents</Button>
      <Popover button="Keep what I’m hearing" label="Keep what I’m hearing">
        <Heading>Keep the last</Heading>
        <span className="buttons">{[4, 8, 16].map((n) => <Button key={n} onPress={() => act.keep(n)}>{n} bars</Button>)}</span>
      </Popover>
    </header>
  );
}

function People({ people }: { people: Person[] }) {
  const working = [...people].sort((a, b) => Number(b.shape === 0) - Number(a.shape === 0) || Number(b.is === "working") - Number(a.is === "working"));
  return <span className="people">{working.slice(0, 4).map((p) => <Who key={p.name} who={p} />)}{people.length > 4 && <span className="dim">{people.length - 4} more</span>}</span>;
}

export function Macros({ song, act, knobs }: { song: Song; act: Act; knobs: (id: string, element: HTMLElement | null) => void }) {
  const [ramp, set] = useState({ macro: song.macros[0]?.name ?? "", to: "90", over: "4" }), [recording, record] = useState(false);
  return (
    <aside className="macros" aria-label="Macros">
      {song.macros.map((m) => (
        <div key={m.id} ref={(e) => knobs(m.id, e)}>
          <Knob name={m.name} size="large" value={m.value} live={m.live} text={m.text} movedBy={m.movedBy} ramp={m.ramp} start={0} onTurn={(v) => act.macro(m.id, v)} />
        </div>
      ))}
      <div className="ramp-box">
        <Heading>Ramp</Heading>
        <Menu label="What to ramp" options={song.macros.map((m) => m.name)} value={ramp.macro} onChoose={(macro) => set({ ...ramp, macro })} />
        <div className="pair"><Field label="to" unit="%" value={ramp.to} onChange={(to) => set({ ...ramp, to })} /><Field label="over" unit="bars" value={ramp.over} onChange={(over) => set({ ...ramp, over })} /></div>
        <Button>Start</Button>
      </div>
      <Button kind="alarm" on={recording} onPress={() => record(!recording)}>{recording ? "Recording" : "Record moves"}</Button>
    </aside>
  );
}

const AHEAD = 8; // bars

export const changeRow = (id: string) => `change-${id}`; // where a waiting change is in the Agents panel

/** The next 8 bars, moving left. What agents and people have waiting sits where it will land. Pressing it shows its row. */
export function Road({ song, now, onOpen }: { song: Song; now: Now; onOpen: (change: string) => void }) {
  const strip = useRef<HTMLDivElement>(null), arrows = useArrows<HTMLDivElement>("row");
  // Two lines of labels. Whatever doesn't fit on them is counted at the end.
  const lines = [-1, -1];
  const shown = song.coming.map((c) => {
    const line = lines.findIndex((full) => full <= c.bar);
    if (line >= 0) lines[line] = c.bar + (c.text.length * 6.6 + 34) / 125;
    return { ...c, line };
  });
  const hidden = shown.filter((c) => c.line < 0 || c.bar >= AHEAD);
  useFrame(() => {
    if (strip.current) strip.current.style.setProperty("--into", String((now.beat() / song.beatsInBar) % 1));
  });
  return (
    <div className="road" ref={strip}>
      <Drawing draw={(c, w, h) => {
        const bar = now.beat() / song.beatsInBar, wide = w / AHEAD;
        c.font = `${letters.normal} 12px ${letters.font}`;
        for (let b = Math.floor(bar); b <= bar + AHEAD; b++) {
          const x = (b - bar) * wide, section = song.sections.find((s) => s.bar === b % song.bars);
          c.fillStyle = colours.ink;
          c.globalAlpha = section ? 0.5 : 0.14;
          c.fillRect(x, 0, 1, h);
          c.globalAlpha = 1;
          if (x < 3) continue;
          c.fillStyle = colours.dim;
          c.fillText(String((b % song.bars) + 1), x + 6, 13);
          if (section) {
            c.fillStyle = colours.ink;
            c.fillText(section.name, x + 28, 13);
          }
        }
        c.fillStyle = colours.ink;
        c.fillRect(0, 0, 2, h);
      }} />
      <div role="group" aria-label="The next 8 bars" {...arrows}>
        {shown.filter((c) => c.line >= 0 && c.bar < AHEAD).map((c) => {
          const track = song.tracks.find((t) => t.id === c.track);
          return <div key={c.id} className="landing" style={{ "--bar": c.bar, "--line": c.line } as Record<string, number>}><WaitingLabel who={c.who} text={c.text} track={track?.colour} onPress={() => onOpen(c.id)} /></div>;
        })}
      </div>
      {hidden.length > 0 && <div className="more"><WaitingLabel text={`${hidden.length} more`} onPress={() => onOpen(hidden[0]!.id)} /></div>}
    </div>
  );
}

export function AgentsPanel({ song, act }: { song: Song; act: Act }) {
  const inBars = (n: number) => (n <= 1 ? "next bar" : `in ${Math.ceil(n)} bars`);
  return (
    <>
      <section>
        <Heading count={song.coming.length}>About to land</Heading>
        <List label="About to land" empty="Nothing is waiting to land.">
          {song.coming.map((c) => <Row key={c.id} id={changeRow(c.id)} who={c.who} what={c.text} when={inBars(c.bar)} actions={[{ name: "Cancel", label: `Cancel: ${c.text}`, onPress: () => act.cancel(c.id) }]} />)}
        </List>
      </section>
      <section>
        <Heading>Players running</Heading>
        <List label="Players running" empty="No players running.">
          {song.players.map((p) => <Row key={p.id} who={p.who} what={p.text} when={p.running ? p.when : "Stopped"} past={!p.running}
            actions={[{ name: p.running ? "Stop" : "Start", label: `${p.running ? "Stop" : "Start"}: ${p.text}`, onPress: () => act.player(p.id) }]} />)}
        </List>
      </section>
      <section>
        <Heading>What’s happened</Heading>
        <List label="What’s happened" empty="Changes to the song show up here, and any of them can be undone.">
          {song.happened.map((e) => e.edit
            ? <Row key={e.id} who={e.who} what={e.text} when={e.undone ? `undone by ${e.undone}` : e.when} past={!!e.undone} actions={[{ name: e.undone ? "Redo" : "Undo", label: `${e.undone ? "Redo" : "Undo"}: ${e.text}`, onPress: () => act.undo(e.id) }]} />
            : <PastLine key={e.id} who={e.who}>{e.text}</PastLine>)}
        </List>
      </section>
    </>
  );
}

const PANELS = ["Agents", "Sounds", "Master"] as const;
export type Panel = (typeof PANELS)[number];

/** Puts the parts in their places. */
export function Frame({ top, macros, road, side, panel, onPanel, children }: { top: ReactNode; macros: ReactNode; road: ReactNode; side: ReactNode; panel: Panel; onPanel: (panel: Panel) => void; children: ReactNode }) {
  return (
    <div className="frame">
      {top}
      {macros}
      {road}
      <main className="view">{children}</main>
      <aside className="side" aria-label={panel}>
        <Choices tabs label="Panel" options={PANELS} value={panel} onChoose={onPanel} />
        <div className="scrolls">{panel === "Agents" ? side : <p className="none">{panel} comes with its epic.</p>}</div>
      </aside>
    </div>
  );
}
