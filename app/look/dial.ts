// What every knob, level and amount does with the mouse and the keyboard. Values go from 0 to 1: whoever owns the
// setting turns them into Hz, dB or semitones, and gives back the words to show.
import { useContext, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { SeveralIn } from "./several.ts";
import type { Person } from "./who.tsx";

/** What's typed, and `stands`, what stood in the field. It returns what's wrong, if anything. `opens`: what the field starts
 *  with, where `text` is rounded. */
export type Typed = ((text: string, stands: string) => string | undefined | void) & { opens?: string };

export interface Setting {
  name: string;
  value: number; // where it was left, 0 to 1
  text: string; // how it reads now, such as "420 Hz"
  peaks?: string; // how far over 0 dB a track has been: "peaks at +2.1 dB". It's said after `text`, and isn't part of what's typed
  peaksUnsaid?: boolean; // while the song plays: a screen reader would be told a new number each time it got louder
  live?: number; // where other things have moved it to
  at?: () => number | undefined; // where a ramp or a curve has it at this moment, if that isn't `value`. A hand begins there, and it's drawn as `live` is, on every frame
  says?: (at: number) => string; // the words for a place on it, such as "820 Hz", so the number can follow `at`. With as many digits from one place to the next
  mover?: () => Mover | undefined; // what has it where `at` says. Nothing when that isn't known: then nobody guesses
  coming?: () => Coming | undefined; // what a change that waits will set it to. It's marked, and what's heard stays as it is
  start?: number; // where Delete and double-click put it back
  round?: Round; // its round values, which Shift goes to. One that only has steps has none
  notches?: number; // on a choice or a switch, the steps from one end to the other: an arrow or Page key moves one of them
  steps?: number; // the same for a knob that counts over a short range, for the keys alone
  movedBy?: string; // "Energy", or "3 things"
  cabled?: Cabled; // a cable goes into it
  mapped?: boolean; // `movedBy` is a macro, so it's said as "Mapped: Energy"
  disabled?: boolean;
  back?: Back; // a hand, a ramp or a player moved it, and there's a way back. Only ever what's told: never worked out here
  onTurn: (value: number) => void; // while it moves
  onDone?: (value: number) => void; // once, at the end of a drag or when the key comes up: one step to undo
  onType?: Typed; // typed after Enter
}

/** The round value nearest to `at`, or with `way` the next one up (1) or down (-1). All from 0 to 1. */
export type Round = (at: number, way?: 1 | -1) => number;
/** A setting that a cable moves, from a macro, an LFO or such. The cable adds to what's set, so this is only drawn, on every
 *  frame: a hand never begins here, and the number stays. `of`: the device, which is asked for while its control is in sight
 *  (`data-watch`). `by`: what moves it, such as "Mapped: Energy", for where it isn't said beside it. `at`: the least and the most it swings to, 0 to 1 as `value`, or nothing while it's where it's set. */
export interface Cabled { of: string; by?: string; at: () => readonly [number, number] | undefined }
/** Where the hand of one that swings stands: in the middle, and a choice on the nearest of its steps. */
export const middle = ([least, most]: readonly [number, number], notches?: number) => (notches ? Math.round(((least + most) / 2) * notches) / notches : (least + most) / 2);

/** `to`: 0 to 1, as `value`, and `text` how that reads. `change`: by its number in About to land. */
export interface Coming { change: number; to: number; text: string }
/** The same with what can be read: whose change it is, and when it lands, such as "at bar 20" or "once you press Play". */
export interface Arriving extends Coming { who: Person; when: string }

/** What has a setting: automation, or a ramp. One that's not `on` any more has left it there. `to`: such as "2 kHz". `by`: whose
 *  it is, and `ends`: when, both as whoever gives it knows them. `curved`: it has automation, which is off since. */
export interface Mover { does: "curve" | "ramp" | "player"; on: boolean; to?: string; by?: string; ends?: number; curved?: boolean }
/** The same with what can be read: who that is, and how long it still takes, such as "3 bars left". */
export interface Named extends Mover { who?: Person; left?: string }

/** The way back for a setting something has moved. Without `held` its automation is off. With it, it has none, and `held` is
 *  what it was, such as "35 %". `since`: "Moss’s ramp" or "Moss turned it", when someone else turned it off. `again`: it has its
 *  automation back by itself, "at bar 17" or "at the next Play". */
export interface Back { held?: string; since?: string; again?: string; onBack: () => void }
/** The line in its menu, and the words on its button where there's room for one. */
export const backLine = (b: Back) => (b.held === undefined ? "Re-enable automation" : `Back to ${b.held}`);
/** Its automation is off, so where there's no room for words an "A" stands for it. */
export const isOff = (s: { back?: Back }) => !!s.back && s.back.held === undefined;
/** Why it isn't following its automation: "automation off since Moss’s ramp", or "automation back at bar 17". */
export const offWords = (b: Back) => (b.again ? `automation back ${b.again}` : `automation off${b.since ? ` since ${b.since}` : ""}`);
/** What a person reads and hears of it: "1.6 kHz, automation off since Moss’s ramp". */
export const reads = (s: Pick<Setting, "text" | "peaks" | "movedBy" | "mapped" | "back">) => s.text + (s.peaks ? `, ${s.peaks}` : "") + (s.movedBy ? `, ${s.mapped ? "mapped:" : "moved by"} ${s.movedBy}` : "") + (isOff(s) ? `, ${offWords(s.back!)}` : "");

/** Without end zeros: "1.20 kHz" is "1.2 kHz", and "1.00 beats" is "1 beat". */
export const settled = (words: string) => words.replace(/(\.\d*?)0+(?!\d)/, "$1").replace(/\.(?!\d)/, "").replace(/^1 beats$/, "1 beat");

/** What pointing at one that a cable moves adds: "now 2.1 kHz", or "now 800 Hz to 2.1 kHz". */
export function nowWords(s: Pick<Setting, "says" | "notches">, swing: readonly [number, number]) {
  if (!s.says) return undefined;
  const says = (at: number) => settled(s.says!(at)), least = says(swing[0]), most = says(swing[1]);
  return !s.notches && most !== least ? `now ${least} to ${most}` : `now ${says(middle(swing, s.notches))}`;
}

/** What a screen reader is told of it. */
export const aloud = <T extends Setting>(s: T): T => (s.peaksUnsaid ? { ...s, peaks: undefined } : s);

/** Where it was left. What has it now is said beside this, so two things are left out: that it has automation, and that a ramp
 *  has turned that off. */
const leftReads = (s: Setting, m?: Named) => reads({ ...s, ...(s.movedBy === "automation" && { movedBy: undefined }), ...(m && m.does !== "curve" && !m.on && m.curved && { back: undefined }) });
const said = (does: Named["does"]) => (does === "ramp" ? "fade" : does);
/** In the middle of a sentence. */
const whose = ({ who, does }: Named) => (!who ? `a ${said(does)}` : who.shape === 0 ? `your ${said(does)}` : `${who.name}’s ${said(does)}`);
const first = (words: string) => words[0]!.toUpperCase() + words.slice(1);
/** What has it, in a line of its own: "Moss: to 2 kHz, 3 bars left", or "Moss’s player". The line never breaks between a number and its unit. */
export const moverLine = (m: Named) => (m.does === "curve" ? "Automation" : !m.on ? (m.curved ? "Automation off" : "Overridden") : m.does === "player" ? first(whose(m)) : `${m.who?.name ?? "Fade"}: to ${m.to?.replaceAll(" ", "\u00a0")}${m.left ? `, ${m.left}` : ""}`);
/** Who has a setting that a macro moves, while something else has it, for "Moved by …" under it. */
export const movedNow = (m: Named | undefined) => (!m?.on ? undefined : m.does === "curve" ? "automation" : !m.who ? "a fade" : m.who.shape === 0 ? "you" : m.who.name);
/** What has it, after where it was left. `left`: with how long it still takes, which is never read aloud, because it changes. */
const moves = (m: Named | undefined, left: boolean) => (!m ? "Something else is moving it."
  : m.does === "curve" ? "Automation is moving it."
  : m.on ? `${first(whose(m))} is moving it${m.to === undefined ? "" : ` to ${m.to}`}${left && m.left ? `, ${m.left}` : ""}.`
  : m.curved ? `Automation off since ${whose(m)}.` : `Overridden by ${whose(m)}.`);
/** What a person reads and hears of it while something else has it. Without `left` it says nothing that changes from one step to the next. */
export const heardReads = (s: Setting, m?: Named, left = false) => `Left at ${leftReads(s, m)}. ${moves(m, left)}`;
/** Of a knob that something is moving while a change waits, only what's moving it and until when: "Moss’s fade: to 90 %,
 *  3 bars left." What waits stands in Upcoming changes. */
export const untilLine = (s: Setting, m?: Named) => (m?.on && m.does !== "curve" && m.to !== undefined ? `${first(whose(m))}: to ${m.to.replaceAll(" ", "\u00a0")}${m.left ? `, ${m.left}` : ""}.` : heardReads(s, m, true));
/** The same beside the number that's heard, in a bubble: ", left at -8 dB, Moss: to -20 dB, 3 bars left". */
export const heardBeside = (s: Setting, m?: Named) => `, left at ${leftReads(s, m)}${!m ? "" : `, ${m.does !== "curve" && m.on ? moverLine(m) : moverLine(m).toLowerCase()}`}`;

const whom = (who: Person) => (who.shape === 0 ? "You" : who.name);
/** What it's going to be, beside what it is: "Moss: 0 dB at bar 20". The line never breaks between a number and its unit. */
export const comingLine = (c: Arriving) => `${whom(c.who)}: ${c.text.replaceAll(" ", "\u00a0")} ${c.when}`;
/** The same of a Mute that a change will press or let go: "Moss unmutes it at bar 20". */
export const mutingLine = (c: Arriving) => `${whom(c.who)} ${c.to ? "mute" : "unmute"}${c.who.shape === 0 ? "" : "s"} it ${c.when}`;
/** The same after a full stop, for a screen reader. */
export const comingAloud = (c: Arriving) => `${whom(c.who)} ${c.who.shape === 0 ? "change" : "changes"} it to ${c.text} ${c.when}.`;
/** Where that will be heard, with what other things add to it now. */
export const arrivesAt = (s: Pick<Setting, "value" | "live">, c: Coming) => clamp(c.to + ((s.live ?? s.value) - s.value));

const clamp = (v: number) => Math.max(0, Math.min(1, v));

/** `along`: which way a drag goes. `reach`: how many pixels from one end to the other, or the element it runs along. */
export function useDial(s: Setting, { along, reach }: { along: "up" | "right"; reach: number | "itself" | (() => Element) }) {
  const [typing, setTyping] = useState(false);
  const [turning, setTurning] = useState(false);
  const drag = useRef<{ at: number; value: number; from: number; long: number; begins: boolean; on: HTMLElement; pointer: number } | null>(null);
  const keying = useRef<number | null>(null); // the value before a key went down
  const last = useRef(s.value);
  last.current = s.value;
  const several = useContext(SeveralIn);
  /** Back to where it started. `last` is left alone, because this may be refused, and then a key mustn't step from there. */
  const putBack = () => {
    const turns = () => { s.onTurn(s.start!); s.onDone?.(s.start!); };
    several ? several.resetting(turns) : turns();
  };

  // When boxes change places, the browser takes the pointer from what was moved. The hand is still on it, so it's taken back.
  useLayoutEffect(() => {
    const d = drag.current;
    if (d?.on.isConnected && !d.on.hasPointerCapture(d.pointer)) try { d.on.setPointerCapture(d.pointer); } catch { letGo(); } // or it was let go meanwhile
  });

  const turn = (v: number) => {
    last.current = clamp(v);
    s.onTurn(last.current);
  };
  const finish = (from: number | null | undefined) => {
    if (from != null && last.current !== from) s.onDone?.(last.current);
  };
  const letGo = () => {
    const from = drag.current?.from;
    drag.current = null;
    setTurning(false);
    finish(from);
  };
  const keyUp = () => {
    const from = keying.current;
    keying.current = null;
    finish(from);
  };

  const props = {
    role: "slider",
    tabIndex: 0,
    "aria-label": s.name,
    "aria-valuemin": 0,
    "aria-valuemax": 100,
    "aria-valuenow": Math.round(s.value * 100),
    "aria-valuetext": reads(aloud(s)),
    "data-value": s.text, // what the bar at the bottom says of it
    "aria-disabled": s.disabled || undefined,
    "aria-orientation": along === "right" ? ("horizontal" as const) : ("vertical" as const),
    onPointerDown(e: PointerEvent<HTMLElement>) {
      if (s.disabled || e.button !== 0 || e.ctrlKey) return; // with Control it's a right-click on a Mac
      const box = (typeof reach === "function" ? reach() : e.currentTarget).getBoundingClientRect();
      const long = typeof reach === "number" ? reach : along === "right" ? box.width : box.height;
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = { at: along === "right" ? e.clientX : e.clientY, value: s.value, from: s.value, long, begins: true, on: e.currentTarget, pointer: e.pointerId };
      setTurning(true);
    },
    onPointerMove(e: PointerEvent<HTMLElement>) {
      const d = drag.current;
      if (!d) return;
      const at = along === "right" ? e.clientX : e.clientY;
      // Cmd is the fine turn, and with Shift too it wins.
      const moved = ((along === "right" ? at - d.at : d.at - at) / d.long) * (e.metaKey ? 0.1 : 1);
      d.at = at;
      // Only now, because it moves on while the button is down and the hand still.
      if (d.begins) d.value = d.from = s.at?.() ?? d.value;
      d.begins = false;
      d.value += moved; // kept unclamped, so the hand and the knob stay together past the ends
      turn(e.shiftKey && !e.metaKey && s.round ? s.round(clamp(d.value)) : d.value);
    },
    onPointerUp: letGo,
    onPointerCancel: letGo, // the Mac took the mouse away
    onLostPointerCapture: (e: PointerEvent<HTMLElement>) => { if (!e.currentTarget.hasPointerCapture(e.pointerId)) letGo(); },
    onDoubleClick() {
      if (!s.disabled && s.start !== undefined) putBack();
    },
    onKeyUp: keyUp,
    onBlur: keyUp,
    onKeyDown(e: KeyboardEvent<HTMLElement>) {
      keepsBack(e); // also one that's switched off
      if (s.disabled || (e.metaKey && !e.key.startsWith("Arrow")) || e.ctrlKey || e.altKey) return;
      const d = drag.current;
      if (e.key === "Escape" && d) {
        e.preventDefault(); // nothing round it takes it too
        drag.current = null;
        setTurning(false);
        if (!d.begins) turn(d.from); // nothing was turned yet, and what's stored can be far from what's heard
      } else if (e.key === "Enter" && s.onType) setTyping(true);
      else if ((e.key === "Delete" || e.key === "Backspace") && s.start !== undefined) {
        if (!e.repeat) putBack();
      }
      else {
        const from = keying.current === null ? s.at?.() ?? last.current : last.current;
        const notches = s.notches ?? s.steps, v = keyed(e.key, e.metaKey ? "fine" : e.shiftKey ? "round" : undefined, from, notches, s.round);
        if (v === undefined) return;
        // At its end a choice has nowhere to go. Asking for what's heard would take back a change that waits.
        if (!notches || v !== from || !STEPS.test(e.key)) {
          keying.current ??= from;
          turn(v);
        }
      }
      e.preventDefault();
      e.stopPropagation();
    },
  };
  return { props, typing, turning, startTyping: () => setTyping(true), stopTyping: () => setTyping(false) };
}

/** Cmd with Left or Right is Back and Forward in Chrome. On a control with a value it's a fine step, and never leaves it. */
export function keepsBack(e: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "altKey" | "preventDefault">) {
  if (e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) e.preventDefault();
}

/** The keys that move it from where it is. */
const STEPS = /^(Arrow|Page)/;

/** Where a key moves a value to, or undefined when it isn't one of a dial's keys. */
export function keyed(key: string, how: "round" | "fine" | undefined, value: number, notches?: number, round?: Round) {
  if (how === "round" && !notches && round && key.startsWith("Arrow")) return round(value, key === "ArrowUp" || key === "ArrowRight" ? 1 : -1);
  const step = how === "fine" ? 0.001 : 0.01;
  // Where `by` steps of this size from here are, or on a choice the next one that way.
  const on = (by: number) => (notches ? (Math.round(value * notches) + Math.sign(by)) / notches : value + by);
  const to = ({
    ArrowUp: on(step), ArrowRight: on(step), ArrowDown: on(-step), ArrowLeft: on(-step),
    PageUp: on(0.1), PageDown: on(-0.1), Home: 0, End: 1,
  } as Record<string, number | undefined>)[key];
  return to === undefined ? undefined : clamp(to);
}
