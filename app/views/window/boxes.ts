// What opens beside the bottom of the window or under Capture: the box for Capture, the one for "Change" after "Put in
// the song", and "Fade to…".
import { useEffect, useRef, useState } from "react";
import type { AskFade } from "../fade.tsx";
import type { KeepAsked } from "../keep.tsx";
import type { Trouble } from "../model.ts";
import type { Put } from "../picked.ts";

export function useBoxes(trouble?: Trouble) {
  // The box under "Keep what I'm hearing". The keyboard goes to that button first, so it's there once the box is closed.
  const [keepBox, setKeepBox] = useState<KeepAsked>(), keepAt = useRef<HTMLSpanElement>(null), boxes = useRef(0);
  const openKeep = (asked?: Omit<KeepAsked, "n">) => {
    if (asked) keepAt.current?.querySelector("button")!.focus();
    setKeepBox(asked && { ...asked, n: ++boxes.current });
  };
  // The box beside a notice has no button of its own to give the keyboard back to, so it goes to Keep's. Not if it's gone
  // elsewhere, as by a click there.
  const closeBeside = () => {
    const at = document.activeElement;
    if (at === document.body || at?.closest("[popover]")) keepAt.current?.querySelector("button")!.focus();
    openKeep();
  };
  // The form under "Change" after "Put in the song". It takes that notice's place, at the bottom, and so does the box
  // above from a notice.
  const [putBox, setPutBox] = useState<Put & { n: number }>(), putAt = useRef<HTMLSpanElement>(null);
  const [fading, setFading] = useState<AskFade>(), fades = useRef(0);
  const openFade = (asked: Omit<AskFade, "n">) => setFading({ ...asked, n: ++fades.current });
  const openPut = (put: Put) => setPutBox({ ...put, n: ++boxes.current });
  useEffect(() => { if (trouble) { setKeepBox(undefined); setPutBox(undefined); setFading(undefined); } }, [trouble]); // nothing can be changed, and Keep's button is gone
  return { keepBox, keepAt, openKeep, closeBeside, putBox, setPutBox, putAt, openPut, fading, setFading, openFade };
}
