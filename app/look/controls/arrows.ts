// Arrow keys inside a group, with one Tab stop for the whole group.
import { useEffect, useRef, type KeyboardEvent } from "react";

const ITEMS = "[data-item]:not(:disabled)";

/** Put `props` on the group and `data-item` on each thing in it. `columns` makes it a grid.
 *  In a list, right and left go to an item's own buttons and back. */
export function useArrows<T extends HTMLElement>(kind: "row" | "list" | { columns: number }) {
  const ref = useRef<T>(null);
  const items = () => [...(ref.current?.querySelectorAll<HTMLElement>(ITEMS) ?? [])];

  // Exactly one item can be reached with Tab: the one used last, else the chosen one, else the first.
  useEffect(() => {
    const all = items();
    const inside = (e: HTMLElement) => e.contains(document.activeElement);
    const stop = all.find(inside) ?? all.find((e) => e.dataset.chosen === "true") ?? all.find((e) => e.tabIndex === 0) ?? all[0];
    all.forEach((e) => (e.tabIndex = e === stop ? 0 : -1));
    if (kind === "list") all.forEach((e) => buttons(e).forEach((b) => (b.tabIndex = e === stop ? 0 : -1)));
  });

  const go = (to: HTMLElement | undefined) => {
    if (!to) return false;
    items().forEach((e) => {
      e.tabIndex = e === to || e.contains(to) ? 0 : -1;
      if (kind === "list") buttons(e).forEach((b) => (b.tabIndex = e.tabIndex));
    });
    to.focus();
    return true;
  };

  function onKeyDown(e: KeyboardEvent) {
    const target = e.target as HTMLElement;
    if (e.metaKey || e.ctrlKey || e.altKey || target.matches("input, textarea, select, [role=slider]")) return;
    const all = items(), i = all.findIndex((x) => x.contains(target));
    if (i < 0) return;
    let done = false;
    if (kind === "list" && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
      const own = [all[i]!, ...buttons(all[i]!)];
      done = go(own[own.indexOf(target) + (e.key === "ArrowRight" ? 1 : -1)]);
    } else if (typeof kind === "object") {
      const n = kind.columns;
      const to = { ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + n, ArrowUp: i - n, Home: i - (i % n), End: i - (i % n) + n - 1 }[e.key];
      const wraps = (e.key === "ArrowRight" && i % n === n - 1) || (e.key === "ArrowLeft" && i % n === 0);
      if (to !== undefined && !wraps) done = go(all[to]);
    } else {
      const to = kind === "row"
        ? { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: all.length - 1 }[e.key]
        : { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key];
      if (to !== undefined) done = go(all[to]);
    }
    if (done) e.preventDefault();
  }
  return { ref, onKeyDown };
}

const buttons = (e: HTMLElement) => [...e.querySelectorAll<HTMLElement>("button:not(:disabled)")];
