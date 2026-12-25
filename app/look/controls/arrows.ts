// Arrow keys inside a group, with one Tab stop for the whole group.
import { useEffect, useRef, type FocusEvent, type KeyboardEvent } from "react";

const ITEMS = "[data-item]:not(:disabled)";

/** Spread what it returns on the group, and put `data-item` on each thing in it. `columns` makes it a grid.
 *  In a list, right and left go to an item's own buttons and back. */
export function useArrows<T extends HTMLElement>(kind: "row" | "list" | { columns: number }) {
  const ref = useRef<T>(null);
  // Not those of a group inside this one, such as a list in a panel that opens from it.
  const items = () => [...(ref.current?.querySelectorAll<HTMLElement>(ITEMS) ?? [])].filter((e) => e.closest("[data-arrows]") === ref.current && !e.closest("[inert]"));

  const used = useRef<{ item: HTMLElement; at: number } | null>(null); // the item with focus in it

  const stopAt = (stop: HTMLElement | undefined) => items().forEach((e) => {
    e.tabIndex = e === stop ? 0 : -1;
    if (kind === "list") buttons(e).forEach((b) => (b.tabIndex = e.tabIndex));
  });

  // Exactly one item can be reached with Tab: the one with focus, else the chosen one, else the one used last, else the first.
  useEffect(() => {
    const all = items(), was = used.current;
    // What had focus is gone, such as an Undo that was pressed: stay in the group, at the same place.
    if (was && document.activeElement === document.body) (was.item.isConnected ? was.item : all[Math.min(was.at, all.length - 1)])?.focus();
    const inside = (e: HTMLElement) => e.contains(document.activeElement);
    const stop = all.find(inside) ?? all.find((e) => e.dataset.chosen === "true") ?? all.find((e) => e.tabIndex === 0) ?? all[0];
    stopAt(stop);
  });

  const go = (to: HTMLElement | undefined) => {
    to?.focus();
    return !!to;
  };

  // However focus got here, by key or by mouse, this is now the group's place.
  function onFocus(e: FocusEvent) {
    const all = items(), at = all.findIndex((x) => x.contains(e.target));
    if (at < 0) return;
    used.current = { item: all[at]!, at };
    stopAt(all[at]);
  }
  function onBlur(e: FocusEvent) {
    if (!ref.current?.contains(e.relatedTarget)) used.current = null;
  }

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
      const to = { ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + n, ArrowUp: i - n, Home: i - (i % n), End: Math.min(i - (i % n) + n, all.length) - 1 }[e.key];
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
  return { ref, onKeyDown, onFocus, onBlur, "data-arrows": typeof kind === "object" ? "grid" : kind };
}

const buttons = (e: HTMLElement) => [...e.querySelectorAll<HTMLElement>("button:not(:disabled)")];
