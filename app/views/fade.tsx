// "Fade to…" from a knob, level or pan: the small panel beside it.
import { useEffect, useRef, useState } from "react";
import { Button, Field, Heading, PanelUnder } from "../look/index.ts";
import type { Act, MoveTarget, NotRamped, Song } from "./model.ts";

/** A setting that "Fade to…" was chosen for. `on` and `at`: its control, and where that was. `n`: each time counts. */
export interface AskFade { target: MoveTarget; on?: HTMLElement; at: { left: number; top: number; width: number; height: number }; n: number }

export function FadeBox({ asked, song, act, onClose }: { asked: AskFade; song: Song; act: Act; onClose: () => void }) {
  const { target } = asked, is = act.rampOf?.(target);
  // A macro is offered 90 %. Anything else is where it is now: going on to 90 % could be far louder than meant.
  const [to, setTo] = useState(() => ("box" in target && target.setting === "value" && [...song.macros, ...(song.racks ?? []).flatMap((r) => r.knobs)].some((m) => m.id === target.box) ? "90" : !is ? "" : is.percent ? is.text.replace(/\s*%$/, "") : is.text));
  const [over, setOver] = useState("4");
  // A refusal stays until something is typed.
  const [no, refuse] = useState<Exclude<NotRamped, void>>(), edits = useRef(0);
  const [anchor, anchored] = useState<HTMLSpanElement | null>(null), box = useRef<HTMLDivElement>(null);
  const close = () => {
    const had = document.activeElement === document.body || !!box.current?.contains(document.activeElement);
    onClose();
    if (had && asked.on?.isConnected) asked.on.focus();
  };
  useEffect(() => { if (!is) onClose(); }, [!is]); // what it was about is gone
  useEffect(() => { if (anchor) box.current?.querySelector("input")?.select(); }, [anchor]); // "To"
  const start = () => {
    const at = edits.current;
    void Promise.resolve(act.ramp?.(is!.id, to, over)).then((no) => {
      if (at !== edits.current) return;
      if (no) refuse(no);
      else close();
    });
  };
  const change = (set: (words: string) => void) => (words: string) => { edits.current++; refuse(undefined); set(words); };
  if (!is) return null;
  return (
    <>
      <span ref={anchored} className="fade-at" style={asked.at} />
      {anchor && <PanelUnder under={anchor} label={`Fade ${is.name}`} onClose={close}>
        <div ref={box} className="fade">
          <Heading>Fade {is.name}</Heading>
          <div aria-live="polite"><Field label="To" unit={is.percent ? "%" : undefined} value={to} problem={no?.field === "to" ? no.refused : undefined} onChange={change(setTo)} onEnter={start} /></div>
          <div aria-live="polite"><Field label="Over" unit="bars" value={over} problem={no?.field === "over" ? no.refused : undefined} onChange={change(setOver)} onEnter={start} /></div>
          <Button onPress={start}>Start on next bar</Button>
        </div>
      </PanelUnder>}
    </>
  );
}
