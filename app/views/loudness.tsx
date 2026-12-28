// How loud it all is: the button that stands with Master in all its places, and the panel it opens. The panel holds what
// there is to do about it: the whole song's number and the aim, export, and measurements.
import { createContext, useContext, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { Button, hinted, useFrame } from "../look/index.ts";
import type { Now } from "./model.ts";
import "./loudness.css";

const PANEL = "loudness-panel", EDGE = 8, GAP = 6;
const FIRST = "select, button:not(:disabled), input";

/** The button that was pressed, for the panel to stand by. */
export const PressedLoudness = createContext<(button: HTMLElement) => void>(() => {});

/** "−9.4 LUFS": the last 3 seconds, moving while the song plays, and "–" while that isn't known. It's never read aloud as it
 *  changes. */
export function LoudnessButton({ now }: { now: Now }) {
  const pressed = useContext(PressedLoudness), number = useRef<HTMLElement>(null);
  const write = () => {
    const is = now.loudness?.(), text = is === undefined ? "–" : is.toFixed(1).replace(/^-(?=0\.0$)/, "").replace("-", "−");
    if (number.current && number.current.textContent !== text) number.current.textContent = text;
  };
  useLayoutEffect(write);
  useFrame(write);
  return (
    <button type="button" className="button small quiet lufs" popoverTarget={PANEL} aria-haspopup="dialog" {...hinted("Loudness: target, export and measurements.")} onClick={(e) => pressed(e.currentTarget)}>
      <b ref={number} /> <span className="dim">LUFS</span>
    </button>
  );
}

/** Opens the panel by `from`, as a press on a button there would. */
export function openLoudness(panel: HTMLElement, from: HTMLElement) {
  (panel.showPopover as (o: { source: HTMLElement }) => void).call(panel, { source: from });
}

/** Beside what opened it, and as tall as there's room for: from the low half of the window it grows upward. */
function place(panel: HTMLElement, from: HTMLElement) {
  const r = from.getBoundingClientRect(), w = panel.offsetWidth, wide = document.documentElement.clientWidth, low = r.top > innerHeight / 2;
  const beside = r.right + GAP + w <= wide - EDGE ? r.right + GAP : r.left - GAP - w;
  const left = Math.max(EDGE, Math.min(beside, wide - w - EDGE)); // in the window, also when the button is scrolled out of it
  const at = Math.max(EDGE, low ? innerHeight - r.bottom : r.top);
  Object.assign(panel.style, { left: `${left}px`, top: low ? "auto" : `${at}px`, bottom: low ? `${at}px` : "auto", maxHeight: `${innerHeight - at - EDGE}px` });
}

/** It's in the page all the time, so that the buttons can open it, and draws what's in it only while it's open. `from`: what
 *  opened it. `to`: what to give the keyboard when it opens, if that's in it. */
export function LoudnessPanel({ at, from, to, children }: { at: RefObject<HTMLDivElement | null>; from: RefObject<HTMLElement | undefined>; to: RefObject<string | undefined>; children: () => ReactNode }) {
  const [open, setOpen] = useState(false);
  useLayoutEffect(() => {
    if (!open) return;
    const panel = at.current!, stand = () => { if (from.current?.isConnected) place(panel, from.current); };
    stand();
    addEventListener("resize", stand);
    const found = to.current ? panel.querySelector<HTMLElement>(to.current) : null;
    to.current = undefined;
    (found ?? panel.querySelector<HTMLElement>(FIRST))?.focus({ preventScroll: !found });
    found?.scrollIntoView({ block: "nearest" });
    return () => removeEventListener("resize", stand);
  }, [open]);
  return (
    <div ref={at} id={PANEL} className="popover loudness-panel" popover="auto" role="dialog" aria-label="Loudness"
      onToggle={(e) => {
        if (e.target !== e.currentTarget) return;
        setOpen(e.newState === "open");
        // The browser gives the keyboard back only if it's still in the panel: a button that was switched off has lost it.
        if (e.newState === "closed" && document.activeElement === document.body) from.current?.focus();
      }}>
      {open && children()}
    </div>
  );
}

/** What the panel says while Master is marked. "Clear" takes the mark here and on Master's level. */
export function ClippedNote({ onSeen }: { onSeen?: () => void }) {
  return (<div className="over-said">
    <p>Master has been over 0 dB, so the loudest moments may crackle. Turn down Master, or the loudest tracks, in Clips.</p>
    <span><Button onPress={() => {
      document.querySelector<HTMLElement>(".loudness-panel select")?.focus(); // the button goes, so the keyboard goes on
      onSeen?.();
    }}>Clear</Button></span>
  </div>);
}
