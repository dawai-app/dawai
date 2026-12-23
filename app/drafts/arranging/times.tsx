// Mock-up: tempo, signature and key. One button in the top bar opens one panel for all three.
// The chief designer builds the button. Until then it's put in place of the words the top bar has now.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Button, Choices, Field, Heading, Menu, Notice, Popover, useFrame } from "../../look/index.ts";
import { barAt, clips, barsUntil, key, setTimes, signatures, tempoAt, tempos, times, useTimes, type Bar, type Times as All } from "./song.ts";

const NOTES = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"], MODES = ["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian"], BOTTOMS = ["1", "2", "4", "8", "16", "32"];
const last = <T extends { at: number }>(list: T[], at: number) => list.findLast((x) => x.at <= at + 1e-6) ?? list[0]!;
const offBar = () => { const bars = barsUntil(2000); return clips.filter((c) => Math.abs(barAt(bars, c.at).at - c.at) > 0.001).length; };

let tell: (said?: { text: string; was: All }) => void = () => {};
/** One change of tempo or signature, from the panel or the ruler. It says so when it leaves clips off the bar lines. */
export function changeTimes(next: Partial<All>) {
  const was = times(), before = offBar();
  setTimes(next);
  const more = offBar() - before;
  tell(more > 0 ? { text: `${more === 1 ? "1 clip no longer starts" : `${more} clips no longer start`} on a bar line.`, was } : undefined);
}

export function Times({ beat, playing, bars, about, onAbout }: { beat: () => number; playing: boolean; bars: Bar[]; about?: number; onAbout: (at?: number) => void }) {
  useTimes();
  const [host] = useState(() => { const s = document.createElement("span"); s.className = "times"; return s; }), [place, setPlace] = useState(beat()), [said, say] = useState<{ text: string; was: All }>(), [, look] = useState(0), shown = useRef("");
  useEffect(() => { document.querySelector(".facts")!.after(host); if (new URLSearchParams(location.search).has("times")) setTimeout(() => host.querySelector("button")!.click(), 50); }, [host]);
  // What the button says is true now, so it counts up through a glide.
  const now = () => `${Math.round(tempoAt(beat()))} ${JSON.stringify(last(signatures, beat()))}`;
  useFrame(() => { if (now() !== shown.current) { shown.current = now(); look((n) => n + 1); } });
  // The panel stays on the place it was opened for, though the song plays on.
  useEffect(() => { const p = host.querySelector(".popover")!, open = (e: Event) => { if ((e as ToggleEvent).newState === "open") setPlace((was) => (opening.current ?? beat() ?? was)); else onAbout(undefined); opening.current = undefined; }; p.addEventListener("beforetoggle", open); return () => p.removeEventListener("beforetoggle", open); }, [host, beat, onAbout]);
  const opening = useRef<number>(undefined);
  useEffect(() => { if (about !== undefined) { opening.current = about; host.querySelector<HTMLElement>(".popover")!.showPopover(); } }, [about, host]);

  const s = last(signatures, beat());
  tell = say;
  return (
    <>
      {createPortal(<Popover button={<span className="times-words"><span>{Math.round(tempoAt(beat()))} bpm</span><span>{s.top}/{s.bottom}</span><span>{key ? `${key.note} ${key.mode}` : "No key"}</span></span>} label="Tempo, signature and key">
        <Panel key={place} place={place} setPlace={setPlace} playing={playing} bars={bars} change={changeTimes} />
      </Popover>, host)}
      {said && <div className="times-said"><Notice actions={[{ name: "Undo", onPress: () => { setTimes(said.was); say(undefined); } }]}>{said.text}</Notice></div>}
    </>
  );
}

function Panel({ place, setPlace, playing, bars, change }: { place: number; setPlace: (at: number) => void; playing: boolean; bars: Bar[]; change: (next: Partial<All>) => void }) {
  const tempo = last(tempos, place), sign = last(signatures, place), after = tempos[tempos.indexOf(tempo) + 1];
  const [bpm, setBpm] = useState(String(tempo.bpm)), [top, setTop] = useState(String(sign.top));
  const here = barAt(bars, place), next = Math.abs(here.at - place) < 0.001 && !playing ? here : bars[here.number]!, bar = (at: number) => barAt(bars, at).number;
  const fine = (text: string, low: number, high: number) => { const n = Number(text); return text.trim() !== "" && n >= low && n <= high ? n : undefined; }, whole = (text: string) => { const n = fine(text, 1, 32); return Number.isInteger(n) ? n : undefined; };
  const part = (name: string, at: number, more: boolean) => <Heading>{name}{more && <span className="from">{at ? `From bar ${bar(at)}` : "From the start"}</span>}</Heading>;
  const buttons = (list: "tempos" | "signatures", now: { at: number }) => {
    const all: { at: number }[] = list === "tempos" ? tempos : signatures, taken = all.some((x) => x.at === next.at);
    return <span className="buttons">
      {!taken && <Button small label={`Change the ${list === "tempos" ? "tempo" : "signature"} from bar ${next.number} on`} onPress={() => { change({ [list]: [...all, list === "tempos" ? { ...now, bpm: Math.round(tempoAt(next.at)), at: next.at } : { ...now, at: next.at }].sort((a, b) => a.at - b.at) }); setPlace(next.at); }}>Change from bar {next.number}</Button>}
      {now.at > 0 && <Button small label={`Remove this ${list === "tempos" ? "tempo" : "signature"} change`} onPress={() => { change({ [list]: all.filter((x) => x !== now) }); setPlace(place + 1e-9); }}>Remove this change</Button>}
    </span>;
  };
  return (
    <div className="times-panel">
      <section>{part("Tempo", tempo.at, tempos.length > 1)}
        <Field label="Tempo" hideLabel unit="bpm" value={bpm} problem={fine(bpm, 20, 400) ? undefined : "From 20 to 400"} onChange={(t) => { setBpm(t); const n = fine(t, 20, 400); if (n) change({ tempos: tempos.map((x) => (x === tempo ? { ...x, bpm: n } : x)) }); }} />
        {after && <div className="until"><span className="dim">At bar {bar(after.at)}: {after.bpm} bpm</span><Choices label={`How it gets to ${after.bpm} bpm`} options={["Jump to it", "Glide to it"] as const} value={tempo.then === "line" ? "Glide to it" : "Jump to it"} onChoose={(v) => change({ tempos: tempos.map((x) => (x === tempo ? { ...x, then: v === "Jump to it" ? "hold" : "line" } : x)) })} /></div>}
        {buttons("tempos", tempo)}
      </section>
      <section>{part("Signature", sign.at, signatures.length > 1)}
        <div className="side-by-side"><Field label="Beats in a bar" hideLabel value={top} problem={whole(top) ? undefined : "From 1 to 32"} onChange={(t) => { setTop(t); const n = whole(t); if (n) change({ signatures: signatures.map((x) => (x === sign ? { ...x, top: n } : x)) }); }} /><span>/</span><Menu label="Length of a beat" options={BOTTOMS} value={String(sign.bottom)} onChoose={(v) => change({ signatures: signatures.map((x) => (x === sign ? { ...x, bottom: Number(v) } : x)) })} /></div>
        <p className="dim">Notes stay where they are. Only the bar lines move.</p>
        {buttons("signatures", sign)}
      </section>
      <section><Heading>Key</Heading>
        <div className="side-by-side"><Menu label="Key" options={["No key", ...NOTES]} value={key?.note ?? "No key"} onChoose={(v) => setTimes({ key: v === "No key" ? undefined : { note: v, mode: key?.mode ?? "major" } })} />{key && <Menu label="Mode" options={MODES} value={key.mode} onChoose={(mode) => setTimes({ key: { note: key!.note, mode } })} />}</div>
        <p className="dim">{key ? "Agents and players go by this. Your notes don’t change." : "Agents and players choose their own notes."}</p>
      </section>
    </div>
  );
}
