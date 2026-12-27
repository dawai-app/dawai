// To the start, back and on, without dragging along the timeline: the three buttons beside Play. Their keys are in window/keys.ts.
import { useRef, useState } from "react";
import { Button, off as switchedOff } from "../look/index.ts";
import { notYet, type Act, type Now, type Song, type Trouble } from "./model.ts";
import { back, first, named, on, said } from "./stops.ts";
import type { Timeline } from "./timeline.ts";

export type Way = "start" | "back" | "on";

const SOON = 500; // milliseconds in which the next press counts from the place just asked for, drawn yet or not

export function useGoto(song: Song, now: Now, act: Act, line: Timeline) {
  const asked = useRef({ to: 0, when: -SOON }), [spoken, say] = useState({ text: "", n: 0 });
  const go = (way: Way) => {
    if (notYet(act, "seek")) return;
    const beat = performance.now() - asked.current.when < SOON ? asked.current.to : now.beat();
    const to = way === "start" ? first(song) : way === "back" ? back(song, beat, now.playing) : on(song, beat);
    if (!to) return;
    asked.current = { to: to.at, when: performance.now() };
    act.seek(to.at);
    line.reveal(to.at);
    say((was) => ({ text: said(to), n: was.n + 1 }));
  };
  return { go, spoken };
}

export type Goto = ReturnType<typeof useGoto>;

// Thin lines: a filled triangle is an agent here.
const Arrow = ({ d }: { d: string }) => <svg viewBox="0 0 12 12" aria-hidden><path d={d} /></svg>;

export function GotoButtons({ song, now, act, trouble, goto: { go, spoken } }: { song: Song; now: Now; act: Act; trouble?: Trouble; goto: Goto }) {
  const beat = now.beat(), no = notYet(act, "seek"), off = !!trouble, next = on(song, beat);
  const nowhere = next ? undefined : song.sections.length ? "There’s no section after this one." : "There’s nothing more after this.";
  return (
    <span className="goto" role="group" aria-label="Place in the song" {...switchedOff(off)}>
      <span className="goto-start"><Button small label="Start of the song" title="Back to the start (Shift ,)" cannot={no} onPress={() => go("start")}><Arrow d="M2.5 2v8M9.5 2l-4 4 4 4" /></Button></span>
      <span className="goto-back"><Button small label="Back" title={`Back to ${named(back(song, beat, now.playing))} (,)`} cannot={no} onPress={() => go("back")}><Arrow d="M8 2l-4 4 4 4" /></Button></span>
      <span className="goto-on"><Button small label="On" title={next && `On to ${named(next)} (.)`} cannot={no ?? nowhere} onPress={() => go("on")}><Arrow d="M4 2l4 4-4 4" /></Button></span>
      <span className="unseen" role="status"><span key={spoken.n}>{spoken.text}</span></span>
    </span>
  );
}
