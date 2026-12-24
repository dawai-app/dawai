// Tempo, signature and key: the top bar's button, which says what's true at the playhead, and the panel it opens, which says and
// changes what's true where it was opened.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { flushSync } from "react-dom";
import { Button, Choices, Field, Heading, Menu, Popover, useFrame } from "../look/index.ts";
import { MODES, keyName, keyNotes, noteMenu, pitchClass, readKey } from "../link/units.ts";
import { barAt, changeBar, holds, tempoAt } from "./bars.ts";
import type { Act, Now, Song } from "./model.ts";

const BOTTOMS = ["1", "2", "4", "8", "16", "32"];
const exact = (x: number) => Math.round(x * 1000) / 1000;

/** What the button says at a beat. While the tempo glides it's in whole numbers, so it counts rather than flickers. */
function facts(song: Song, beat: number) {
  const bpm = tempoAt(song.tempos, beat), { top, bottom } = holds(song.signatures, beat);
  return [`${holds(song.tempos, beat).bpm === bpm ? bpm : Math.round(bpm)} bpm`, `${top}/${bottom}`, keyName(song.key)];
}

/** Where the panel was opened. `n`: which time, so it starts afresh. */
interface Opened { at: number; paused: boolean; n: number }
/** What a typed field still has to send, for when the panel closes on it. */
type Leaving = RefObject<Set<() => void>>;

export function Times({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const box = useRef<HTMLSpanElement>(null), words = useRef<HTMLSpanElement>(null), leaving = useRef(new Set<() => void>()), latest = useRef(now);
  const [opened, open] = useState<Opened>();
  latest.current = now;

  // It writes only what changed, and never draws the rest of the top bar again.
  const write = () => {
    const all = facts(song, now.beat()), button = box.current!.querySelector("button")!, hint = `Tempo, signature and key: ${all.join(" ")}`;
    all.forEach((text, i) => { const e = words.current!.children[i]!; if (e.textContent !== text) e.textContent = text; });
    if (button.title !== hint) { button.title = hint; button.setAttribute("aria-label", hint); }
  };
  useLayoutEffect(write);
  useFrame(write);

  useEffect(() => {
    const panel = box.current!.querySelector<HTMLElement>("[popover]")!, look = (e: Event) => {
      if (e.target !== panel) return;
      if ((e as ToggleEvent).newState === "closed") return leaving.current.forEach((leave) => leave());
      // At once, as the panel then puts the keyboard on its first field.
      flushSync(() => open((was) => ({ at: latest.current.beat(), paused: !latest.current.playing, n: (was?.n ?? 0) + 1 })));
    };
    panel.addEventListener("beforetoggle", look);
    return () => panel.removeEventListener("beforetoggle", look);
  }, []);

  return (
    <span className="times" ref={box}>
      <Popover kind="quiet" button={<span className="facts" ref={words}><span /><span /><span /></span>} hint="Tempo, signature and key" label="Tempo, signature and key">
        <div className="times-panel">{opened && <Panel key={opened.n} song={song} act={act} place={opened} onPlace={(at) => open({ ...opened, at })} leaving={leaving} />}</div>
      </Popover>
    </span>
  );
}

/** A number that's sent on Enter or on leaving the field, never on each key: typing 200 would first play at 20. */
function Typed({ label, unit, value, range, read, leaving, onSend }: { label: string; unit?: string; value: number; range: string; read: (text: string) => number | undefined; leaving: Leaving; onSend: (value: number) => ReturnType<Act["setKey"]> }) {
  const [text, setText] = useState<string>(), [problem, setProblem] = useState<string>(), typed = useRef<string>(undefined);
  const type = (to?: string) => { typed.current = to; setText(to); setProblem(undefined); };
  const send = (byEnter?: boolean) => {
    if (typed.current === undefined) return;
    const n = read(typed.current);
    if (n === undefined) return byEnter ? setProblem(range) : type(undefined); // on leaving it, the old number comes back
    type(undefined);
    if (n !== value) void Promise.resolve(onSend(n)).then((wrong) => wrong && setProblem(wrong));
  };
  const latest = useRef(send);
  latest.current = send;
  useEffect(() => {
    const leave = () => latest.current(), all = leaving.current;
    all.add(leave);
    return () => { all.delete(leave); };
  }, [leaving]);
  // The first Escape puts the old number back and leaves the panel open, the second closes it.
  const back = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || typed.current === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    type(undefined);
  };
  return (
    <div className="typed" onKeyDown={back} onBlur={() => send()}>
      <Field label={label} hideLabel unit={unit} value={text ?? String(value)} problem={problem} onChange={type} onEnter={() => send(true)} />
    </div>
  );
}

const fine = (low: number, high: number) => (text: string) => { const n = Number(text); return text.trim() && n >= low && n <= high ? n : undefined; };
const bpmRead = (text: string) => { const n = fine(20, 400)(text); return n === undefined ? undefined : exact(n); };
const topRead = (text: string) => { const n = fine(1, 32)(text); return Number.isInteger(n) ? n : undefined; };

/** What dawai said was wrong with the last press, if anything. */
function useSaid() {
  const [said, set] = useState<string>();
  return [said, (wrong: ReturnType<Act["setKey"]>) => { set(undefined); void Promise.resolve(wrong).then((w) => set(w || undefined)); }] as const;
}

function Panel({ song, act, place, onPlace, leaving }: { song: Song; act: Act; place: Opened; onPlace: (at: number) => void; leaving: Leaving }) {
  const tempo = holds(song.tempos, place.at), after = song.tempos[song.tempos.indexOf(tempo) + 1], sign = holds(song.signatures, place.at);
  const next = changeBar(song, place.at, place.paused), there = (all: { at: number }[]) => all.some((c) => Math.abs(c.at - next.at) < 0.001);
  const [tempoSaid, tempoSays] = useSaid(), [signSaid, signSays] = useSaid(), [keySaid, keySays] = useSaid();
  const key = readKey(song.key), notes = noteMenu(song.key).map((n) => keyName(n));
  const part = (name: string, at: number, more: boolean) => <Heading>{name}{more && <span className="from">{at ? `From bar ${barAt(song, at)}` : "From the start"}</span>}</Heading>;
  const buttons = (what: "tempo" | "signature", taken: boolean, mark: { id: string; at: number }, add: () => void, says: typeof tempoSays) => (
    <span className="buttons">
      {!taken && <Button small label={`Change the ${what} from bar ${next.bar} on`} onPress={() => { add(); onPlace(next.at); }}>Change from bar {next.bar}</Button>}
      {mark.at > 0 && <Button small label={`Remove this ${what} change`} onPress={() => says(act.removeMark(mark.id))}>Remove this change</Button>}
    </span>
  );
  return (
    <>
      <section aria-label="Tempo">
        {part("Tempo", tempo.at, song.tempos.length > 1)}
        <Typed key={tempo.id} label="Tempo" unit="bpm" value={tempo.bpm} range="From 20 to 400" read={bpmRead} leaving={leaving} onSend={(bpm) => act.setTempo(tempo.id, { bpm })} />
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
          <Typed key={sign.id} label="Beats in a bar" value={sign.top} range="From 1 to 32" read={topRead} leaving={leaving} onSend={(top) => act.setSignature(sign.id, { top })} />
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
