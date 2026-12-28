// Shift M: Master's devices, in the panel below or in Sound, with the keyboard on the first one. Again, or Escape, puts back
// what was shown, and the keyboard where it was.
import { useEffect, useLayoutEffect, useRef } from "react";
import { flushSync } from "react-dom";
import type { Kept } from "../kept.ts";
import type { Open } from "../slot.ts";
import type { View } from "../model.ts";

/** What was there, to go back to. */
interface Went { view: View; selected?: string; tab: string; below: boolean; mixer: boolean; box: unknown; whole: boolean; at?: Place }
/** Where the keyboard was. What holds it may be drawn anew, so it's also found by where it was in the page, or by its name. */
interface Place { element: HTMLElement; path: number[] }

const nameOf = (e: Element) => e.getAttribute("aria-label") ?? e.textContent;
const same = (a: Element, b: Element) => a.tagName === b.tagName && nameOf(a) === nameOf(b);

function placeOf(element: Element | null): Place | undefined {
  if (!(element instanceof HTMLElement) || element === document.body) return undefined;
  const path: number[] = [];
  for (let e: Element = element; e !== document.body && e.parentElement; e = e.parentElement) path.unshift([...e.parentElement.children].indexOf(e));
  return { element, path };
}
function find({ element, path }: Place): HTMLElement | undefined {
  if (element.isConnected && element.checkVisibility()) return element;
  const there = path.reduce<Element | undefined>((e, i) => e?.children[i], document.body);
  if (there && same(there, element)) return there as HTMLElement;
  return [...document.querySelectorAll<HTMLElement>(element.tagName)].find((e) => same(e, element) && e.checkVisibility());
}

/** Once it's drawn: a frame or two later. */
const soon = (then: () => void) => requestAnimationFrame(() => requestAnimationFrame(then));
const focus = (e?: HTMLElement | null) => e?.focus({ focusVisible: true } as FocusOptions);

export function useToMaster({ view, selected, tab, open, below, mixer, showsSound, box, graph, openTab, setTab, setBelow, setMixer, select, pick }: {
  view: View;
  selected?: string;
  tab: string;
  open: boolean; // the panel below shows a track's editors
  below: boolean; // what this view has for that
  mixer: boolean; // and for the mixer
  showsSound: boolean; // the tab that shows is Sound
  box: Kept; // where the chosen one of Master's devices is kept
  graph: Kept; // and whether Sound shows the whole song
  openTab: Open;
  setTab: (tab: string) => void;
  setBelow: (view: "Song" | "Clips", open: boolean) => void;
  setMixer: (view: "Song" | "Sound", on: boolean) => void;
  select: (track: string | undefined) => void;
  pick: (track: string) => void;
}) {
  const went = useRef<Went>(undefined), going = useRef(false);
  // Master's devices are what's shown.
  const shows = selected === "main" && (view === "Sound" || (open && showsSound));
  // Once they aren't, there's nothing to go back from.
  useLayoutEffect(() => { if (went.current && (!shows || went.current.view !== view)) went.current = undefined; });

  /** The keyboard is with those devices, or nowhere, or on its way there. */
  const there = () => {
    const at = document.activeElement;
    return going.current || !at || at === document.body || !!at.closest(view === "Sound" ? ".graph-main" : ".editor");
  };
  const comeBack = () => {
    const was = went.current!;
    went.current = undefined;
    going.current = false;
    flushSync(() => {
      box.set("box", was.box);
      graph.set("whole", was.whole);
      setTab(was.tab);
      if (was.view !== "Sound") setBelow(was.view, was.below);
      if (was.view !== "Clips") setMixer(was.view, was.mixer);
      if (was.selected === undefined) select(undefined);
      else pick(was.selected);
    });
    soon(() => {
      const to = was.at && find(was.at);
      if (to) focus(to);
      else (document.activeElement as HTMLElement | null)?.blur();
    });
  };
  const goThere = () => {
    const was: Went = { view, selected, tab, below, mixer, box: box.get<unknown>("box", {}), whole: graph.get("whole", false), at: placeOf(document.activeElement) };
    going.current = true;
    flushSync(() => openTab({ track: "main", tab: "sound", at: {} }));
    went.current = was;
    soon(() => {
      if (!going.current) return;
      going.current = false;
      // The first device, or with none "+ Add".
      const panel = document.querySelector<HTMLElement>(view === "Sound" ? ".graph-main" : ".editor");
      focus(panel?.querySelector<HTMLElement>('[data-graph="main"] .chain [data-box-id] [data-item]') ?? panel?.querySelector<HTMLElement>(".bar-end button, .graph-bar button[aria-keyshortcuts=A]"));
    });
  };
  const toggle = () => (went.current && shows && there() ? comeBack() : goThere());

  // Escape, after whatever in the page had the keyboard has had it, and before what shuts the panel below, which listens on
  // the document.
  const escape = useRef<(e: KeyboardEvent) => void>(undefined);
  escape.current = (e) => {
    if (e.key !== "Escape" || e.defaultPrevented || !went.current || !shows || !there()) return;
    if ((e.target as Element).matches("input, textarea, select, [contenteditable=true]") || document.querySelector(":popover-open, dialog:modal, .pickbar, .about-bar.ask")) return;
    e.preventDefault();
    comeBack();
  };
  useEffect(() => {
    const press = (e: KeyboardEvent) => escape.current!(e);
    document.body.addEventListener("keydown", press);
    return () => document.body.removeEventListener("keydown", press);
  }, []);

  return toggle;
}
