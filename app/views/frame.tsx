// What stays in place while the views change: the top bar, the macros, the next 8 bars, the browser at the left and the
// panel on the right.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import {
  ActionsAt,
  Blank, Button, Choices, Day, Drawing, Field, Heading, IconButton, Knob, LiveList, Mark, Menu, Names, PanelUnder, PastLine, Popover, Row, WaitingLabel, Who, off as switchedOff, colours, letters, useArrows, useFrame, type Person,
} from "../look/index.ts";
import { barAt, position } from "./bars.ts";
import { Connect, ConnectAgent } from "./connect.tsx";
import { byDay } from "./days.ts";
import { GotoButtons, type Goto } from "./goto.tsx";
import type { Sides } from "./layout.ts";
import { KeepBox, type KeepAsked } from "./keep.tsx";
import { playerMenu } from "./clipmenu.ts";
import { aloud, inNumbers, inWords, nextBars, pressLoop } from "./loop.ts";
import { useConnects, type ShowLink } from "./connecting.tsx";
import { Moves } from "./moves.tsx";
import { type Event as Line, LAST_LOST, LOST, MAYBE, canSilence, closes, drawn, kept, landsAt, notYet, typing, wayBack, channels, type Act, type Change, type Fault, type MoveTarget, type NewMacro, type NotRamped, type Now, type Saved, type Song, type Track, type Trouble, type View, type Volume as VolumeNow, type Way, marked } from "./model.ts";
import { Volume } from "./volume.tsx";
import { Songs } from "./songs.tsx";
import { Shorter, Times } from "./times.tsx";

function Position({ song, now }: { song: Song; now: Now }) {
  const ref = useRef<HTMLSpanElement>(null);
  useFrame(() => {
    const text = position(song, now.beat());
    if (ref.current && ref.current.textContent !== text) ref.current.textContent = text;
  });
  return <span ref={ref} className={"position" + (now.silent === undefined ? "" : " silent")} aria-label="Position" role="timer" />;
}

export function TopBar({ song, last, now, view, act, goto, trouble, none, saved, quit, saveAsked, onWhyNotSaved, unheard, volume, agents, keepAt, keeping, connecting, onView, onKeeping = () => {}, onConnecting, sides, onSide, clipped, onClipped }: { song: Song; last?: Song; now: Now; view: View; act: Act; goto?: Goto; trouble?: Trouble; none: boolean; saved: Saved; quit?: string; saveAsked: number; onWhyNotSaved?: () => void; unheard: boolean; volume?: VolumeNow; agents: boolean; keepAt?: RefObject<HTMLSpanElement | null>; keeping?: KeepAsked; connecting: boolean; onView: (view: View) => void; onKeeping?: (asked?: Omit<KeepAsked, "n">) => void; onConnecting: (on: boolean) => void; sides: Sides; onSide: (side: keyof Sides, open: boolean) => void; clipped?: boolean; onClipped: () => void }) {
  const tracks = drawn(song), solo = tracks.filter((t) => t.soloed);
  // While dawai can't be reached nothing is drawn as launched. `last`, the song as it was, keeps the button in its place.
  const away = (last ? drawn(last) : tracks).filter((t) => t.launched !== undefined).map((t) => t.name);
  const off = !!trouble, bar = useRef<HTMLElement>(null);
  const upcoming = song.coming.filter((c) => !c.undone).length;
  useSteps(bar);
  return (<>
    <header className="topbar" ref={bar}>
      <Button kind="main" disabled={off} cannot={notYet(act, "play")} onPress={act.play} {...(now.silent !== undefined && { label: `Unmute. ${now.silent} is playing with the sound off.`, title: `${now.silent} is playing with the sound off.` })} {...(now.agentsHeard && { title: "Agents can start it too, and you’ll hear it." })} {...(now.playing && now.silent === undefined && !notYet(act, "silence") && { title: "Pause (Space). Shift Space also silences what rings." })}>{now.silent !== undefined ? "Unmute" : now.playing ? "Pause" : "Play"}</Button>
      {!none && goto && <GotoButtons song={song} now={now} act={act} trouble={trouble} goto={goto} />}
      {!none && <Position song={song} now={now} />}
      {!none && !notYet(act, "record") && <Recording on={!!song.recording} playing={now.playing} off={off} onPress={() => act.record(!song.recording)} />}
      <span ref={keepAt} className="keeps" {...switchedOff(off)}><IconButton icon="capture" label="Capture" word="Capture" hint="Capture: puts the last bars you heard into Song." cannot={notYet(act, "keep")} onPress={() => onKeeping(keeping ? undefined : { bars: CAPTURES })} /></span>
      {!none && trouble !== "fault" && act.songs && <Songs song={song} now={now} act={act} off={off} saved={saved} />}
      {!none && <Times song={song} now={now} act={act} off={off} />}
      <LoopButton song={song} now={now} act={act} off={off} />
      {away.length > 0 && <span className="back-to-song" {...switchedOff(off)}><Button waiting={!!song.back} title={upToThree(away)} {...(!song.back && { label: "Back to Song" })} onPress={() => act.backToSong()}>{song.back ?? <Shorter whole="Back to Song" short="To Song" />}</Button></span>}
      <SoloNote soloed={solo} off={off} onClear={act.clearSolo} />
      {saved !== "yes" && saved !== "unsaid" && <NotSaved saved={saved} quit={quit} asked={saveAsked} onOpen={onWhyNotSaved} />}
      {unheard && <span className="not-heard" {...switchedOff(off)}><NotHeard playing={now.playing} /></span>}
      <Choices tabs label="View" options={["Song", "Clips", "Sound"] as const} keys={["1", "2", "3"]} value={view} onChoose={onView} />
      <span className="spacer" />
      {!none && volume && <span className="listening" {...switchedOff(off)}><Volume volume={volume} act={act} /></span>}
      <Names people={song.people} about={(who) => <About who={who} onConnect={act.connect && song.people.some((p) => p.oldKey && p.name === who.name) ? () => onConnecting(true) : undefined} />} />
      <span className="agent-icons">
        {act.connect && <Connect act={act} people={song.people} agents={agents} trouble={trouble} open={connecting} onOpen={onConnecting} />}
        {!none && <span className="autoback" {...switchedOff(off)}><AllBack off={song.off ?? []} onPress={act.allBack} /></span>}
        <span className="stop-agents" {...switchedOff(off)}><StopAgents song={song} now={now} act={act} /></span>
      </span>
      {!none && <span className="sides">
        {clipped && <button type="button" className="button master-clipped" aria-label="Clipped on Master. Show it" title="Master has been over 0 dB. Press to see what to do." onClick={onClipped}>Clipped</button>}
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
 *  Names give way by themselves, before any step. `views.css` says what goes at each: 1 the words beside icons, 2 the loop's
 *  bars, an agent's name beside a solo and some of the song's name; 3 things move closer, 4 the button to the next section,
 *  5 the song's name, 6 the button to the start (their keys still work), 7 the tempo, unless it's moved. Then, when all sorts
 *  of things stand there at once: 8 the solo's words ("Clear solo" stays), 9 "bpm", 10 "Restart", 11 "To Song" and
 *  "To 122", 12 the volume's level, which the speaker then opens, 13 closer still. */
function useSteps(bar: RefObject<HTMLElement | null>) {
  const fit = () => {
    const top = bar.current;
    if (!top) return;
    let step = 0;
    const next = () => { top.dataset.step = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13].slice(0, ++step).join(" "); };
    delete top.dataset.step;
    // `scrollWidth` doesn't see what only runs into the padding at the right.
    const over = () => {
      const room = top.getBoundingClientRect().right - parseFloat(getComputedStyle(top).paddingRight);
      return top.scrollWidth > top.clientWidth || [...top.children].some((e) => !e.matches("[popover]") && e.getBoundingClientRect().right > room + 0.5);
    };
    while (step < 13 && over()) next();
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

/** "Record automation", there only when dawai can. Red means recording, so then the word stays beside the dot. */
function Recording({ on, playing, off, onPress }: { on: boolean; playing: boolean; off: boolean; onPress: () => void }) {
  const hint = on ? (playing ? "Recording. Press to stop." : "Recording. Press Play to record.") : "Records the knobs you turn.";
  return (
    <span className={"record" + (on ? " on" : "")} {...switchedOff(off)}>
      <IconButton icon="record" tone="record" label={on ? "Recording" : "Record automation"} word={on ? "Recording" : "Record automation"} hint={hint} pressed={on} onPress={onPress} />
      <span className="unseen" role="status">{on && !playing ? "Press Play to record." : ""}</span>
    </span>
  );
}

/** Bright, with a number, while something's automation is off. Its hint says what. */
function AllBack({ off, onPress }: { off: readonly string[]; onPress: () => void }) {
  const what = off.length < 3 ? off.join(" and ") : `${off[0]}, ${off[1]} and ${off.length - 2} more`;
  return <IconButton icon={off.length ? "automationOff" : "automation"} label="Re-enable automation" tone={off.length ? "lit" : "rest"}
    hint={off.length ? `Re-enable automation. Off for ${what}.` : "Re-enable automation"} counted={off.length ? `Off for ${what}.` : undefined} count={off.length}
    cannot={off.length ? undefined : "Re-enable automation: nothing is off."} onPress={onPress} />;
}

/** Dim while nothing of an agent's is waiting or running. It can still be pressed, and then says that: should something run
 *  that isn't seen here, it's stopped all the same. */
function StopAgents({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const agent = (who?: { shape: number }) => !!who && who.shape !== 0;
  const busy = now.silent !== undefined || !!song.playerWaits?.length || song.coming.some((c) => !c.undone && agent(c.who)) || song.players.some((p) => agent(p.who)) || (!!song.tempoMoved?.ramp && agent(song.tempoMoved.who));
  return <IconButton icon="stop" label="Stop agents" tone={busy ? undefined : "rest"} hint={busy ? "Stop agents (⌘.)" : "Stop agents (⌘.). Nothing is waiting or running."} cannot={notYet(act, "stopAgents")} onPress={act.stopAgents} />;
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
      <b ref={at} title={heard}><i className="room" aria-hidden>{heard}</i><i className="room least" aria-hidden>{short}</i>{tight ? <><span className="unseen">{heard}</span><span className="words" aria-hidden>{short}</span></> : <span className="words">{heard}</span>}</b>
      {only && <span className="by" title={did}>{agents.length > 1 ? agents.map((a) => <Mark key={a.name} who={a} />) : <Who who={only} />}<span className="unseen">{did}</span></span>}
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

/** What a name in the top bar opens. */
/** `onConnect`: it can't reach dawai since you made a new key. */
function About({ who, onConnect }: { who: Person; onConnect?: () => void }) {
  if (onConnect) return <><Who who={who} /><span>Can’t reach dawai since you made a new key.</span><Button small onPress={onConnect}>Connect again</Button></>;
  const now = who.shape === 0 ? "This is you, at this Mac." : { working: "Working now.", here: "Here. It used dawai in the last ten minutes, or has something waiting or running.", quiet: "Quiet. Nothing from it for ten minutes." }[who.is ?? "here"];
  return <><Who who={who} /><span>{now}</span></>;
}

/** `added`: a macro was just made elsewhere, so its name is ready to type. `shows`: the list to open. */
/** A setting that "Ramp…" was chosen for. `n`: each time counts. */
export interface AskRamp { target: MoveTarget; n: number }

export function Macros({ song, act, knobs, added, shows, ramping }: { song: Song; act: Act; knobs: (id: string, element: HTMLElement | null) => void; added?: NewMacro; shows?: ShowLink; ramping?: AskRamp }) {
  const [ramp, set] = useState<{ target?: MoveTarget; to: string; over: string }>({ to: "90", over: "4" }), [renaming, rename] = useState<{ id: string; group?: string }>();
  const connects = useConnects();
  useEffect(() => { if (added) rename(added); }, [added]);
  const box = useRef<HTMLDivElement>(null), off = notYet(act, "ramp");
  // A refusal stays until something is typed or another setting is chosen. The first macro is there until one is.
  const [no, refuse] = useState<Exclude<NotRamped, void>>(), edits = useRef(0);
  const macro = (id: string): MoveTarget => ({ box: id, setting: "value" });
  const chosen = (ramp.target && act.rampOf?.(ramp.target)) || (song.macros[0] && act.rampOf?.(macro(song.macros[0].id)));
  // The picked one stays listed after the macros, also while a macro is chosen.
  const [picked, pick] = useState<MoveTarget>(), other = picked && act.rampOf?.(picked);
  const options = [...song.macros.map((m) => ({ name: m.name, target: macro(m.id) })), ...(other && !("box" in picked! && song.macros.some((m) => m.id === picked!.box)) ? [{ name: other.name, target: picked! }] : [])];
  // A macro is offered 90 %. Anything else is where it is now: going on to 90 % could be far louder than meant.
  const isMacro = (at: MoveTarget) => "box" in at && at.setting === "value" && song.macros.some((m) => m.id === at.box);
  const choose = (target: MoveTarget) => { const is = act.rampOf?.(target); if (is) change({ target, to: isMacro(target) ? "90" : is.percent ? is.text.replace(/\s*%$/, "") : is.text }); };
  // "to" is selected in an effect of its own: by then the box shows what was asked for.
  const heard = useRef(0), [asked, ask] = useState(0);
  // In a window too short for all the big knobs and the box, the box is folded to a button until it's asked for.
  const [short, setShort] = useState(false), [boxOpen, open] = useState(false), wasShort = useRef(false), folded = short && !boxOpen;
  const unfold = () => { open(true); ask((n) => n + 1); };
  useEffect(() => {
    if (!ramping || heard.current === ramping.n) return;
    heard.current = ramping.n;
    pick(ramping.target);
    choose(ramping.target);
    unfold();
  }, [ramping]);
  const change = (by: Partial<typeof ramp>) => { edits.current++; refuse(undefined); set({ ...ramp, ...by }); };
  // A macro whose list is open and that someone else removes is told of. After Delete the keyboard goes to the next one.
  const opened = useRef<{ id: string; name: string }>(undefined), next = useRef<{ gone: string; to?: string }>(undefined);
  useLayoutEffect(() => {
    const open = opened.current, there = open && song.macros.find((m) => m.id === open.id);
    if (there) open.name = there.name;
    else if (open) { opened.current = undefined; act.lostMacro(open.id, open.name); }
    const was = next.current;
    if (!was || song.macros.some((m) => m.id === was.gone)) return;
    next.current = undefined;
    if (was.to) column.current!.querySelector<HTMLElement>(`[data-macro="${CSS.escape(was.to)}"] [role=slider]`)?.focus();
  }, [song.macros]);
  const remove = (id: string) => {
    const at = song.macros.findIndex((m) => m.id === id), m = song.macros[at]!;
    next.current = { gone: id, to: (song.macros[at + 1] ?? song.macros[at - 1])?.id };
    void act.removeMacro(id, m.name, m.links.length);
  };
  // The list opens once the new row is in the song.
  const shown = useRef(0);
  useEffect(() => {
    if (!shows || shown.current === shows.n || !song.macros.find((m) => m.id === shows.macro)?.links.some((l) => l.id === shows.link)) return;
    shown.current = shows.n;
    const button = column.current!.querySelector<HTMLElement>(`[data-macro="${CSS.escape(shows.macro)}"] [popovertarget]`);
    if (button && !document.getElementById(button.getAttribute("popovertarget")!)?.matches(":popover-open")) button.click();
  }, [shows, song.macros]);
  // In a low window the column scrolls, so it's brought into sight whole.
  useEffect(() => { if (no) { open(true); box.current!.scrollIntoView({ block: "nearest" }); } }, [no]);
  const start = () => {
    const at = edits.current;
    void Promise.resolve(act.ramp?.(chosen!.id, ramp.to, ramp.over)).then((no) => { if (at === edits.current) refuse(no || undefined); });
  };
  // Only the big knobs scroll. But where not even one of them would fit, the ramp scrolls with them.
  const column = useRef<HTMLDivElement>(null), [tight, setTight] = useState(false);
  // What moves is made anew, so the keyboard is put back where it was in it.
  const was = useRef(false), held = useRef(-1);
  const moving = () => [...column.current!.parentElement!.querySelectorAll<HTMLElement>(".ramp-box :is(select, input, button), .ramp-fold button, .record button")];
  const measure = () => {
    const bigs = column.current!, all = bigs.parentElement!, style = getComputedStyle(all), gap = parseFloat(style.rowGap); // closer in a low window
    const high = (e: Element | null) => (e ? e.getBoundingClientRect().height + gap : 0);
    const knobs = bigs.querySelectorAll("[data-macro]"), knob = knobs[0]?.getBoundingClientRect().height ?? 0;
    // What all the knobs take: down to the last one's button, not the room it keeps empty below. Its line, if it has one now,
    // isn't counted, so that the box doesn't come and go with what moves a knob.
    const last = knobs[knobs.length - 1], end = last?.querySelector(":scope > button")?.getBoundingClientRect().bottom;
    const every = end === undefined ? 0 : end - knobs[0]!.getBoundingClientRect().top - (last!.querySelector(".note")?.getBoundingClientRect().height ?? 0);
    // "+ Macro" stands closer than the rest, so it takes less.
    const add = all.querySelector(".add-macro")!, close = getComputedStyle(add);
    const room = all.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom) - high(add) - parseFloat(close.marginTop) - parseFloat(close.marginBottom);
    // The box is measured also while it's folded. One that has the keyboard as the window gets short stays open.
    const full = all.querySelector(".ramp-box"), isShort = !!full && room - high(full) < every;
    if (isShort !== wasShort.current) {
      wasShort.current = isShort;
      setShort(isShort);
      if (isShort) open(!!full!.contains(document.activeElement));
    }
    const fold = all.querySelector(".ramp-fold");
    const next = room - high(fold ?? full) < knob;
    if (next === was.current) return;
    was.current = next;
    held.current = moving().indexOf(document.activeElement as HTMLElement);
    setTight(next);
  };
  // Where words are cut off at an end of the knobs, they fade out there. Room kept for a line that isn't there is nothing cut off.
  const edges = () => {
    const bigs = column.current!, box = bigs.getBoundingClientRect(), last = bigs.lastElementChild;
    const parts = last?.matches(".macro") ? [...last.querySelectorAll(":scope > :not([popover])")] : last ? [last] : [];
    bigs.toggleAttribute("data-above", !!bigs.firstElementChild && bigs.firstElementChild.getBoundingClientRect().top < box.top - 0.5);
    bigs.toggleAttribute("data-below", parts.some((e) => e.getBoundingClientRect().bottom > box.bottom + 0.5));
  };
  useLayoutEffect(measure);
  useLayoutEffect(edges);
  // A knob's line comes and goes without this being drawn again.
  useLayoutEffect(() => {
    const size = new ResizeObserver(edges), lines = new MutationObserver(edges);
    size.observe(column.current!);
    lines.observe(column.current!, { childList: true, characterData: true, subtree: true });
    return () => { size.disconnect(); lines.disconnect(); };
  }, []);
  useEffect(() => { if (asked) box.current?.querySelector<HTMLInputElement>("input")?.select(); }, [asked]); // "to"
  useLayoutEffect(() => moving()[held.current]?.focus(), [tight]);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(measure);
    watch.observe(column.current!.parentElement!);
    return () => watch.disconnect();
  }, []);
  // Neither is there until it works: most of what's in the box would look as if it did.
  const rest = (<>
    {!off && chosen && folded && <div className="ramp-fold"><Button kind="quiet" onPress={unfold}>Fade to…</Button></div>}
    {!off && chosen && <div className={folded ? "ramp-box folded" : "ramp-box"} ref={box}>
      <Heading>Fade</Heading>
      <Menu label="What to fade" options={options.map((o) => o.name)} value={chosen.name} onChoose={(name) => choose(options.find((o) => o.name === name)!.target)} />
      <div aria-live="polite"><Field label="to" unit={chosen.percent ? "%" : undefined} value={ramp.to} problem={no?.field === "to" ? no.refused : undefined} onChange={(to) => change({ to })} onEnter={start} /></div>
      <div aria-live="polite"><Field label="over" unit="bars" value={ramp.over} problem={no?.field === "over" ? no.refused : undefined} onChange={(over) => change({ over })} onEnter={start} /></div>
      <Button onPress={start}>Start</Button>
    </div>}
  </>);
  return (
    <>
      <div className="bigs" ref={column} onScroll={edges}>
      {song.macros.map((m) => {
        const things = m.links.length, moves = things ? `Moves ${things === 1 ? "1 thing" : `${things} things`}` : "Moves nothing yet";
        return (
        <div key={m.id} className="macro" data-macro={m.id} ref={(e) => knobs(m.id, e)}>
          <Knob name={m.name} size="large" value={m.value} at={m.at} says={m.says} mover={m.mover} coming={m.coming} live={m.live} text={m.text} movedBy={m.movedBy} changed={song.justSet?.get(`${m.id} value`)} ramp={m.ramp} start={0} onTurn={(v) => act.macro(m.id, v)} onType={typing(m.read, (v, exact) => act.macro(m.id, v, exact))}
            back={wayBack(act, m.back)} pick={connects.picking !== undefined && connects.picking !== m.id ? (connects.takes(m.id) ? "can" : "cannot") : undefined}
            onRename={renaming?.id === m.id ? (name) => closes(name && name !== m.name ? act.renameMacro(m.id, name, renaming.group) : undefined, () => rename(undefined)) : undefined}
            menu={[{ name: "Rename", keys: "⌘R", onPress: () => rename({ id: m.id }) }, ...connects.menu({ box: m.id, setting: "value" }),
              { name: "What it moves", onPress: () => column.current!.querySelector<HTMLElement>(`[data-macro="${CSS.escape(m.id)}"] [popovertarget]`)!.click() }, { name: "Remove", onPress: () => remove(m.id) }]} />
          <Popover kind="quiet" small button={moves} hint={`${moves}: ${m.name}`} label={`What ${m.name} moves`}>
            <Moves source={m} movers={[...song.macros, ...channels(song).flatMap((t) => t.controls)]} act={act} first={shows?.macro === m.id ? shows : undefined} onPick={() => connects.start(m.id)} onDelete={() => remove(m.id)} onOpen={(open) => { opened.current = open ? { id: m.id, name: m.name } : undefined; }} />
          </Popover>
        </div>
        );
      })}
      {!song.macros.length && <p className="none">No macros yet.</p>}
      {tight && rest}
      </div>
      <span className="add-macro"><Button small onPress={() => void Promise.resolve(act.addMacro()).then((made) => { if (made) rename(made); })}>+ Macro</Button></span>
      {!tight && rest}
    </>
  );
}

const AHEAD = 8; // bars
/** A ramp that's under way. It can only be stopped where it is. */
const running = (c: Change) => !!c.long && c.bar <= 0 && !c.when;

export const changeRow = (id: string) => `change-${id}`; // where a waiting change is in the Agents panel
export const happenedRow = (id: string) => `happened-${id}`; // and where one that's been made is

const focus = (row: HTMLElement) => row.focus({ focusVisible: true } as FocusOptions);
/** To a line of What's happened, with the keyboard. A list that's being used holds newer lines back, so they're asked for. */
export function toHappened(id: string) {
  const row = () => document.getElementById(happenedRow(id)), there = row();
  if (there) return focus(there);
  document.querySelector<HTMLElement>('[aria-label$="new in History. Show"]')?.click();
  requestAnimationFrame(() => { const shown = row(); if (shown) focus(shown); });
}

/** Where "Show it" goes, or nothing if the line isn't in the list or the thing is gone. */
export function goingTo(song: Song, act: Act, { line, at }: Way, onLine = toHappened): (() => void) | undefined {
  if (line !== undefined) return song.happened.some((e) => e.id === line) ? () => onLine(line) : undefined;
  const track = at && song.tracks.find((t) => t.id === at.track), show = act.showInSong;
  return show && track && (at.clip === undefined || track.placed.some((p) => p.clip.id === at.clip)) ? () => show(at) : undefined;
}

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
  const paused = !now.playing && song.coming.some((c) => marked(c) && !running(c) && !c.when), note = useRef<HTMLSpanElement>(null);
  const [noteWide, measureNote] = useState(0);
  useLayoutEffect(() => { measureNote(note.current ? note.current.offsetWidth + 14 : 0); });
  // Two lines of labels. A person's own get their places first, then agents' in what's left. What doesn't fit is counted at
  // the end of the second line, which then ends sooner.
  const first = song.coming.filter((c) => marked(c) && !c.when).sort((a, b) => Number(a.who.shape !== 0) - Number(b.who.shape !== 0) || landsAt(a) - landsAt(b));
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
          const track = drawn(song).find((t) => t.id === c.track);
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

/** The clip that's open in the editor, if one is. */
export type OpenClip = () => { id: string; name: string; track: string } | undefined;

/** "Add player", beside the list's heading. Which clip is open is asked when it's pressed. */
function AddPlayer({ act, openClip }: { act: Act; openClip: OpenClip }) {
  const [menu, setMenu] = useState<{ x: number; y: number; clip: ReturnType<OpenClip> }>(), place = useRef<HTMLSpanElement>(null);
  const open = () => { const r = place.current!.getBoundingClientRect(); setMenu({ x: r.left, y: r.bottom, clip: openClip() }); };
  // The menu isn't inside what opens it, or a press on one of its lines would open it again.
  return <><span ref={place}><Button small cannot={notYet(act, "addPlayer")} onPress={open}>Add player</Button></span>
    {menu && (menu.clip ? <ActionsAt at={menu} label="Add player" onClose={() => setMenu(undefined)} items={playerMenu(act, menu.clip.id, `On “${menu.clip.name}”, ${menu.clip.track}`)} />
      // Nothing to choose, so it isn't a menu. The keyboard goes to the words, which reads them out.
      : <PanelUnder under={place.current!.querySelector("button")!} label="Add player" onClose={() => setMenu(undefined)}><p tabIndex={-1}>Open a clip first, then add a player to it.</p></PanelUnder>)}
  </>;
}

export function AgentsPanel({ song, playing = true, act, agents, onConnect, onChangeKeep, openClip }: { song: Song; playing?: boolean; act: Act; agents: boolean; onConnect: () => void; onChangeKeep?: (of: string, bars: number, newest?: true) => void; openClip?: OpenClip }) {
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
  // Why a change couldn't be undone, with "Show it" to each thing that's in the way.
  const notUndone = ({ id, refused, ways = [] }: Line) => {
    const said = refusal(id, refused), causes = ways.flatMap((way) => { const onShow = goingTo(song, act, way); return onShow ? [{ text: way.text, onShow }] : []; });
    if (!said || !causes.length) return said;
    return causes.length > 1 ? { ...said, causes } : { ...said, actions: [{ name: "Show it", label: `Show it: ${causes[0]!.text}`, onPress: causes[0]!.onShow }] };
  };
  // What opening a line shows: what it did, in dawai's words, and the way there.
  const details = ({ text, lines, show }: Line) => {
    const way = show && act.showInSong;
    return (lines || way) && <>
      {lines?.map((line, i) => <p key={i}>{line}</p>)}
      {way && <Button small label={`Show in the song: ${text}`} onPress={() => way(show)}>Show in the song</Button>}
    </>;
  };
  return (
    <>
      {act.connect && !agents && <ConnectAgent onConnect={onConnect} />}
      <section>
        <LiveList heading="Upcoming changes" count={song.coming.filter((c) => !c.undone).length} empty="Nothing is waiting to land." gone="No longer waiting">
          {song.coming.map((c) => {
            if (c.undone) return <Row key={c.id} id={changeRow(c.id)} who={c.who} on={c.on} what={c.text} when={`undone by ${c.undone}`} past hint="It stays here until its undo lands too. You may hear it before that." />;
            const does = running(c) ? "Stop" : "Cancel";
            return <Row key={c.id} id={changeRow(c.id)} who={c.who} on={c.on} what={c.text} refusal={stays(c)} when={when(c)} actions={[{ name: does, cannot: notYet(act, "cancel"), label: `${does}: ${c.text}`, onPress: () => act.cancel(c.id) }]}>
              {c.waits && <span className="waits">Waits for {c.waits}</span>}
            </Row>;
          })}
        </LiveList>
      </section>
      <section>
        <LiveList heading="Players" action={openClip && <AddPlayer act={act} openClip={openClip} />} empty="No players yet." gone={(id) => (song.playerWaits?.includes(id) ? "Upcoming changes" : "No longer listed")}>
          {song.players.map((p) => <Row key={p.id} who={p.who} when={p.when} past={!p.running && !p.note}
            what={p.text}
            actions={[...(p.gone && !p.running ? [] : [{ name: p.running ? "Stop" : "Start", cannot: notYet(act, "player"), label: `${p.running ? "Stop" : "Start"}: ${p.text}`, onPress: () => act.player(p.id) }]),
              ...(p.running || p.gone ? [] : [{ name: "Remove", label: `Remove: ${p.text}`, onPress: () => act.removePlayer(p.id) }])]}>
            {/* Below the two lines a row has for its text, so that all of it can be read. */}
            {p.note && <span className={p.failed ? "problem" : "dim"}>{p.note}</span>}
            {p.unheard && <span className="dim">{p.unheard}</span>}
            {/* At the end of its own line, next to what it puts right, so that Stop never moves. */}
            {p.still && <span className="dim" title={p.still.names}>{p.still.text}{p.still.names && <span className="spoken"> {p.still.names}</span>}
              {p.still.again && <> <Button label={`Restart: ${p.text}`} cannot={notYet(act, "player")} onPress={() => act.startPlayer(p.id)}>Restart</Button></>}</span>}
            {p.onClip && <Button small label={`Convert to notes: ${p.text}`} cannot={notYet(act, "keepNotes")} onPress={() => act.keepNotes(p.id)}>Convert to notes</Button>}
          </Row>)}
        </LiveList>
      </section>
      <section>
        <LiveList heading="History" empty="Changes to the song show up here, and any of them can be undone." gone="No longer listed">
          {byDay(song.happened).flatMap(({ day, line: e }) => [day && <Day key={day.key}>{day.name}</Day>, e.edit
            ? <Row key={e.id} id={happenedRow(e.id)} who={e.who} on={e.on} details={details(e)} what={e.text} when={e.undone ? `undone by ${e.undone}` : e.when} past={!!e.undone} refusal={notUndone(e)} actions={[{ name: e.undone ? "Redo" : "Undo", cannot: notYet(act, "undo"), label: `${e.undone ? "Redo" : "Undo"}: ${e.text}`, onPress: () => act.undo(e.id) },
              ...(onChangeKeep && e.keep !== undefined && !e.undone && !notYet(act, "keep") ? [{ name: "Change", label: `Change: ${e.text}`, onPress: () => onChangeKeep(e.id, e.keep!, e.newest) }] : [])]} />
            : <PastLine key={e.id} who={e.who}>{e.text}</PastLine>])}
        </LiveList>
      </section>
    </>
  );
}

/** Instead of the next 8 bars, which mean nothing while nothing plays. */
export function SoundTrouble({ trouble, none, act, saved, fault, quit }: { trouble: Trouble; none: boolean; act: Act; saved: Saved; fault?: Fault; quit?: string }) {
  const cannot = notYet(act, "startSound"), again = cannot ? undefined : { name: "Restart dawai", main: true, onPress: act.startSound };
  // When the button goes, the keyboard goes to the message. Read while drawing: afterwards the button has lost it.
  const road = useRef<HTMLDivElement>(null), silences = canSilence(act, trouble, fault);
  const had = useMemo(() => !silences && !!road.current?.contains(document.activeElement), [silences]);
  useLayoutEffect(() => {
    if (had && trouble === "fault") road.current?.focus();
  }, [had]);
  return (
    <div className={"road" + (none ? " grows" : "")} ref={road} {...(trouble === "fault" && { tabIndex: -1, "data-read": true })}>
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
      {trouble === "fault" && <Blank wide aloud failed title={fault?.title ?? "Something went wrong in dawai"} action={silences ? { name: "Silence it", main: true, onPress: act.silence } : undefined}>{fault?.text} {quit} {kept(saved, MAYBE, LOST, LAST_LOST)}</Blank>}
      {trouble === "other" && <Blank wide aloud title="dawai was updated while it was running">
        This window can’t show your song until you quit dawai and open it again. Any music goes on until then. {quit}
      </Blank>}
    </div>
  );
}

/** What the Master tab says while Master is marked. The same mark as "Clipped" on its level in Clips. */
function Clipped({ onSeen }: { onSeen?: () => void }) {
  return (<div className="over-said">
    <p>Master has been over 0 dB, so the loudest moments may crackle. Turn down Master, or the loudest tracks, in Clips.</p>
    <span><Button onPress={() => {
      document.querySelector<HTMLElement>('.side [role="tab"][aria-selected="true"]')?.focus(); // the button goes, so the keyboard goes to its tab
      onSeen?.();
    }}>Clear</Button></span>
  </div>);
}

const PANELS = ["Agents", "Master", "About"] as const;
export type Panel = (typeof PANELS)[number];

/** The browser, or the panel at the right. When it shuts with the keyboard in it, that goes to the button that opens it. */
function SidePanel({ side, name, children }: { side: "browser" | "side"; name: string; children: ReactNode }) {
  const at = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const here = at.current!, button = () => here.parentElement?.querySelector<HTMLElement>(`.sides [aria-label="${side === "side" ? "Agents" : "Browser"}"]`);
    return () => { if (here.contains(document.activeElement)) button()?.focus({ focusVisible: true } as FocusOptions); };
  }, []);
  return <aside ref={at} className={side} aria-label={name}>{children}</aside>;
}

/** Puts the parts in their places. */
export function Frame({ top, browser, macros, road, side, open, master, measurements, about, notices, bar, panel, onPanel, clipped, onSeen, off, children }: { top: ReactNode; browser?: ReactNode; macros: ReactNode; road: ReactNode; side: ReactNode; open: boolean; master?: ReactNode; measurements?: ReactNode; about?: ReactNode; notices?: ReactNode; bar?: ReactNode; panel: Panel; onPanel: (panel: Panel) => void; clipped?: boolean; onSeen?: () => void; off?: boolean; children: ReactNode }) {
  return (
    <div className={"frame" + (bar ? " picking" : "") + (browser ? " has-browser" : "") + (open ? " has-side" : "")}>
      {top}
      {browser && <SidePanel side="browser" name="Browser"><div className="scrolls" {...switchedOff(off)}>{browser}</div></SidePanel>}
      <aside className="macros" aria-label="Macros" {...switchedOff(off)}>{macros}</aside>
      {road}
      <main className="view" {...switchedOff(off)}>{bar}{children}</main>
      {open && <SidePanel side="side" name={panel}>
        <Choices tabs label="Panel" options={PANELS} value={panel} after={clipped ? { Master: <span className="clipped-word">clipped</span> } : undefined} onChoose={onPanel} />
        <div className={"scrolls" + (panel === "About" ? " about-panel" : "")} {...switchedOff(off)}>{panel === "Agents" ? side : panel === "About" ? about : <>{clipped ? <Clipped onSeen={onSeen} /> : null}{master}{measurements}</>}</div>
      </SidePanel>}
      {notices}
    </div>
  );
}
