// The About tab: the song's own text, for the person and every agent that comes to it. Plain text. It saves itself.
import { useEffect, useRef, useState } from "react";
import { Button, TextBox, Who } from "../look/index.ts";
import { AboutText, LONGEST, length } from "./about-text.ts";

const HINT = "What this song is going for, what was tried and dropped, what to leave alone, what comes next. Agents read this first.";
const count = (n: number) => `${n.toLocaleString("en-US")} character${n === 1 ? "" : "s"}`;

export function AboutPanel({ about }: { about: AboutText }) {
  const box = useRef<HTMLTextAreaElement>(null), { theirs, text } = about;
  // Another tab, and the box is gone without the keyboard ever leaving it.
  useEffect(() => () => about.leave(), [about]);
  const other = theirs && (theirs.by && theirs.by.shape !== 0 ? theirs.by : undefined);
  const left = LONGEST - length(text);
  // Read out when it gets too long and when it fits again, not at every key.
  const over = left < 0, was = useRef(over), [aloud, say] = useState("");
  useEffect(() => {
    if (was.current === over) return;
    was.current = over;
    say(over ? "Too long. Not saved until it’s shorter." : "It fits now.");
  }, [over]);
  /** The button goes, so the keyboard goes to the box. */
  const choose = (does: () => void) => () => { box.current?.focus(); does(); };
  return (<>
    <h2 id="about-title">About this song</h2>
    {theirs && (
      <div className="theirs" role="group" aria-label="It was changed while you were typing">
        <p role="alert">{other ? <><Who who={other} /> changed this while you were typing.</> : "This was changed in another window while you were typing."} Yours isn’t saved yet.</p>
        <p className="dim">{other ? `${other.name}’s text:` : "The other text:"}</p>
        <blockquote tabIndex={0} aria-label={other ? `${other.name}’s text` : "The other text"}>{theirs.text || <span className="dim">Nothing. It was taken away.</span>}</blockquote>
        <span className="buttons"><Button onPress={choose(() => about.keepMine())}>Keep mine</Button><Button onPress={choose(() => about.dropMine())}>Drop mine</Button></span>
      </div>
    )}
    <TextBox ref={box} label="About this song" value={text} placeholder={HINT}
      problem={left < 0 ? `${count(-left)} too long. Not saved until it’s shorter.` : undefined}
      aloud={aloud}
      note={left >= 0 && left <= 200 ? `${count(left)} left` : undefined}
      onChange={(to) => about.type(to)} onFocus={() => about.focus()} onBlur={() => about.leave()}
      onEscape={() => document.querySelector<HTMLElement>('.side [role="tab"][aria-selected="true"]')?.focus()} />
  </>);
}
