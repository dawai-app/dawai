// The bar at the bottom: one line about what the pointer is on or the keyboard has reached. It's written straight to the
// page, never through React, so a value can move in it on every frame. Screen readers pass it by: each control says its own.
import { useEffect, useRef } from "react";
import { about, NOTHING } from "./about.ts";

export function AboutBar() {
  const bar = useRef<HTMLElement>(null);
  useEffect(() => {
    const [name, value, hint] = [...bar.current!.querySelector("p")!.children] as HTMLElement[];
    let at: Element | undefined, frame = 0;
    const write = () => {
      const says = at?.isConnected && at.checkVisibility() ? about(at) : NOTHING;
      for (const [e, words] of [[name!, says.name], [value!, says.value], [hint!, says.hint]] as const) if (e.textContent !== words) e.textContent = words;
    };
    const follow = () => {
      write();
      if (at) frame = requestAnimationFrame(follow);
    };
    const show = (to: Element | undefined) => {
      cancelAnimationFrame(frame);
      at = to;
      follow();
    };
    const over = (e: PointerEvent) => show(e.target as Element);
    const out = (e: PointerEvent) => { if (!e.relatedTarget) show(undefined); }; // the pointer left the window
    const reached = (e: FocusEvent) => { if ((e.target as Element).matches(":focus-visible")) show(e.target as Element); };
    const left = (e: FocusEvent) => { if (e.target === at) show(undefined); };
    // In the capture phase, so that nothing on the way can keep it from the bar.
    addEventListener("pointerover", over, true);
    addEventListener("pointerout", out, true);
    addEventListener("focusin", reached, true);
    addEventListener("focusout", left, true);
    return () => {
      cancelAnimationFrame(frame);
      removeEventListener("pointerover", over, true);
      removeEventListener("pointerout", out, true);
      removeEventListener("focusin", reached, true);
      removeEventListener("focusout", left, true);
    };
  }, []);
  return <footer ref={bar} className="about-bar" aria-hidden><p><b /><span /><i /></p></footer>;
}
