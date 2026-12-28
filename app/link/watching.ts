// Which devices are in sight, for dawai to say what they show and where cables have their settings. A control marks itself with
// the device's id, `data-watch`, when there's something to ask for. Nobody else has to know that it's there.

/** So many devices are asked for at most. */
const MOST = 64;
const OFTEN = 200; // milliseconds
/** Which come first when there are more: the open panel, then Pinned, then the mixer. Then all else, from the left. */
const FIRST = [".box-panel", ".pinned", ".mx, .strip"];

export interface Seen { device: string; rank: number; left: number; top: number }

/** The devices to ask for, the ones that matter most first and each once. */
export function wanted(seen: readonly Seen[]): string[] {
  const inOrder = [...seen].sort((a, b) => a.rank - b.rank || a.left - b.left || a.top - b.top);
  return [...new Set(inOrder.map((s) => s.device))].slice(0, MOST);
}

const rank = (e: Element) => { const i = FIRST.findIndex((s) => e.closest(s)); return i < 0 ? FIRST.length : i; };

/** Tells dawai which are in sight, and again when others are. Call what it gives when the window goes. */
export function watching(dawai: { watches(nodes: readonly string[]): void }): () => void {
  // In sight: on the screen, and not scrolled out of what holds it. The browser knows, and says when that changes.
  const inSight = new Map<Element, DOMRectReadOnly | undefined>();
  const sight = new IntersectionObserver((all) => { for (const { target, isIntersecting, boundingClientRect } of all) if (inSight.has(target)) inSight.set(target, isIntersecting ? boundingClientRect : undefined); });
  const look = () => {
    const now = new Set(document.querySelectorAll("[data-watch]"));
    for (const e of inSight.keys()) if (!now.has(e)) { sight.unobserve(e); inSight.delete(e); }
    for (const e of now) if (!inSight.has(e)) { inSight.set(e, undefined); sight.observe(e); }
    const seen: Seen[] = [];
    for (const [e, at] of inSight) if (at) seen.push({ device: e.getAttribute("data-watch")!, rank: rank(e), left: at.left, top: at.top });
    dawai.watches(document.hidden ? [] : wanted(seen));
  };
  const often = setInterval(look, OFTEN);
  return () => { clearInterval(often); sight.disconnect(); };
}
