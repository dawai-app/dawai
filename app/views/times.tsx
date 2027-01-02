// Tempo, signature and key: the top bar's button, which says what's true at the playhead, and the panel it opens, which says and
// changes what's true where it was opened. A hand also moves the tempo that's heard, which changes nothing in the song: by
// dragging the button, or in the panel under "Now". Then the number says what's heard, and the way back is beside it.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from "react";
import { flushSync } from "react-dom";
import { Button, Choices, Heading, Mark, Menu, Popover, Wave, off as switchedOff, useFrame } from "../look/index.ts";
import { MODES, keyName, keyNotes, noteMenu, pitchClass, readKey } from "../link/units.ts";
import { barAt, changeBar, holds, tempoAt } from "./bars.ts";
import { useConnects } from "./connecting.tsx";
import type { Act, Now, Song } from "./model.ts";
import { Typed, numberRead, type Leaving, type Read } from "./typed.tsx";

const BOTTOMS = ["1", "2", "4", "8", "16", "32"];
const exact = (x: number) => Math.round(x * 1000) / 1000;
/** A moved tempo is told to two places. */
const cents = (x: number) => Math.round(x * 100) / 100;
const within = (bpm: number) => Math.max(20, Math.min(400, bpm));

/** The tempo that's heard at the playhead. */
const heardAt = (song: Song, now: Now) => cents(now.tempo?.() ?? tempoAt(song.tempos, now.beat()));

/** What the button says at a beat. While the tempo glides or ramps it's in whole numbers, so it counts rather than flickers. */
function facts(song: Song, now: Now) {
  const beat = now.beat(), own = tempoAt(song.tempos, beat), { top, bottom } = holds(song.signatures, beat), moved = song.tempoMoved;
  const ramp = moved?.ramp && !moved.ramp.over() ? moved.ramp : undefined, bpm = moved ? heardAt(song, now) : own;
  const number = ramp || (!moved && holds(song.tempos, beat).bpm !== own) ? Math.round(bpm) : bpm;
  const who = moved?.macro ?? (moved?.who && (moved.who.shape === 0 ? "you" : moved.who.name));
  return {
    bpm: `${number} bpm`, to: ramp ? `, to ${Math.round(ramp.to)}` : "", signature: `${top}/${bottom}`, key: keyName(song.key),
    moved: moved && `, ${moved.macro ? `mapped: ${moved.macro}` : `moved${who ? ` by ${who}` : ""}`}. The song’s tempo is ${Math.round(own * 10) / 10}.`,
  };
}

/** Where the panel was opened. `n`: which time, so it starts afresh. */
export interface Opened { at: number; paused: boolean; n: number }

/** Words with a shorter form for a top bar with no room: `topbar.css` says which shows. Whoever uses it gives the button its
 *  whole name, to be read. */
export const Shorter = ({ whole, short }: { whole: string; short: string }) => <><span className="whole">{whole}</span><span className="short" aria-hidden>{short}</span></>;

export function Times({ song, now, act, off }: { song: Song; now: Now; act: Act; off?: boolean }) {
  const words = useRef<HTMLSpanElement>(null), leaving = useRef(new Set<() => void>()), latest = useRef(now);
  const [opened, open] = useState<Opened>();
  const moved = song.tempoMoved, who = moved?.who, { tempo: pick } = useConnects();
  latest.current = now;

  // It writes only what changed, and never draws the rest of the top bar again.
  const write = () => {
    const all = facts(song, now), here = words.current!, button = here.closest("button")!;
    // While picking what a macro should move, a press connects the tempo and opens nothing.
    const hint = pick ? `${all.bpm}${all.to}: tempo. ${pick.hint}` : `${all.bpm}${all.to}${all.moved ?? ""} ${all.signature} ${all.key}: tempo, signature and key`;
    for (const [part, words] of [["number", all.bpm.replace(" bpm", "")], ["to", all.to]] as const) {
      const e = here.querySelector(`.${part}`)!;
      if (e.textContent !== words) e.textContent = words;
    }
    if (button.dataset.hint !== hint) { button.dataset.hint = hint; button.setAttribute("aria-label", hint); }
  };
  useLayoutEffect(write);
  useFrame(write);

  useEffect(() => {
    const panel = words.current!.closest("button")!.popoverTargetElement as HTMLElement, look = (e: Event) => {
      if (e.target !== panel) return;
      if ((e as ToggleEvent).newState === "closed") return leaving.current.forEach((leave) => leave());
      // At once, as the panel then puts the keyboard on its first field.
      flushSync(() => open((was) => ({ at: latest.current.beat(), paused: !latest.current.playing, n: (was?.n ?? 0) + 1 })));
    };
    panel.addEventListener("beforetoggle", look);
    return () => panel.removeEventListener("beforetoggle", look);
  }, []);

  const drag = useTempoDrag(song, now, act, !off && !act.cannot?.has("turnTempo"));
  const back = () => {
    words.current!.closest("button")!.focus(); // the way back goes, and the keyboard stays with the tempo
    act.giveTempoBack();
  };
  return (
    <span className={"tempo" + (moved ? " moved" : "") + (drag.can ? " can-drag" : "")} {...drag.props}>
      <Popover kind="quiet" button={<span className="facts" ref={words}>
        <span className="bpm-part" data-pick={pick && (pick.can ? "can" : "cannot")}>{moved?.macro ? <Wave /> : who && who.shape !== 0 ? <Mark who={who} /> : null}<span className="bpm"><span className="number" /><span className="unit"> bpm</span></span><span className="to" /></span>
      </span>} hint="Tempo, signature and key" label="Tempo, signature and key">
        <div className="times-panel">{opened && <Panel key={opened.n} song={song} now={now} act={act} place={opened} onPlace={(at) => open({ ...opened, at })} leaving={leaving} />}</div>
      </Popover>
      {moved && <span className="tempo-back" {...switchedOff(off)}><Button label={song.tempos.length > 1 ? "Song’s tempo" : `Back to ${song.tempos[0]!.bpm}`} cannot={act.cannot?.has("giveTempoBack") ? "dawai can’t do this yet." : undefined} {...(song.tempos.length > 1 && { title: "The song’s tempo changes come back on." })} onPress={back}>
        {song.tempos.length > 1 ? "Song’s tempo" : <Shorter whole={`Back to ${song.tempos[0]!.bpm}`} short={`To ${song.tempos[0]!.bpm}`} />}
      </Button></span>}
    </span>
  );
}

/** So far is a press still a click, which opens the panel. And so many pixels are one beat a minute. */
const CLICK = 4, PER_BPM = 2;

/** Up or down anywhere on the button moves the tempo: 1 bpm at a time, with Shift 5, with Cmd 0.1. */
function useTempoDrag(song: Song, now: Now, act: Act, can: boolean) {
  const drag = useRef<{ from: number; y: number; to: number; sent?: number; moves: boolean }>(undefined), dragged = useRef(false);
  const latest = useRef(act);
  latest.current = act;
  const letGo = () => {
    const moved = drag.current?.moves;
    drag.current = undefined;
    if (!moved) return;
    latest.current.letGoTempo();
    // The click that comes with letting go opens nothing.
    dragged.current = true;
    setTimeout(() => { dragged.current = false; });
  };
  useEffect(() => letGo, []);
  const props = {
    onPointerDown: (e: PointerEvent) => {
      const button = (e.target as Element).closest("button");
      if (!can || e.button !== 0 || e.ctrlKey || !button?.querySelector(".facts")) return;
      button.setPointerCapture(e.pointerId);
      drag.current = { from: e.clientY, y: e.clientY, to: heardAt(song, now), moves: false };
    },
    onPointerMove: (e: PointerEvent) => {
      const d = drag.current;
      if (!d || (!d.moves && Math.abs(e.clientY - d.from) < CLICK)) return;
      d.moves = true;
      const step = e.metaKey ? 0.1 : e.shiftKey ? 5 : 1;
      d.to = within(d.to + ((d.y - e.clientY) / PER_BPM) * (e.metaKey ? 0.1 : 1));
      d.y = e.clientY;
      const bpm = cents(Math.round(d.to / step) * step);
      // Also when it's the number that's there already: taking it ends a ramp.
      if (bpm !== d.sent) latest.current.turnTempo((d.sent = bpm));
    },
    onPointerUp: letGo,
    onPointerCancel: letGo,
    onLostPointerCapture: letGo,
    onClickCapture: (e: MouseEvent) => {
      if (!dragged.current || !(e.target as Element).closest("button")?.querySelector(".facts")) return;
      e.preventDefault();
      e.stopPropagation();
    },
  };
  return { can, props };
}

const bpms = numberRead(20, 400), tops = numberRead(1, 32);
const bpmRead: Read = (text) => { const r = bpms(text); return "value" in r ? { value: exact(r.value) } : r; };
const topRead: Read = (text) => { const r = tops(text); return "value" in r && !Number.isInteger(r.value) ? { wrong: "From 1 to 32" } : r; };

/** What dawai said was wrong with the last press, if anything. */
function useSaid() {
  const [said, set] = useState<string>();
  return [said, (wrong: ReturnType<Act["setKey"]>) => { set(undefined); void Promise.resolve(wrong).then((w) => set(w || undefined)); }] as const;
}

/** The tempo that's heard, as a number to type or to step with ↑ and ↓. Nothing of the song changes. */
function NowTempo({ song, now, act, leaving }: { song: Song; now: Now; act: Act; leaving: Leaving }) {
  const [heard, hear] = useState(() => heardAt(song, now)), stepped = useRef<number>(undefined), told = useRef(heard), asked = useRef(0);
  // Only when what's told changes: a step shows at once, and what's told is behind it for a moment. Nor while a step has no
  // answer yet: what's told then is from an earlier one, and would take the box back.
  useFrame(() => { const is = heardAt(song, now); if (!asked.current && is !== told.current) hear((told.current = is)); });
  const turn = (bpm: number) => {
    hear(bpm);
    asked.current++;
    void Promise.resolve(act.turnTempo(bpm)).finally(() => asked.current--);
  };
  const letGo = () => {
    if (stepped.current === undefined) return;
    stepped.current = undefined;
    act.letGoTempo();
  };
  useEffect(() => letGo, []);
  const step = (e: KeyboardEvent) => {
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    const way = e.key === "ArrowUp" ? 1 : -1, from = stepped.current ?? heard;
    // With Shift to the next 5 that way, with Cmd finely.
    const to = e.metaKey ? from + way * 0.1 : e.shiftKey ? (way > 0 ? Math.floor(from / 5 + 1e-6) + 1 : Math.ceil(from / 5 - 1e-6) - 1) * 5 : from + way;
    stepped.current = within(cents(to));
    turn(stepped.current);
  };
  return (
    <div onKeyDown={step} onKeyUp={(e) => (e.key.startsWith("Arrow") || e.key === "Meta") && letGo()} onBlur={letGo}>
      <Typed label="Now" name="Tempo now" shown unit="bpm" value={heard} read={bpmRead} leaving={leaving} onSend={(bpm) => { turn(bpm); act.letGoTempo(); }} />
    </div>
  );
}

export function Panel({ song, now, act, place, onPlace, leaving }: { song: Song; now?: Now; act: Act; place: Opened; onPlace: (at: number) => void; leaving: Leaving }) {
  const tempo = holds(song.tempos, place.at), after = song.tempos[song.tempos.indexOf(tempo) + 1], sign = holds(song.signatures, place.at);
  const next = changeBar(song, place.at, place.paused), there = (all: { at: number }[]) => all.some((c) => Math.abs(c.at - next.at) < 0.001);
  const [tempoSaid, tempoSays] = useSaid(), [signSaid, signSays] = useSaid(), [keySaid, keySays] = useSaid();
  const key = readKey(song.key), notes = noteMenu(song.key).map((n) => keyName(n));
  const part = (name: string, at: number, more: boolean) => <Heading>{name}{more && <span className="from">{at ? `From bar ${barAt(song, at)}` : "From the start"}</span>}</Heading>;
  const buttons = (what: "tempo" | "signature", taken: boolean, mark: { id: string; at: number }, add: () => void, says: typeof tempoSays) => (
    <span className="buttons">
      {!taken && <Button small label={`Change from bar ${next.bar} on: the ${what}`} onPress={() => { add(); onPlace(next.at); }}>Change from bar {next.bar}</Button>}
      {mark.at > 0 && <Button small label={`Remove this change: the ${what}`} onPress={() => says(act.removeMark(mark.id))}>Remove this change</Button>}
    </span>
  );
  // What's heard is written into the song, and the move is over, so nothing sounds different. It's one change with Undo.
  const keep = () => tempoSays(Promise.resolve(act.setTempo(song.tempos[0]!.id, { bpm: heardAt(song, now!) })).then((wrong) => { if (!wrong) act.giveTempoBack(); return wrong; }));
  const ways = useRef<HTMLSpanElement>(null), connects = useConnects();
  const under = () => { const r = ways.current!.getBoundingClientRect(); return { x: r.left, y: r.bottom }; };
  const moves = connects.menu({ tempo: true }, false, under);
  return (
    <>
      <section aria-label="Tempo">
        {part("Tempo", tempo.at, song.tempos.length > 1)}
        {now && !act.cannot?.has("turnTempo") && <NowTempo song={song} now={now} act={act} leaving={leaving} />}
        {now && song.tempoMoved && song.tempos.length === 1 && <span className="buttons"><Button small onPress={keep}>Make this the song’s tempo</Button></span>}
        {now && moves.length > 0 && <span className="buttons" ref={ways}>{moves.map((m) => <Button key={m.name} small onPress={m.onPress!}>{m.name}</Button>)}</span>}
        <Typed key={tempo.at} label="In the song" shown unit="bpm" value={tempo.bpm} read={bpmRead} leaving={leaving} onSend={(bpm) => act.setTempo(tempo.id, { bpm })} />
        {after && <div className="until">
          <span className="dim">At bar {barAt(song, after.at)}: {after.bpm} bpm</span>
          <Choices label={`How it gets to ${after.bpm} bpm`} options={["Jump to it", "Glide to it"] as const} value={tempo.glides ? "Glide to it" : "Jump to it"} onChoose={(v) => tempoSays(act.setTempo(tempo.id, { glides: v === "Glide to it" }))} />
        </div>}
        {buttons("tempo", there(song.tempos), tempo, () => { const before = holds(song.tempos, next.at); tempoSays(act.addTempo(next.at, exact(tempoAt(song.tempos, next.at)), before.glides)); }, tempoSays)}
        {tempoSaid && <p className="problem" role="alert">{tempoSaid}</p>}
      </section>
      <section aria-label="Signature">
        {part("Signature", sign.at, song.signatures.length > 1)}
        <div className="side-by-side">
          <Typed key={sign.at} label="Beats in a bar" value={sign.top} read={topRead} leaving={leaving} onSend={(top) => act.setSignature(sign.id, { top })} />
          <span aria-hidden>/</span>
          <Menu label="Length of a beat" options={BOTTOMS} value={String(sign.bottom)} onChoose={(v) => signSays(act.setSignature(sign.id, { bottom: Number(v) }))} />
        </div>
        <p className="dim">Notes stay where they are. Only the bar lines move.</p>
        {buttons("signature", there(song.signatures), sign, () => signSays(act.addSignature(next.at, sign.top, sign.bottom)), signSays)}
        {signSaid && <p className="problem" role="alert">{signSaid}</p>}
      </section>
      <section aria-label="Key">
        <Heading>Key</Heading>
        <div className="side-by-side">
          <Menu label="Key" options={["No key", ...notes]} value={key ? keyName(key.note) : "No key"} onChoose={(v) => keySays(act.setKey(v === "No key" ? undefined : `${noteMenu(song.key)[notes.indexOf(v)]} ${key?.mode ?? "major"}`))} />
          {/* The same key on the piano, by the name the new mode has for it. */}
          {key && <Menu label="Mode" options={MODES} value={key.mode} onChoose={(mode) => keySays(act.setKey(`${keyNotes(mode)[pitchClass(key.note)]} ${mode}`))} />}
        </div>
        <p className="dim">{key ? "Agents and players go by this. Your notes don’t change." : "Agents and players choose their own notes."}</p>
        {keySaid && <p className="problem" role="alert">{keySaid}</p>}
      </section>
    </>
  );
}
