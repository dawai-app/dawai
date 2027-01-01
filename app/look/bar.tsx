// The bar at the bottom: one line about what the pointer is on or the keyboard has reached. It's written straight to the
// page, never through React, so a value can move in it on every frame. Screen readers pass it by: each control says its own.
import { useEffect, useRef } from "react";
import { about, NOTHING } from "./about.ts";
import { onFrame } from "./clock.ts";
import { Button } from "./controls/basic.tsx";
import { useSeveral } from "./several.ts";

export function AboutBar() {
  const bar = useRef<HTMLElement>(null), { store, keys } = useSeveral(), many = keys.length > 1 ? store!.about(keys) : undefined;
  useEffect(() => {
    // Held here: what has the keyboard can lose it while the bar is being taken off the page.
    const footer = bar.current!, [name, value, hint] = [...footer.querySelector("p")!.children] as HTMLElement[];
    let at: Element | undefined, stop: (() => void) | undefined;
    const write = () => {
      const says = at?.isConnected && at.checkVisibility() ? about(at) : NOTHING;
      // While several are selected the bar says how many, until it's about something that isn't one of them.
      footer.toggleAttribute("data-other", !!says.name && !at!.closest("[data-selected], .about-bar"));
      value!.toggleAttribute("data-gives", !!says.gives);
      for (const [e, words] of [[name!, says.name], [value!, says.value], [hint!, says.hint]] as const) if (e.textContent !== words) e.textContent = words;
    };
    // While it's about something, it follows along by the shared clock, which rests when nothing happens (#2237).
    const show = (to: Element | undefined) => {
      stop?.();
      at = to;
      write(); // at once, not at the next step
      stop = at && onFrame(write);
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
      stop?.();
      removeEventListener("pointerover", over, true);
      removeEventListener("pointerout", out, true);
      removeEventListener("focusin", reached, true);
      removeEventListener("focusout", left, true);
    };
  }, []);
  return (
    <footer ref={bar} className="about-bar">
      {many && (
        <div className="several" role="group" aria-label="Selected">
          <b>{keys.length} {many.what} selected</b>
          {many.also?.map((a) => <Button key={a.name} small cannot={a.cannot} onPress={a.onPress}>{a.name}</Button>)}
          {many.remove && <Button small onPress={many.remove}>Remove</Button>}
          <Button small onPress={store!.clear}>Deselect</Button>
        </div>
      )}
      <p aria-hidden><b /><span /><i /></p>
    </footer>
  );
}
