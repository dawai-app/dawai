// The keyboard's place while trouble switches parts of the window off.
import { useLayoutEffect, useMemo, useRef } from "react";
import type { Trouble } from "../model.ts";

export function useKeptFocus(trouble?: Trouble) {
  // Switching a part off takes the keyboard out of it, and so does a button of the top bar going away. It goes back when the
  // part or the button does, unless it's been used elsewhere. A button comes back as a new one, so it's found by its words.
  const wasAt = useRef<() => HTMLElement | null | undefined>(undefined);
  // Read while drawing: by the time the page has changed, a button that went has lost the keyboard.
  const onButton = useMemo(() => (trouble ? document.activeElement?.closest<HTMLElement>(".topbar button") : null), [!!trouble]);
  useLayoutEffect(() => {
    const at = document.activeElement as HTMLElement | null;
    if (trouble) {
      if (at?.closest("[inert]")) wasAt.current = () => at;
      else if (onButton && (!onButton.isConnected || onButton.matches(":disabled"))) { // Play stays, and is disabled
        const words = onButton.textContent;
        wasAt.current = () => (onButton.isConnected ? onButton : [...document.querySelectorAll<HTMLElement>(".topbar button")].find((b) => b.textContent === words));
      }
      return;
    }
    const back = wasAt.current?.();
    wasAt.current = undefined;
    if (back?.isConnected && at === document.body) back.focus({ focusVisible: true } as FocusOptions);
  }, [trouble]);
}
