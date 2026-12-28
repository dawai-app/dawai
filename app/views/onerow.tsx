// A row of buttons that stays one row. What doesn't fit, the last ones first, is in the menu of "More…" at its end, under the
// same words. The buttons themselves stay where they are, out of sight, and the menu presses them: so what one opens still
// opens, and stays open when the window changes size.
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Actions } from "../look/index.ts";

interface Over { name: string; disabled: boolean; cannot?: string }

const buttonOf = (e: Element) => (e.matches("button") ? e : e.querySelector("button")) as HTMLButtonElement | null;

/** `end` is always shown, after "More…". */
export function OneRow({ children, end }: { children: ReactNode; end: ReactNode }) {
  const row = useRef<HTMLDivElement>(null), [over, set] = useState<Over[]>([]);
  const fit = () => {
    // A menu's own panel is beside its button, and takes no room.
    const box = row.current!, all = ([...box.children] as HTMLElement[]).filter((e) => !e.matches("[popover]")), more = all.findIndex((e) => e.classList.contains("more"));
    const items = all.slice(0, more), rest = all.slice(more + 1), gap = parseFloat(getComputedStyle(box).columnGap) || 0;
    const wide = (e: Element) => e.getBoundingClientRect().width;
    const sum = (list: Element[]) => list.reduce((s, e) => s + wide(e) + gap, 0);
    // The empty space before the end takes nothing but its gap.
    const room = box.clientWidth - sum(rest.filter((e) => !e.classList.contains("gap"))) - rest.filter((e) => e.classList.contains("gap")).length * gap + gap;
    // A part that failed says so where it can be seen.
    const may = items.filter((e) => !e.classList.contains("broken")), over = new Set<Element>();
    let used = sum(items);
    if (used > room) {
      used += wide(all[more]!) + gap;
      for (let i = may.length - 1; i >= 0 && used > room; i--) { over.add(may[i]!); used -= wide(may[i]!) + gap; }
    }
    items.forEach((e) => e.toggleAttribute("data-over", over.has(e)));
    all[more]!.classList.toggle("there", over.size > 0);
    box.style.setProperty("--more", `${sum(items.filter((e) => !over.has(e)))}px`);
    const now = may.filter((e) => over.has(e)).flatMap((e): Over[] => {
      const b = buttonOf(e);
      // Why it can't be used is in what it says on pointing.
      const why = b && (b.dataset.hint ?? b.title); // `title`: what isn't one of look's buttons
      return b ? [{ name: (b.getAttribute("aria-label") ?? b.textContent!).replace(/ ▾$/, ""), disabled: b.disabled, ...((b.disabled || b.dataset.cannot !== undefined) && why && { cannot: why }) }] : [];
    });
    set((was) => (JSON.stringify(was) === JSON.stringify(now) ? was : now));
  };
  const latest = useRef(fit);
  latest.current = fit;
  useLayoutEffect(() => latest.current());
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => latest.current());
    watch.observe(row.current!);
    // A button can change its words by itself, as the Grid's does while it follows the zoom.
    const words = new MutationObserver(() => latest.current());
    words.observe(row.current!, { subtree: true, childList: true, characterData: true, attributeFilter: ["disabled"] });
    void document.fonts.ready.then(() => row.current && latest.current());
    return () => { watch.disconnect(); words.disconnect(); };
  }, []);
  const press = (i: number) => {
    const all = row.current!.querySelectorAll(":scope > [data-over]"), e = all[i];
    // After the menu has closed, or it would take what the button opens with it.
    if (e) setTimeout(() => buttonOf(e)?.click());
  };
  return (
    <div ref={row} className="tools one-row">
      {children}
      <span className="more"><Actions small button="More…" label="More tools" items={over.map((o, i) => ({ ...o, onPress: () => press(i) }))} /></span>
      {end}
    </div>
  );
}
