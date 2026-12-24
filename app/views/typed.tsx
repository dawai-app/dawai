// A number that's typed, such as a tempo or a loop's length.
import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { Field } from "../look/index.ts";
import { barAt, startOf } from "./bars.ts";
import { clipBars } from "./kept.ts";
import type { Clip, Song } from "./model.ts";
import type { ClipActs } from "./picked.ts";
import { near } from "./snap.ts";

/** What a typed field still has to send, for when the panel closes on it. */
export type Leaving = RefObject<Set<() => void>>;

/** A number that's sent on Enter or on leaving the field, never on each key: typing 200 would first play at 20. `shown`: its
 *  label is in sight, beside it. */
export function Typed({ label, shown, unit, value, range, read, leaving, onSend }: { label: string; shown?: boolean; unit?: string; value: number; range: string; read: (text: string) => number | undefined; leaving?: Leaving; onSend: (value: number) => Promise<string | void> | string | void }) {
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
    const leave = () => latest.current(), all = leaving?.current;
    all?.add(leave);
    return () => { all?.delete(leave); };
  }, [leaving]);
  // The first Escape puts the old number back and leaves the panel open, the second closes it.
  const back = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || typed.current === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    type(undefined);
  };
  return (
    <div className={shown ? "typed shown" : "typed"} onKeyDown={back} onBlur={() => send()}>
      <Field label={label} hideLabel={!shown} unit={unit} value={text ?? String(value)} problem={problem} onChange={type} onEnter={() => send(true)} />
    </div>
  );
}

/** How long a clip's loop is, in bars: "Loop 4 bars". `at`: where the clip starts in the song, for the bar there. Without it
 *  the bar is the clip's own. Give it a `key` by its clip, or what was typed for one would count for another. */
export function LoopLength({ song, clip, at, act }: { song: Song; clip: Clip; at?: number; act: Pick<ClipActs, "loopClip"> }) {
  const bar = at === undefined ? clipBars(song, clip).bar : startOf(song, barAt(song, at) + 1) - startOf(song, barAt(song, at));
  const bars = Math.round((clip.beats / bar) * 100) / 100;
  return <Typed label="Loop" shown unit={bars === 1 ? "bar" : "bars"} value={bars} range="From 0.01 to 64" read={barsRead} onSend={(n) => act.loopClip(clip.id!, near(n * bar))} />;
}
const barsRead = (text: string) => { const n = Number(text); return n >= 0.01 && n <= 64 ? n : undefined; };
