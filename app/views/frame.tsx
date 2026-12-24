// What stays in place while the views change: the top bar, the macros, the next 8 bars and the panel on the right.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import {
  Blank, Button, Choices, Drawing, Field, Heading, Knob, LiveList, Menu, Names, PanelUnder, PastLine, Popover, Row, WaitingLabel, Who, off as switchedOff, colours, letters, useArrows, useFrame, type Person,
} from "../look/index.ts";
import { barAt, position } from "./bars.ts";
import { Connect, ConnectAgent } from "./connect.tsx";
import { aloud, inNumbers, inWords, nextBars, pressLoop } from "./loop.ts";
import { LAST_LOST, LOST, MAYBE, closes, kept, landsAt, notYet, type Act, type Change, type Fault, type Now, type Saved, type Song, type Trouble, type View } from "./model.ts";

function Position({ song, now }: { song: Song; now: Now }) {
  const ref = useRef<HTMLSpanElement>(null);
  useFrame(() => {
    const text = position(song, now.beat());
    if (ref.current && ref.current.textContent !== text) ref.current.textContent = text;
  });
  return <span ref={ref} className={"position" + (now.silent === undefined ? "" : " silent")} aria-label="Position" role="timer" />;
}

export function TopBar({ song, now, view, act, trouble, none, saved, quit, saveAsked, onWhyNotSaved, unheard, agents, changing, connecting, onView, onChanging, onConnecting }: { song: Song; now: Now; view: View; act: Act; trouble?: Trouble; none: boolean; saved: Saved; quit?: string; saveAsked: number; onWhyNotSaved?: () => void; unheard: boolean; agents: boolean; changing: boolean; connecting: boolean; onView: (view: View) => void; onChanging: (on: boolean) => void; onConnecting: (on: boolean) => void }) {
  const keep = useRef<HTMLSpanElement>(null);
  const solo = song.tracks.filter((t) => t.soloed), away = song.tracks.filter((t) => t.launched !== undefined).map((t) => t.name);
  const off = !!trouble;
  const heard = `Only ${solo.length > 2 ? `${solo.length} tracks` : solo.map((t) => t.name).join(" and ")} ${solo.length > 1 ? "are" : "is"} heard`;
  return (
    <header className="topbar">
      <Button kind="main" disabled={off} cannot={notYet(act, "play")} onPress={act.play} {...(now.silent !== undefined && { label: `Hear it. ${now.silent} is playing with the sound off.`, title: `${now.silent} is playing with the sound off.` })} {...(now.agentsHeard && { title: "Agents can start it too, and you’ll hear it." })}>{now.silent !== undefined ? "Hear it" : now.playing ? "Pause" : "Play"}</Button>
      {!none && <Position song={song} now={now} />}
      {!none && <Popover kind="quiet" button={<span className="facts"><span>{song.tempo} bpm</span><span>{song.metre}</span><span>{song.key}</span></span>} hint={`Tempo, signature and key: ${song.tempo} bpm ${song.metre} ${song.key}`} label="Tempo, signature and key">
        <dl className="facts-panel"><dt>Tempo</dt><dd>{song.tempo} bpm</dd><dt>Signature</dt><dd>{song.metre}</dd><dt>Key</dt><dd>{song.key}</dd></dl>
      </Popover>}
      {saved !== "yes" && saved !== "unsaid" && <NotSaved saved={saved} quit={quit} asked={saveAsked} onOpen={onWhyNotSaved} />}
      <Choices tabs label="View" options={["Song", "Clips", "Sound"] as const} keys={["1", "2", "3"]} value={view} onChoose={onView} />
      {away.length > 0 && !off && <Button title={upToThree(away)} onPress={act.backToSong}>Back to the song</Button>}
      {!off && <LoopButton song={song} now={now} act={act} />}
      {solo.length > 0 && !off && <span className="solo-note"><b title={heard}>{heard}</b><Button onPress={act.clearSolo}>Clear solo</Button></span>}
      {unheard && !off && <NotHeard playing={now.playing} />}
      <Names people={song.people} about={(who) => <About who={who} />} add={act.connect && <Connect act={act} agents={agents} trouble={trouble} open={connecting} onOpen={onConnecting} />} />
      {!off && <Button cannot={notYet(act, "stopAgents")} onPress={act.stopAgents}>Stop agents</Button>}
      {!off && <span ref={keep}><Button cannot={notYet(act, "keep")} onPress={() => act.keep()}>Keep what I’m hearing</Button></span>}
      {!off && changing && keep.current && <PanelUnder under={keep.current.querySelector("button")!} label="Change how much was kept" onClose={() => onChanging(false)}>
        <Heading>Keep the last</Heading>
        <span className="buttons">{[4, 8, 16].map((n) => <Button key={n} onPress={() => { act.keep(n); onChanging(false); }}>{n} bars</Button>)}</span>
      </PanelUnder>}
    </header>
  );
}

/** "Bass", "Bass and Hats", "Bass, Hats, Perc and 4 more". */
const upToThree = (names: string[]) => (names.length > 3 ? `${names.slice(0, 3).join(", ")} and ${names.length - 3} more` : names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0]!);

/** There for as long as there's a band. With little room it only says "Looping" or "Loop", and never goes away. */
function LoopButton({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const { now: there, waiting } = song.loop ?? {}, band = waiting ?? there;
  if (!band) return null;
  const on = !waiting && !!there?.on, bars = inWords(song, band), who = band.by?.name, title = waiting ? `${who ? `${who} is about` : "About"} to loop ${bars}. Cancel (L)` : on ? `${who ? `${who} is looping` : "Looping"} ${bars}. Stop looping (L)` : `Loop ${bars} (L)`;
  return <span className="loops"><Button hollow on={on} waiting={!!waiting} label={`Loop ${aloud(song, band)}${waiting ? ", waiting. Cancel" : ""}`} title={title} onPress={() => pressLoop(song, act, now.beat())}>{on ? "Looping" : "Loop"}<span className="which">{"\u00a0"}{inNumbers(song, band)}</span></Button></span>;
}

const NOT_SAVED = "dawai can’t save yet. When dawai stops, everything you and agents did here is gone. Closing this window doesn’t stop it.";

/** It stays whatever else goes, also when the sound has stopped. */
function NotSaved({ saved, quit, asked, onOpen }: { saved: Exclude<Saved, "yes" | "unsaid">; quit?: string; asked: number; onOpen?: () => void }) {
  const at = useRef<HTMLSpanElement>(null), failing = saved !== "never", was = useRef(asked);
  // Cmd S while saving fails.
  useEffect(() => {
    if (asked === was.current) return;
    was.current = asked;
    const panel = at.current!.querySelector<HTMLElement>("[popover]")!, button = at.current!.querySelector("button")!;
    if (document.activeElement?.closest(".notice")) button.focus(); // the message goes, and this is where the keyboard is once the panel closes
    if (!panel.matches(":popover-open")) (panel.showPopover as (o: { source: HTMLElement }) => void)({ source: button });
  }, [asked]);
  useEffect(() => {
    const panel = at.current!.querySelector<HTMLElement>("[popover]")!, look = (e: Event) => { if ((e as ToggleEvent).newState === "open") onOpen?.(); };
    panel.addEventListener("toggle", look);
    return () => panel.removeEventListener("toggle", look);
  }, [onOpen]);
  return (
    <span ref={at}><Popover kind="quiet" button={<span className={"not-saved" + (failing ? " failed" : "")}>Not saved</span>} label="Not saved">
      <div className="says" tabIndex={-1} data-read>{failing ? `${saved.failing} If you quit dawai now, your last changes are gone.` : <>{NOT_SAVED} {quit}</>}</div>
    </Popover></span>
  );
}

/** Until changes are heard while the song plays. The notice after the first one has said it aloud. */
const NotHeard = ({ playing }: { playing: boolean }) => (
  <Popover kind="quiet" button="Not heard yet" label="Not heard yet">
    <p className="says">{playing ? "Some changes were made while the song was playing. You’ll hear them after you pause and press Play again." : "Some changes were made while the song was playing. You’ll hear them when you press Play."}</p>
  </Popover>
);

/** What a name in the top bar opens. */
function About({ who }: { who: Person }) {
  const now = who.shape === 0 ? "This is you, at this Mac." : { working: "Working now.", here: `${who.name} has used dawai since you opened it. dawai can’t say yet what it’s doing.`, quiet: "Quiet. Nothing from it for ten minutes." }[who.is ?? "here"];
  return <><Who who={who} /><span>{now}</span></>;
}

export function Macros({ song, act, knobs }: { song: Song; act: Act; knobs: (id: string, element: HTMLElement | null) => void }) {
  const [ramp, set] = useState({ macro: song.macros[0]?.name ?? "", to: "90", over: "4" }), [recording, record] = useState(false), [renaming, rename] = useState<string>();
  const box = useRef<HTMLDivElement>(null), [asked, ask] = useState(0), off = notYet(act, "ramp");
  useEffect(() => {
    if (asked) box.current!.querySelector<HTMLInputElement>("input")!.select(); // "to", after "Ramp…" in a knob's menu
  }, [asked]);
  return (
    <>
      {song.macros.map((m) => (
        <div key={m.id} ref={(e) => knobs(m.id, e)}>
          <Knob name={m.name} size="large" value={m.value} at={m.at} live={m.live} text={m.text} movedBy={m.movedBy} ramp={m.ramp} start={0} onTurn={(v) => act.macro(m.id, v)}
            held={m.held ? { text: "Held", back: `Back to ${m.held}`, onBack: () => act.giveBack(m.id) } : undefined}
            onRename={renaming === m.id ? (name) => closes(name && name !== m.name ? act.renameMacro(m.id, name) : undefined, () => rename(undefined)) : undefined}
            menu={[{ name: "Rename", keys: "⌘R", onPress: () => rename(m.id) }, { name: "Ramp…", cannot: off, onPress: () => { set({ ...ramp, macro: m.name }); ask((n) => n + 1); } }]} />
        </div>
      ))}
      {!song.macros.length && <p className="none">No macros yet.</p>}
      {/* Neither is there until it works: most of what's in the box would look as if it did. */}
      {!off && song.macros.length > 0 && <div className="ramp-box" ref={box}>
        <Heading>Ramp</Heading>
        <Menu label="What to ramp" options={song.macros.map((m) => m.name)} value={ramp.macro} onChoose={(macro) => set({ ...ramp, macro })} />
        <div className="pair"><Field label="to" unit="%" value={ramp.to} onChange={(to) => set({ ...ramp, to })} /><Field label="over" unit="bars" value={ramp.over} onChange={(over) => set({ ...ramp, over })} /></div>
        <Button>Start</Button>
      </div>}
      {!off && <Button kind="alarm" on={recording} onPress={() => record(!recording)}>{recording ? "Recording" : "Record moves"}</Button>}
    </>
  );
}

const AHEAD = 8; // bars
/** A ramp that's under way. It can only be stopped where it is. */
const running = (c: Change) => !!c.long && c.bar <= 0;

export const changeRow = (id: string) => `change-${id}`; // where a waiting change is in the Agents panel

/** The next 8 bars, moving left. What agents and people have waiting sits where it will land. Pressing it shows its row.
 *  `unused`: nothing has waited here yet, so it says what it's for. */
export function Road({ song, now, unused, onOpen }: { song: Song; now: Now; unused?: boolean; onOpen: (change: string) => void }) {
  const strip = useRef<HTMLDivElement>(null), arrows = useArrows<HTMLDivElement>("row");
  const [wide, measure] = useState(125); // one bar
  useLayoutEffect(() => {
    const watch = new ResizeObserver(([e]) => measure(e!.contentRect.width / AHEAD));
    watch.observe(strip.current!);
    return () => watch.disconnect();
  }, []);
  // Paused, the end of the second line says that what waits needs Play. It's measured, so labels can make room.
  const paused = !now.playing && song.coming.some((c) => !running(c)), note = useRef<HTMLSpanElement>(null);
  const [noteWide, measureNote] = useState(0);
  useLayoutEffect(() => { measureNote(note.current ? note.current.offsetWidth + 14 : 0); });
  // Two lines of labels. A person's own get their places first, then agents' in what's left. What doesn't fit is counted at
  // the end of the second line, which then ends sooner.
  const first = song.coming.filter((c) => !c.when).sort((a, b) => Number(a.who.shape !== 0) - Number(b.who.shape !== 0) || landsAt(a) - landsAt(b));
  const place = (ends: [number, number]) => {
    const taken: [number, number][][] = [[], []];
    return first.map((c) => {
      const at = landsAt(c), to = at + ((c.long ? Math.max(60, c.long * wide) : Math.min(280, c.text.length * 6.6 + 30)) + 4) / wide;
      const line = taken.findIndex((there, i) => (AHEAD - at) * wide - ends[i]! >= 60 && there.every(([a, z]) => z <= at || a >= to));
      if (line >= 0) taken[line]!.push([at, to]);
      return { ...c, at, line, end: ends[line], on: !!c.long && at + c.long > AHEAD - (ends[line] ?? 0) / wide };
    });
  };
  let shown = place([4, 4 + noteWide]);
  if (shown.some((c) => c.line < 0)) shown = place([4, 76 + noteWide]);
  const hidden = shown.filter((c) => c.line < 0), across = shown.filter((c) => c.line >= 0).sort((a, b) => a.at - b.at || a.line - b.line); // as the arrows go
  useFrame(() => {
    const text = String(nextBars(song, now, AHEAD).into), style = strip.current?.style;
    if (style && style.getPropertyValue("--into") !== text) style.setProperty("--into", text);
  });
  return (
    <div className="road" ref={strip}>
      <Drawing moves={() => [now.beat(), nextBars(song, now, AHEAD).into]} draw={(c, w, h) => {
        const { into, bars } = nextBars(song, now, AHEAD), wide = w / AHEAD;
        let before = barAt(song, now.beat());
        c.font = `${letters.normal} 12px ${letters.font}`;
        bars.forEach(({ bar, goes, waits }, i) => {
          const x = (i + 1 - into) * wide, section = song.sections.find((s) => s.bar + 1 === bar);
          c.strokeStyle = c.fillStyle = colours.ink;
          c.globalAlpha = goes || section ? 0.5 : 0.14; // no brighter where it goes back: the bright line at the left means now
          c.setLineDash(waits ? [4, 3] : []);
          c.beginPath();
          c.moveTo(x + 0.5, 0);
          c.lineTo(x + 0.5, h);
          c.stroke();
          c.globalAlpha = 1;
          if (goes) c.fillText(`${bar > before ? "On" : "Back"} to ${bar}`, x + 6, 13);
          else {
            c.fillStyle = colours.dim;
            c.fillText(String(bar), x + 6, 13);
            c.fillStyle = colours.ink;
            if (section) c.fillText(section.name, x + 28, 13);
          }
          before = bar;
        });
        c.setLineDash([]);
        c.fillStyle = now.silent === undefined ? colours.ink : colours.dim;
        c.fillRect(0, 0, 2, h);
      }} />
      {unused && <p className="for">What’s about to change shows up here, in the bar where it lands.</p>}
      <div role="group" aria-label="The next 8 bars" {...arrows}>
        {across.map((c) => {
          const track = song.tracks.find((t) => t.id === c.track);
          return <div key={c.id} className={"landing" + (c.long ? " lasts" : "") + (c.on ? " on" : "")} style={{ "--bar": c.at, "--long": c.long, "--line": c.line, right: c.end } as CSSProperties}><WaitingLabel who={c.who} text={c.text} track={track?.colour} lasts={!!c.long} onPress={() => onOpen(c.id)} /></div>;
        })}
      </div>
      {(paused || hidden.length > 0) && <div className="road-end">
        {paused && <span className="paused" ref={note}>Paused. These land once you press Play.</span>}
        {hidden.length > 0 && <WaitingLabel text={`${hidden.length} more`} onPress={() => onOpen(hidden[0]!.id)} />}
      </div>}
    </div>
  );
}

export function AgentsPanel({ song, playing = true, act, agents, onConnect }: { song: Song; playing?: boolean; act: Act; agents: boolean; onConnect: () => void }) {
  const refusal = (id: string, text?: string) => text && act.closeRefusal ? { text, onClose: () => act.closeRefusal!(id) } : undefined;
  const inBars = (n: number) => (n <= 1 ? (playing ? "next bar" : "on Play") : `in ${Math.ceil(n)} bars`);
  const barsLeft = (n: number) => (n <= 1 ? "1 bar left" : `${Math.ceil(n)} bars left`);
  const when = (c: Change) => (c.loading ? "when loaded" : c.when ?? (running(c) ? barsLeft(c.bar + c.long!) : inBars(c.bar)));
  // Why a change couldn't be cancelled. When other waiting changes need it, "Show it" goes to their lines.
  const stays = (c: Change) => {
    const said = refusal(c.id, c.refused);
    const causes = c.needs?.flatMap((id) => song.coming.filter((o) => o.id === id)).map((o) => ({
      text: `${o.text}, by ${o.who.shape === 0 ? "you" : o.who.name}`,
      onShow: () => document.getElementById(changeRow(o.id))?.focus({ focusVisible: true } as FocusOptions),
    }));
    if (!said || !causes?.length) return said;
    return causes.length > 1 ? { ...said, causes } : { ...said, actions: [{ name: "Show it", label: `Show it: ${causes[0]!.text}`, onPress: causes[0]!.onShow }] };
  };
  return (
    <>
      {act.connect && !agents && <ConnectAgent onConnect={onConnect} />}
      <section>
        <LiveList heading="About to land" count={song.coming.length} empty="Nothing is waiting to land." gone="No longer waiting">
          {song.coming.map((c) => {
            const does = running(c) ? "Stop" : "Cancel";
            return <Row key={c.id} id={changeRow(c.id)} who={c.who} what={c.text} refusal={stays(c)} when={when(c)} actions={[{ name: does, cannot: notYet(act, "cancel"), label: `${does}: ${c.text}`, onPress: () => act.cancel(c.id) }]}>
              {c.waits && <span className="waits">Waits for {c.waits}</span>}
            </Row>;
          })}
        </LiveList>
      </section>
      <section>
        <LiveList heading="Players" empty="No players yet." gone="Removed">
          {song.players.map((p) => <Row key={p.id} who={p.who} what={p.text} when={p.running ? p.when : "Stopped"} past={!p.running}
            actions={[{ name: p.running ? "Stop" : "Start", cannot: notYet(act, "player"), label: `${p.running ? "Stop" : "Start"}: ${p.text}`, onPress: () => act.player(p.id) }]} />)}
        </LiveList>
      </section>
      <section>
        <LiveList heading="What’s happened" empty="Changes to the song show up here, and any of them can be undone." gone="No longer listed">
          {song.happened.map((e) => e.edit
            ? <Row key={e.id} who={e.who} what={e.text} when={e.undone ? `undone by ${e.undone}` : e.when} past={!!e.undone} refusal={refusal(e.id, e.refused)} actions={[{ name: e.undone ? "Redo" : "Undo", cannot: notYet(act, "undo"), label: `${e.undone ? "Redo" : "Undo"}: ${e.text}`, onPress: () => act.undo(e.id) }]} />
            : <PastLine key={e.id} who={e.who}>{e.text}</PastLine>)}
        </LiveList>
      </section>
    </>
  );
}

/** Instead of the next 8 bars, which mean nothing while nothing plays. */
export function SoundTrouble({ trouble, none, act, saved, fault, quit }: { trouble: Trouble; none: boolean; act: Act; saved: Saved; fault?: Fault; quit?: string }) {
  const cannot = notYet(act, "startSound"), again = cannot ? undefined : { name: "Start it again", main: true, onPress: act.startSound };
  return (
    <div className={"road" + (none ? " grows" : "")}>
      {trouble === "lost" && <Blank wide aloud title="Reconnecting to the sound…">The music may still be playing. Until it’s back you can look around, but not change anything.</Blank>}
      {trouble === "away" && <Blank wide aloud title="Can’t reach dawai">This window keeps trying. If you still hear music, leave dawai open. {kept(saved, MAYBE, "If it has stopped, everything you and agents did is gone, because this song wasn’t saved.", "Your last changes weren’t saved. If dawai has stopped, they’re gone.")}</Blank>}
      {trouble === "ended" && <Blank wide aloud title="dawai has stopped" action={again}>
        {kept(saved, fault ? MAYBE : "Your song is saved.", LOST, LAST_LOST)}{cannot && " Open dawai again to start it."}
      </Blank>}
      {trouble === "starting" && (saved === "yes" ? <Blank wide aloud title="Starting the sound again…">Your song is saved. It’ll be paused where it stopped.</Blank>
        : <Blank wide aloud title="Starting dawai again…">{kept(saved, "", "What you and agents did wasn’t saved.", LAST_LOST)}</Blank>)}
      {trouble === "stopped" && <Blank wide aloud failed title={saved === "yes" ? "The sound has stopped" : "dawai has stopped"} action={again}>
        {kept(saved, "Something went wrong in the part of dawai that plays. Your song is saved, up to the last second.", `Something went wrong. ${LOST}`, `Something went wrong. ${LAST_LOST}`)}{cannot && " Open dawai again to start it."}
      </Blank>}
      {trouble === "fault" && <Blank wide aloud failed title={fault?.title ?? "Something went wrong in dawai"}>{fault?.text} {quit} {kept(saved, MAYBE, LOST, LAST_LOST)}</Blank>}
      {trouble === "other" && <Blank wide aloud title="dawai was updated while it was running">
        This window can’t show your song until you quit dawai and open it again. Any music goes on until then. {quit}
      </Blank>}
    </div>
  );
}

const PANELS = ["Agents", "Sounds", "Master"] as const;
export type Panel = (typeof PANELS)[number];

/** Puts the parts in their places. */
export function Frame({ top, macros, road, side, notices, panel, onPanel, off, children }: { top: ReactNode; macros: ReactNode; road: ReactNode; side: ReactNode; notices?: ReactNode; panel: Panel; onPanel: (panel: Panel) => void; off?: boolean; children: ReactNode }) {
  return (
    <div className="frame">
      {top}
      <aside className="macros" aria-label="Macros" {...switchedOff(off)}>{macros}</aside>
      {road}
      <main className="view" {...switchedOff(off)}>{children}</main>
      <aside className="side" aria-label={panel}>
        <Choices tabs label="Panel" options={PANELS} value={panel} onChoose={onPanel} />
        <div className="scrolls" {...switchedOff(off)}>{panel === "Agents" ? side : <p className="none">{panel === "Sounds" ? "The sound browser isn’t built yet." : "Mastering isn’t built yet."}</p>}</div>
      </aside>
      {notices}
    </div>
  );
}
