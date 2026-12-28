// A number that's typed, such as a tempo or a loop's length.
import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { Button, Field } from "../look/index.ts";
import { barAt, startOf } from "./bars.ts";
import { clipBars } from "./kept.ts";
import type { Clip, Song } from "./model.ts";
import type { ClipActs } from "./picked.ts";
import { near } from "./snap.ts";

/** What a typed field still has to send, for when the panel closes on it. */
export type Leaving = RefObject<Set<() => void>>;

/** What typed words stand for, or what's wrong with them. */
export type Read = (text: string) => { value: number } | { wrong: string };

/** A value that's sent on Enter or on leaving the field, never on each key: typing 200 would first play at 20. `shown`: its
 *  label is in sight, beside it. `name`: what's read, and said by the bar at the bottom, if the label alone isn't
 *  enough. `as`: how it's written, if not as the bare number. `done`: it's in a panel of its own, which
 *  Enter closes, and what's there is ready to be typed over. */
export function Typed({ label, name, shown, unit, value, as, read, leaving, done, onSend }: { label: string; name?: string; shown?: boolean; unit?: string; value: number; as?: string; read: Read; leaving?: Leaving; done?: () => void; onSend: (value: number) => Promise<string | void> | string | void }) {
  const [text, setText] = useState<string>(), [problem, setProblem] = useState<string>(), typed = useRef<string>(undefined);
  const type = (to?: string) => { typed.current = to; setText(to); setProblem(undefined); };
  const send = (byEnter?: boolean) => {
    if (typed.current === undefined) return byEnter ? done?.() : undefined; // nothing to send, and Enter still closes a panel
    const is = read(typed.current);
    if ("wrong" in is) {
      if (!byEnter) type(undefined); // on leaving it, the old value comes back
      return setProblem(is.wrong);
    }
    type(undefined);
    if (is.value !== value) void Promise.resolve(onSend(is.value)).then((wrong) => wrong && setProblem(wrong));
    if (byEnter) done?.();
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
    <div className={shown ? "typed shown" : "typed"} onKeyDown={back} onBlur={() => send()} onFocus={done && ((e) => (e.target as HTMLInputElement).select?.())}>
      <Field label={label} name={name} hideLabel={!shown} unit={unit} value={text ?? as ?? String(value)} problem={problem} onChange={type} onEnter={() => send(true)} />
    </div>
  );
}

/** How long a clip's loop is, in bars: "Loop 4 bars". `at`: where the clip starts in the song, for the bar there. Without it
 *  the bar is the clip's own. Give it a `key` by its clip, or what was typed for one would count for another. */
export function LoopLength({ song, clip, at, act }: { song: Song; clip: Clip; at?: number; act: Pick<ClipActs, "loopClip"> }) {
  const bar = barOf(song, clip, at);
  const bars = Math.round((clip.beats / bar) * 100) / 100;
  return <Typed label="Loop" shown unit={bars === 1 ? "bar" : "bars"} value={bars} read={barsRead} onSend={(n) => act.loopClip(clip.id!, near(n * bar))} />;
}
/** How long a bar is where a clip starts in the song, or without `at` the clip's own. */
const barOf = (song: Song, clip: Clip, at?: number) => (at === undefined ? clipBars(song, clip).bar : startOf(song, barAt(song, at) + 1) - startOf(song, barAt(song, at)));
/** Beside it: the loop again after itself, to be varied there. */
export function DoubleLoop({ song, clip, at, act }: { song: Song; clip: Clip; at?: number; act: Pick<ClipActs, "doubleLoop"> }) {
  const tooLong = near(2 * clip.beats) > near(MOST_BARS * barOf(song, clip, at));
  return <Button small title="Make the loop twice as long, with a copy in the second half" cannot={tooLong ? `A loop can’t be longer than ${MOST_BARS} bars.` : undefined} onPress={() => void act.doubleLoop(clip.id!)}>Double</Button>;
}
/** The longest loop a person can ask for here. */
const MOST_BARS = 64;
/** A number from one end to the other. `such`: what to say of words that are no number. */
export const numberRead = (low: number, high: number, such?: string): Read => (text) => {
  const n = text.trim() ? Number(text) : NaN, range = `From ${low} to ${high}`;
  return n >= low && n <= high ? { value: n } : { wrong: Number.isNaN(n) && such ? such : range };
};
/** "2", "2 bars" or "1 bar". */
const number = numberRead(0.01, MOST_BARS, "Type a number of bars, such as 4");
const barsRead: Read = (text) => number(text.trim().replace(/\s*bars?$/i, ""));
