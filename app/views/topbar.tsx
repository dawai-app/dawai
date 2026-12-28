// The top bar, and what it says of a solo, of saving and of who's here.
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { Button, Choices, IconButton, Mark, Names, Popover, Who, off as switchedOff, useFrame, type Person } from "../look/index.ts";
import { position, seconds } from "./bars.ts";
import { Connect } from "./connect.tsx";
import { GotoButtons, type Goto } from "./goto.tsx";
import { KeepBox, type KeepAsked } from "./keep.tsx";
import type { Sides } from "./layout.ts";
import { aloud, inNumbers, inWords, pressLoop } from "./loop.ts";
import { drawn, notYet, type Act, type Now, type Saved, type Song, type Track, type Trouble, type View, type Volume as VolumeNow } from "./model.ts";
import { Songs } from "./songs.tsx";
import { Shorter, Times } from "./times.tsx";
import { Volume } from "./volume.tsx";
import { YourName } from "./yourname.tsx";

/** Where it is, in bars and beats, and the time from the song's start to there by its own tempos. */
function Position({ song, now }: { song: Song; now: Now }) {
  const bars = useRef<HTMLSpanElement>(null), clock = useRef<HTMLSpanElement>(null), said = useRef<HTMLSpanElement>(null);
  const write = (at: RefObject<HTMLSpanElement | null>, text: string) => { if (at.current && at.current.textContent !== text) at.current.textContent = text; };
  useFrame(() => {
    const beat = now.beat(), time = Math.max(0, Math.floor(seconds(song, beat) + 1e-6));
    write(bars, position(song, beat));
    write(clock, onClock(time));
    write(said, `, ${spoken(time)}`);
  });
  return (
    <span className="place" role="timer" aria-label="Position">
      <span ref={bars} className={"position" + (now.silent === undefined ? "" : " silent")} />
      <span ref={clock} className="clock" aria-hidden />
      <span ref={said} className="unseen" />
    </span>
  );
}
const two = (n: number) => String(n).padStart(2, "0");
/** "0:39", "12:05", and from an hour "1:02:05". */
const onClock = (s: number) => (s < 3600 ? `${Math.floor(s / 60)}:${two(s % 60)}` : `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`);
const many = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
/** The same for a screen reader: "0 minutes 39 seconds". */
const spoken = (s: number) => [s >= 3600 && many(Math.floor(s / 3600), "hour"), many(Math.floor(s / 60) % 60, "minute"), many(s % 60, "second")].filter(Boolean).join(" ");

export function TopBar({ song, last, now, view, act, goto, trouble, none, saved, quit, saveAsked, onWhyNotSaved, unheard, volume, agents, keepAt, keeping, connecting, onView, onKeeping = () => {}, onConnecting, sides, onSide, pinned, onPinned, onExport, onAbout }: { onExport: () => void; onAbout: () => void; song: Song; last?: Song; now: Now; view: View; act: Act; goto?: Goto; trouble?: Trouble; none: boolean; saved: Saved; quit?: string; saveAsked: number; onWhyNotSaved?: () => void; unheard: boolean; volume?: VolumeNow; agents: boolean; keepAt?: RefObject<HTMLSpanElement | null>; keeping?: KeepAsked; connecting: boolean; onView: (view: View) => void; onKeeping?: (asked?: Omit<KeepAsked, "n">) => void; onConnecting: (on: boolean) => void; sides: Sides; onSide: (side: keyof Sides, open: boolean) => void; pinned: boolean; onPinned: (open: boolean) => void }) {
  const tracks = drawn(song), solo = tracks.filter((t) => t.soloed);
  // While dawai can't be reached nothing is drawn as launched. `last`, the song as it was, keeps the button in its place.
  const away = (last ? drawn(last) : tracks).filter((t) => t.launched !== undefined).map((t) => t.name);
  const off = !!trouble, bar = useRef<HTMLElement>(null);
  const upcoming = song.coming.filter((c) => !c.undone).length;
  useSteps(bar);
  return (<>
    <header className="topbar" ref={bar}>
      <Button kind="main" disabled={off} cannot={notYet(act, "play")} onPress={act.play} {...(now.silent !== undefined && { label: `Unmute. ${now.silent} is playing with the sound off.`, title: `${now.silent} is playing with the sound off.` })} {...(now.agentsHeard && { title: "Agents can start it too, and you’ll hear it." })} {...(now.playing && now.silent === undefined && !notYet(act, "silence") && { title: "Shift Space also silences what rings." })}>{now.silent !== undefined ? "Unmute" : now.playing ? "Pause" : "Play"}</Button>
      {!none && goto && <GotoButtons song={song} now={now} act={act} trouble={trouble} goto={goto} />}
      {!none && <Position song={song} now={now} />}
      {!none && !notYet(act, "record") && <Recording on={!!song.recording} playing={now.playing} off={off} onPress={() => act.record(!song.recording)} />}
      <span ref={keepAt} className="keeps" {...switchedOff(off)}><IconButton icon="capture" label="Capture" word="Capture" hint="Capture: puts the last bars you heard into Song." cannot={notYet(act, "keep")} onPress={() => onKeeping(keeping ? undefined : { bars: CAPTURES })} /></span>
      {!none && trouble !== "fault" && act.songs && <Songs song={song} now={now} act={act} off={off} saved={saved} onExport={song.exports && onExport} onAbout={onAbout} />}
      {!none && <Times song={song} now={now} act={act} off={off} />}
      <LoopButton song={song} now={now} act={act} off={off} />
      {away.length > 0 && <span className="back-to-song" {...switchedOff(off)}><Button waiting={!!song.back} title={upToThree(away)} {...(!song.back && { label: "Back to Song" })} onPress={() => act.backToSong()}>{song.back ?? <Shorter whole="Back to Song" short="To Song" />}</Button></span>}
      <SoloNote soloed={solo} off={off} onClear={act.clearSolo} />
      {saved !== "yes" && saved !== "unsaid" && <NotSaved saved={saved} quit={quit} asked={saveAsked} onOpen={onWhyNotSaved} />}
      {unheard && <span className="not-heard" {...switchedOff(off)}><NotHeard playing={now.playing} /></span>}
      <Choices tabs label="View" options={["Song", "Clips", "Sound"] as const} keys={["1", "2", "3"]} value={view} onChoose={onView} />
      <span className="spacer" />
      {!none && volume && <span className="listening" {...switchedOff(off)}><Volume volume={volume} act={act} /></span>}
      <Names people={song.people} says={(who) => (who.shape === 0 ? "Your name in songs" : undefined)} about={(who) => <About who={who} name={song.yourName} off={off} save={act.yourName} onConnect={act.connect && song.people.some((p) => p.oldKey && p.name === who.name) ? () => onConnecting(true) : undefined} />} />
      <span className="agent-icons">
        {act.connect && <Connect act={act} people={song.people} agents={agents} trouble={trouble} open={connecting} onOpen={onConnecting} />}
        {!none && <span className="autoback" {...switchedOff(off)}><AllBack off={song.off ?? []} onPress={act.allBack} /></span>}
        <span className="stop-agents" {...switchedOff(off)}><StopAgents song={song} now={now} act={act} /></span>
      </span>
      {!none && <span className="sides">
        <span className="pins-button"><IconButton icon="macros" label="Pinned" word="Pinned" hint="Pinned: the macros (K)" count={song.macros.length} counted={song.macros.length ? `${song.macros.length} pinned` : undefined} pressed={pinned} onPress={() => onPinned(!pinned)} /></span>
        <IconButton icon="browser" label="Browser" word="Browser" hint="Browser: sounds, effects and samples" pressed={sides.browser} onPress={() => onSide("browser", !sides.browser)} />
        <IconButton icon="agents" label="Agents" hint="Agents: upcoming changes, players and history" count={upcoming} counted={upcoming ? `${upcoming} upcoming ${upcoming > 1 ? "changes" : "change"}` : undefined} pressed={sides.agents} onPress={() => onSide("agents", !sides.agents)} />
      </span>}
      {!off && keeping && keepAt?.current && <KeepBox key={keeping.n} now={now} asked={keeping} under={keepAt.current.querySelector("button")!} song={song} act={act} onClose={() => onKeeping()} />}
    </header>
    {/* Beside the bar, not in it: it takes no place there. */}
    <SoloSaid soloed={solo} />
  </>);
}

/** While the bar is too wide, and only then, it gives way a step at a time, each only if the ones before weren’t enough.
 *  Names give way by themselves. `topbar.css` says what goes at each: 1 the word "Browser", 2 the word "Pinned", 3 who's here
 *  may be fewer, 4 the other words beside icons, 5 the loop's bars, an agent's name beside a solo and some of the song's name;
 *  6 things move closer, 7 the button to the next section, 8 the song's name, 9 the button to the start (their keys still
 *  work), 10 the tempo, unless it's moved. Then, when all sorts of things stand there at once: 11 the solo's words ("Clear
 *  solo" stays), 12 "bpm", with the room a moved tempo kept for it, 13 "Restart", 14 "To Song" and "To 122", 15 the volume's level, which
 *  the speaker then opens, 16 closer still, and the number on Pinned, 17 "3 here" for all the names, 18 "3", 19 "Ready" for "Ready to record". */
const STEPS = 19;
function useSteps(bar: RefObject<HTMLElement | null>) {
  const fit = () => {
    const top = bar.current;
    if (!top) return;
    let step = 0;
    const next = () => { top.dataset.step = Array.from({ length: STEPS }, (_, i) => i + 1).slice(0, ++step).join(" "); };
    delete top.dataset.step;
    // `scrollWidth` doesn't see what only runs into the padding at the right.
    const over = () => {
      const room = top.getBoundingClientRect().right - parseFloat(getComputedStyle(top).paddingRight);
      return top.scrollWidth > top.clientWidth || [...top.children].some((e) => !e.matches("[popover]") && e.getBoundingClientRect().right > room + 0.5);
    };
    while (step < STEPS && over()) next();
    // A button that gave way with the keyboard on it gives that to Back, which always stays.
    const at = document.activeElement;
    if (at?.closest(".topbar .goto") && !(at as HTMLElement).offsetWidth) top.querySelector<HTMLElement>(".goto-back button")!.focus();
  };
  // After every draw, and after the parts in the bar have measured themselves.
  useLayoutEffect(fit);
  useEffect(() => {
    addEventListener("resize", fit);
    void document.fonts.ready.then(fit);
    return () => removeEventListener("resize", fit);
  }, []);
}

/** "Record automation", there only when dawai can. Red ground means recording: while it's on and the song is paused it only
 *  has a red edge. Either way the word stays beside the dot. */
function Recording({ on, playing, off, onPress }: { on: boolean; playing: boolean; off: boolean; onPress: () => void }) {
  const hint = on ? (playing ? "Press again to stop." : "Press Play to record.") : "Records the knobs you turn.";
  const words = !on ? "Record automation" : playing ? "Recording" : "Ready to record";
  return (
    <span className={"record" + (!on ? "" : playing ? " on" : " on ready")} {...switchedOff(off)}>
      <IconButton icon="record" tone="record" label={words} word={on && !playing ? <Shorter whole={words} short="Ready" /> : words} hint={hint} pressed={on} onPress={onPress} />
      <span className="unseen" role="status">{on && !playing ? "Press Play to record." : ""}</span>
    </span>
  );
}

/** Bright, with a number, while something's automation is off. Its hint says what. */
function AllBack({ off, onPress }: { off: readonly string[]; onPress: () => void }) {
  const what = off.length < 3 ? off.join(" and ") : `${off[0]}, ${off[1]} and ${off.length - 2} more`;
  return <IconButton icon={off.length ? "automationOff" : "automation"} label="Re-enable automation" tone={off.length ? "lit" : "rest"}
    hint={off.length ? `Off for ${what}.` : "Re-enable automation"} counted={off.length ? `Off for ${what}.` : undefined} count={off.length}
    cannot={off.length ? undefined : "Re-enable automation: nothing is off."} onPress={onPress} />;
}

/** Dim while nothing of an agent's is waiting or running. It can still be pressed, and then says that: should something run
 *  that isn't seen here, it's stopped all the same. */
function StopAgents({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const agent = (who?: { shape: number }) => !!who && who.shape !== 0;
  const busy = now.silent !== undefined || !!song.playerWaits?.length || song.coming.some((c) => !c.undone && agent(c.who)) || song.players.some((p) => agent(p.who)) || (!!song.tempoMoved?.ramp && agent(song.tempoMoved.who));
  return <IconButton icon="stop" label="Stop agents" tone={busy ? undefined : "rest"} hint={busy ? "(⌘.)" : "Nothing is waiting or running (⌘.)"} cannot={notYet(act, "stopAgents")} onPress={act.stopAgents} />;
}
/** How many bars Capture begins with. */
const CAPTURES = 8;

/** What the top bar says of a solo, and which agents did it: you're left out, since it's only worth saying when it wasn't you. */
function soloWords(soloed: Track[]) {
  const n = soloed.length, heard = `Solo: ${n > 2 ? `${n} tracks` : soloed.map((t) => t.name).join(" and ")}`, short = `Solo: ${n > 1 ? `${n} tracks` : soloed[0]?.name}`;
  const agents = [...new Map(soloed.flatMap((t) => (t.soloedBy && t.soloedBy.shape !== 0 ? [[t.soloedBy.name, t.soloedBy] as const] : []))).values()], [only] = agents;
  const did = agents.map((a) => `${a.name} soloed ${soloed.filter((t) => t.soloedBy?.name === a.name).map((t) => t.name).join(" and ")}`).join(", ");
  return { n, heard, short, agents, only, did };
}

/** Read aloud once when a solo appears, with who did it, and not again as it changes. */
function SoloSaid({ soloed }: { soloed: Track[] }) {
  const { n, heard, agents, only, did } = soloWords(soloed), [said, say] = useState("");
  useEffect(() => say(!n ? "" : `${heard}.${!only ? "" : agents.length > 1 ? ` ${did}.` : ` ${only.name} soloed ${n > 1 && soloed.every((t) => t.soloedBy?.name === only.name) ? "them" : "it"}.`}`), [n > 0]);
  return <span className="unseen solo-said" role="status">{said}</span>;
}

/** With no room for all of them it says "Solo: 2 tracks", and only a track's own long name ends in "…". */
function SoloNote({ soloed, off, onClear }: { soloed: Track[]; off: boolean; onClear: () => void }) {
  const { n, heard, short, agents, only, did } = soloWords(soloed);
  const at = useRef<HTMLElement>(null), [tight, setTight] = useState(false);
  useLayoutEffect(() => {
    const b = at.current;
    if (!b) return;
    const measure = () => {
      const [full, least] = [...b.querySelectorAll<HTMLElement>(".room")].map((e) => e.getBoundingClientRect().width);
      b.style.minWidth = `${Math.ceil(Math.min(least!, LONG_NAME))}px`;
      setTight(full! > b.getBoundingClientRect().width + 0.5);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(b);
    void document.fonts.ready.then(measure);
    return () => watch.disconnect();
  }, [heard, short, n > 0]);
  return n > 0 && (
    <span className="solo-note" {...switchedOff(off)}>
      {/* The two `.room`s aren't seen: they're how wide the whole sentence is, and the short one. */}
      <b ref={at} data-hint={heard}><i className="room" aria-hidden>{heard}</i><i className="room least" aria-hidden>{short}</i>{tight ? <><span className="unseen">{heard}</span><span className="words" aria-hidden>{short}</span></> : <span className="words">{heard}</span>}</b>
      {only && <span className="by" data-hint={did}>{agents.length > 1 ? agents.map((a) => <Mark key={a.name} who={a} />) : <Who who={only} />}<span className="unseen">{did}</span></span>}
      <Button title={only ? `${heard}, by ${agents.map((a) => a.name).join(" and ")}` : heard} onPress={onClear}>Clear solo</Button>
    </span>
  );
}
/** How much of "Only …" with a long name stays when there's no room: about as much as "Only 2 tracks". */
const LONG_NAME = 92;

/** "Bass", "Bass and Hats", "Bass, Hats, Perc and 4 more". */
const upToThree = (names: string[]) => (names.length > 3 ? `${names.slice(0, 3).join(", ")} and ${names.length - 3} more` : names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0]!);

/** There for as long as there's a band. With little room it only says "Looping" or "Loop", and never goes away. */
function LoopButton({ song, now, act, off }: { song: Song; now: Now; act: Act; off: boolean }) {
  const { now: there, waiting } = song.loop ?? {}, band = waiting ?? there;
  if (!band) return null;
  const on = !waiting && !!there?.on, bars = inWords(song, band), who = band.by?.name, title = waiting ? `${who ? `${who} is about` : "About"} to loop ${bars}. Cancel (L)` : on ? `${who ? `${who} is looping` : "Looping"} ${bars}. Stop looping (L)` : `Loop ${bars} (L)`;
  return <span className="loops" {...switchedOff(off)}><Button hollow on={on} waiting={!!waiting} label={`Loop ${aloud(song, band)}${waiting ? ", waiting. Cancel" : ""}`} title={title} onPress={() => pressLoop(song, act, now.beat())}>{on ? "Looping" : "Loop"}<span className="which">{"\u00a0"}{inNumbers(song, band)}</span></Button></span>;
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
  <Popover kind="quiet" button={<Shorter whole="Restart to hear" short="Restart" />} hint="Restart to hear" label="Restart to hear">
    <p className="says">{playing ? "Some changes were made while the song was playing. You’ll hear them after you pause and press Play again." : "Some changes were made while the song was playing. You’ll hear them when you press Play."}</p>
  </Popover>
);

/** What a name in the top bar opens. `name`: the one that goes with your songs. `onConnect`: it can't reach dawai since you made a new key. */
function About({ who, name, off, save, onConnect }: { who: Person; name?: string; off: boolean; save: Act["yourName"]; onConnect?: () => void }) {
  if (onConnect) return <><Who who={who} /><span>Can’t reach dawai since you made a new key.</span><Button small onPress={onConnect}>Connect again</Button></>;
  if (who.shape === 0) return <><Who who={who} />{name !== undefined && <YourName name={name} off={off} save={save} />}</>;
  const now = { working: "Working now.", here: "Here. It used dawai in the last ten minutes, or has something waiting or running.", quiet: "Quiet. Nothing from it for ten minutes." }[who.is ?? "here"];
  return <><Who who={who} /><span>{now}</span></>;
}
