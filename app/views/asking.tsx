// Picking on the screen, whatever is being picked: a dashed cable runs from the source to the pointer or to where the
// keyboard is, what can be picked is outlined, the rest of the window goes dim and is out of Tab's way, and the bar at
// the bottom says what to do. What can be picked, and the words, come from whoever asks. See connecting.tsx.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, cablePath, cableRoute, type Point } from "../look/index.ts";
import { NAMES } from "./picktrack.ts";
import "./asking.css";

/** What something on the screen is while picking: `to`, what's outlined, if it can be picked, and `say`, what a click does
 *  or why it can't. */
export interface Spot { to?: Element; say: string }
export interface Asking {
  key: string; // another picking
  from: () => Element | null | undefined; // the source, which has a solid edge and where the cable starts
  up?: boolean; // the cable leaves from the top of the source, not the bottom
  cable?: "sound" | "track"; // it's sound that goes: the cable leaves from the source's right side. A track: from its left
  words: string; // what to do
  more?: string; // and how to pick several
  done?: boolean; // something was picked, and it stays on
  refused?: string;
  at: (on: Element) => Spot | undefined;
  tracks?: boolean | "all"; // the track names stay, to get to another track. "all": the mixer's too
  keys: boolean; // it was started by keyboard, so the keyboard goes to the first thing that can be picked
  first?: string; // which that is, if not the first one in the view
  onStop: () => void;
}

/** Everything that could ever be picked. Each is asked about. */
const CANDIDATES = ".knob, .node > [data-item], .graph-end > header > [data-item], .tempo > .button, .add-macro button, .track-name, .mx-name, .mx-to";
/** What stays bright and can be pressed, beside what can be picked: the ways to get somewhere else, and what's on top. */
const STAYS = ".about-bar, .pick-cable, .notices, [popover], dialog, [role=menu], .topbar [role=tablist], .rack-fold, .box-panel .back";
const PRESSABLE = "button, input, select, textarea, a[href], summary, [tabindex], [role=slider]";

/** Marks the window. Only what was marked here is taken back. */
function mark(asking: Asking) {
  const root = document.querySelector(".frame") ?? document.body;
  unmark();
  for (const e of root.querySelectorAll(CANDIDATES)) asking.at(e)?.to?.setAttribute("data-can", "");
  asking.from()?.setAttribute("data-source", "");
  // While a track is picked, a name that can't be is dim like the rest, and can still be pointed at, which says why.
  // Otherwise the names stay bright, to get to another track. The source stays bright too, but it isn't picked, so Tab passes it.
  const pressed = `[data-can], ${STAYS}${asking.tracks === "all" ? `, :is(${NAMES}):not(.add)` : asking.tracks ? ", .track-name" : ""}`;
  const stays = `${asking.tracks === "all" ? `[data-can], ${STAYS}` : pressed}, [data-source]`;
  const dim = (e: Element) => {
    for (const child of e.children) {
      if (child.matches(stays) || child.matches("style, script")) continue;
      // What's drawn without a box of its own can't be dimmed: its parts are.
      if (child.querySelector(stays) || getComputedStyle(child).display === "contents") dim(child);
      else child.setAttribute("data-dim", "");
    }
  };
  dim(root);
  for (const e of root.querySelectorAll<HTMLElement>(PRESSABLE)) {
    // "/" still goes to the search field, and one that's being typed in keeps the keyboard.
    // Something picked as a whole, such as the level, has only its name to press.
    const beside = !!e.closest("[data-whole][data-can]") && !e.matches("[data-item]");
    if ((!beside && e.closest(pressed)) || e.querySelector(pressed) || e.inert || e.matches("input[type=search]") || (e === document.activeElement && e.matches("input, textarea"))) continue;
    e.inert = true;
    e.setAttribute("data-shut", "");
  }
}
function unmark() {
  document.querySelector("[data-pointing]")?.removeAttribute("data-pointing");
  for (const is of ["data-can", "data-source", "data-dim"]) document.querySelectorAll(`[${is}]`).forEach((e) => e.removeAttribute(is));
  document.querySelectorAll<HTMLElement>("[data-shut]").forEach((e) => { e.inert = false; e.removeAttribute("data-shut"); });
}

/** What can be picked that the keyboard can stand on, as they come on the screen. */
const reachable = () => [...document.querySelectorAll<HTMLElement>("[data-can]")].flatMap((e) => (e.matches(PRESSABLE) ? [e] : [e.querySelector<HTMLElement>("[role=slider], [data-item], button")].flatMap((x) => (x && !x.inert ? [x] : []))));

/** A cable that leaves to the left and comes in from the right. */
const leftward = (a: { x: number; y: number }, b: { x: number; y: number }) => { const by = Math.max(14, Math.abs(b.x - a.x) / 2); return `M${a.x} ${a.y}C${a.x - by} ${a.y} ${b.x + by} ${b.y} ${b.x} ${b.y}`; };
/** A cable to something left of its source goes over the devices and their names, as a finished one does. Nothing outside a
 *  graph. */
function over(source: Element, a: Point, b: Point): string | undefined {
  const graph = source.closest(".patch .inner");
  if (!graph || b.x >= source.getBoundingClientRect().left) return undefined;
  // Over a device that can be picked, it comes in at its left side, as a cable to it will.
  const target = [...graph.querySelectorAll(".node[data-can]")].map((e) => e.getBoundingClientRect()).find((r) => b.x > r.left && b.x < r.right && b.y > r.top && b.y < r.bottom);
  if (target && !graph.querySelector(".knob[data-can]:hover")) b = { x: target.left, y: target.top + 14 };
  const tops = [...graph.querySelectorAll(".node, .rack, .notes-ground")].flatMap((e) => { const r = e.getBoundingClientRect(); return r.right > b.x && r.left < a.x ? [r.top - (e.matches(".notes-ground") ? 4 : 8)] : []; });
  const top = Math.min(b.y - 8, a.y - 8, ...tops), aside = 12;
  return cableRoute([a, { x: a.x + aside, y: a.y }, { x: a.x + aside, y: top }, { x: b.x - aside, y: top }, { x: b.x - aside, y: b.y }, b]);
}
/** The bar while picking, and the cable. */
export function AskBar({ asking }: { asking: Asking }) {
  const [on, set] = useState<Element>(), latest = useRef(asking), went = useRef<string>(undefined), jumping = useRef(false), line = useRef<SVGPathElement>(null), nogo = useRef<SVGRectElement>(null);
  latest.current = asking;
  // After every draw, and when the page changes by itself.
  useLayoutEffect(() => {
    mark(latest.current);
    if (went.current === asking.key || !asking.keys) return;
    const all = reachable(), first = (asking.first ? document.querySelector<HTMLElement>(asking.first) : all.find((e) => e.closest(".view"))) ?? all[0];
    if (!first) return;
    went.current = asking.key;
    // The bar still says what to do, also when the first place wasn't there at once.
    jumping.current = true;
    first.focus({ focusVisible: true } as FocusOptions);
    jumping.current = false;
  });
  useLayoutEffect(() => set(undefined), [asking.refused, asking.key]);
  useEffect(() => {
    const changed = new MutationObserver((all) => { if (all.some((m) => [...m.addedNodes, ...m.removedNodes].some((n) => n instanceof Element))) mark(latest.current); });
    changed.observe(document.body, { childList: true, subtree: true });
    // Where the cable ends: at the pointer, or at what the keyboard is on.
    let pointer: { x: number; y: number } | undefined, at: Element | undefined, frame = 0;
    // While the pointer is in use, what the keyboard was on last isn't marked strongly: only what's pointed at is.
    const by = (hand: boolean) => document.querySelector(".frame")?.toggleAttribute("data-pointing", hand);
    const moved = (e: PointerEvent) => { pointer = { x: e.clientX, y: e.clientY }; at = undefined; by(true); };
    const keyed = () => by(false);
    const pointed = (e: PointerEvent) => set(e.target as Element);
    const reached = (e: FocusEvent) => {
      if (!(e.target as Element).matches(":focus-visible")) return;
      at = e.target as Element;
      if (!jumping.current) set(at);
    };
    /** The arrows go over what can be picked, and nowhere else. */
    const arrows = (e: KeyboardEvent) => {
      const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
      if (!step || e.metaKey || e.ctrlKey || e.altKey || (e.target as Element).matches("input, textarea, select") || (e.target as Element).closest("[role=menu], :popover-open")) return;
      const all = reachable(), now = all.indexOf(document.activeElement as HTMLElement);
      if (!all.length) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      all[now < 0 ? 0 : (now + step + all.length) % all.length]!.focus({ focusVisible: true } as FocusOptions);
    };
    /** The red outline where a pulled cable can't go: drawn over everything, so it isn't dim with what it's round. */
    const refusing = () => {
      const on = document.querySelector("[data-nogo]"), face = on?.matches(".knob") ? on.querySelector(".face") : undefined, r = (face ?? on)?.getBoundingClientRect(), box = nogo.current;
      if (!box) return;
      box.setAttribute("visibility", r ? "visible" : "hidden");
      if (r) for (const [name, value] of Object.entries({ x: r.left - 2, y: r.top - 2, width: r.width + 4, height: r.height + 4, rx: face ? r.width / 2 + 2 : 5 })) box.setAttribute(name, String(value));
    };
    const draw = () => {
      frame = requestAnimationFrame(draw);
      refusing();
      const source = latest.current.from(), from = source?.getBoundingClientRect(), to = at?.isConnected ? (at.closest("[data-can]") ?? at).getBoundingClientRect() : undefined;
      // Sound goes from side to side, anything else from the top or the bottom.
      // A track's name stands to the left.
      const across = latest.current.cable === "sound", back = latest.current.cable === "track";
      const end = to ? { x: back ? to.right : across ? to.left : to.left + to.width / 2, y: to.top + Math.min(14, to.height / 2) } : pointer;
      const start = from && (back ? { x: from.left, y: from.top + 30 } : across ? { x: from.right, y: from.top + 14 } : { x: from.left + from.width / 2, y: latest.current.up ? from.top : from.bottom });
      const d = from?.width && start && end ? (back ? leftward(start, end) : (across && over(source!, start, end)) || cablePath(start, end, !across)) : "";
      if (line.current && line.current.getAttribute("d") !== d) line.current.setAttribute("d", d);
    };
    addEventListener("pointermove", moved, true);
    addEventListener("pointerover", pointed, true);
    addEventListener("keydown", keyed, true);
    addEventListener("focusin", reached, true);
    addEventListener("keydown", arrows, true);
    // Started by keyboard, it starts where the keyboard is.
    // The bar still says what to do: what a press does is said once the keyboard moves.
    if (document.activeElement?.matches(":focus-visible")) at = document.activeElement;
    draw();
    return () => {
      changed.disconnect();
      cancelAnimationFrame(frame);
      removeEventListener("pointermove", moved, true);
      removeEventListener("pointerover", pointed, true);
      removeEventListener("keydown", keyed, true);
      removeEventListener("focusin", reached, true);
      removeEventListener("keydown", arrows, true);
      unmark();
    };
  }, []);
  // What's said is asked anew at each draw: what a click does changes once it's been done.
  const spot = on?.isConnected ? asking.at(on) : undefined;
  return (<>
    <svg className="pick-cable" aria-hidden><path ref={line} className="cable control drawing" /><rect ref={nogo} className="nogo" visibility="hidden" /></svg>
    <footer className="about-bar ask">
      <Button small keys="Esc" onPress={asking.onStop}>{asking.done ? "Done" : "Cancel"}</Button>
      <p role="status"><b>{spot?.say ?? asking.refused ?? asking.words}</b>{!spot && !asking.refused && asking.more && <span>{asking.more}</span>}</p>
    </footer>
  </>);
}
