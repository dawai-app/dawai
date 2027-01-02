// "/" and "Search sounds": the browser, with the keyboard in its search field, or on its first row where there's none.
// Escape there takes it back. What's searched for stays while the browser is shut.
import { useCallback, useEffect, useRef, useState } from "react";
import type { Search } from "../browser/sounds.tsx";
import type { Sides } from "../layout.ts";

export function useSearch(setSide: (side: keyof Sides, open: boolean) => void) {
  const searched = useState<Search>({ text: "" });
  const [finding, find] = useState(0), cameFrom = useRef<HTMLElement>(null);
  const findSound = useCallback(() => {
    const at = document.activeElement as HTMLElement | null;
    if (!at?.closest(".sounds")) cameFrom.current = at;
    setSide("browser", true);
    find((n) => n + 1);
  }, []);
  useEffect(() => {
    if (!finding) return;
    const at = document.querySelector<HTMLElement>(".sounds input") ?? document.querySelector<HTMLElement>(".sounds .list [data-item]");
    at?.focus({ focusVisible: true } as FocusOptions);
    if (at instanceof HTMLInputElement) at.select();
  }, [finding]);
  const back = () => {
    const at = cameFrom.current;
    if (at?.isConnected && at !== document.body) at.focus({ focusVisible: true } as FocusOptions);
    else (document.activeElement as HTMLElement | null)?.blur();
  };
  return { searched, findSound, back };
}
