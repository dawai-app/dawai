// Several knobs, levels, pans, sends, clips or tracks selected at once. A control that can be has a `select` of its own, such as
// "level:t3": the word before the colon is its sort, and only one sort is selected at a time. The same setting in two
// places has the same one, so it's selected in both. Shift-click selects and lets go. A drag with Shift turns, to round values.
import { createContext, useContext, useEffect, useLayoutEffect, useRef, useSyncExternalStore, type KeyboardEvent, type MouseEvent, type PointerEvent, type RefObject } from "react";
import type { MenuItem } from "./controls/basic.tsx";

/** What the bar says is selected, what else can be done with all of them, and what takes them away, where something can. */
export interface Selected { what: string; also?: { name: string; cannot?: string; onPress: () => void }[]; remove?: () => void }

/** As far as a press with Shift moves and is still a click. */
const CLICK = 4;
const KINDS: Record<string, string> = { knob: "knobs", level: "levels", pan: "pans", send: "sends", clip: "clips", track: "tracks" };
const sort = (key: string) => key.slice(0, key.indexOf(":"));

export class Several {
  keys: readonly string[] = [];
  /** While something is picked for a connection, presses and Escape are the picking's. */
  off = false;
  /** Set by whoever knows the settings. */
  about: (keys: readonly string[]) => Selected = (keys) => ({ what: KINDS[sort(keys[0] ?? "")] ?? "" });
  /** Runs what puts settings back where they started, one or several: several are one change, and whoever owns the
   *  settings may refuse it. Set by the window. */
  resetting: (turns: () => void) => void = (turns) => turns();
  #watching = new Set<() => void>();
  /** The controls on screen, by their key, each with what puts it back where it started. */
  #shown = new Map<string, Set<RefObject<() => void>>>();

  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  has = (key: string) => this.keys.includes(key);

  #set(keys: readonly string[]) {
    this.keys = keys;
    this.#watching.forEach((look) => look());
  }
  clear = () => { if (this.keys.length) this.#set([]); };
  /** A selected track's own level, pan or send: a hand on it moves those of all of them, so they stay selected. */
  #ofSelected = (key: string) => /^(level|pan|send):/.test(key) && this.has(`track:${key.split(":")[1]}`);
  /** These and nothing else, such as the copies of what was selected. */
  choose(keys: readonly string[]) { this.#set([...new Set(keys)]); }
  toggle(key: string) {
    if (this.has(key)) this.#set(this.keys.filter((k) => k !== key));
    else this.#set([...this.keys.filter((k) => sort(k) === sort(key)), key]);
  }

  /** A control is on screen. What's nowhere on screen any more is let go. */
  add(key: string, reset: RefObject<() => void>) {
    const all = this.#shown.get(key) ?? new Set();
    this.#shown.set(key, all.add(reset));
    return () => {
      all.delete(reset);
      // It may only have changed places, so it's asked once React is done.
      queueMicrotask(() => {
        if (all.size || this.#shown.get(key) !== all) return;
        this.#shown.delete(key);
        if (this.has(key)) this.#set(this.keys.filter((k) => k !== key));
      });
    };
  }
  /** Delete: every selected setting back to where it started. */
  reset() {
    this.resetting(() => this.keys.forEach((k) => this.#shown.get(k)?.values().next().value?.current()));
  }

  /** The presses and keys that select and let go, from the whole window. */
  listen(): () => void {
    let down: { key: string; x: number; y: number; pointer: number; dragged: boolean } | undefined;
    const press = (e: globalThis.PointerEvent) => {
      down = undefined;
      // A right-click, also with Control, opens a menu and lets nothing go.
      if (this.off || e.button !== 0 || e.ctrlKey) return;
      const on = e.target as Element, key = on.closest<HTMLElement>("[data-select]")?.dataset.select;
      if (key !== undefined && e.shiftKey) down = { key, x: e.clientX, y: e.clientY, pointer: e.pointerId, dragged: false };
      else if (this.keys.length && !(key !== undefined && this.#ofSelected(key)) && !on.closest("[data-selected], [data-keeps], .about-bar, [role=menu]")) this.clear();
    };
    const move = (e: globalThis.PointerEvent) => {
      if (down?.pointer === e.pointerId && Math.hypot(e.clientX - down.x, e.clientY - down.y) > CLICK) down.dragged = true;
    };
    const release = (e: globalThis.PointerEvent) => {
      const d = down;
      down = undefined;
      if (!d || d.pointer !== e.pointerId || this.off) return;
      if (!d.dragged) this.toggle(d.key);
      // A drag with Shift of one that isn't selected is a press on it like any other.
      else if (!this.has(d.key) && !this.#ofSelected(d.key)) this.clear();
    };
    const escape = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || this.off || !this.keys.length || e.defaultPrevented) return;
      // What's open over the window goes first, and so does a drag or a field.
      if ((e.target as Element).matches?.("input, textarea, select") || document.querySelector(":popover-open, dialog:modal, .turning, .carrying")) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      this.clear();
    };
    addEventListener("pointerdown", press, true);
    addEventListener("pointermove", move, true);
    addEventListener("pointerup", release, true);
    addEventListener("keydown", escape, true);
    return () => {
      removeEventListener("pointerdown", press, true);
      removeEventListener("pointermove", move, true);
      removeEventListener("pointerup", release, true);
      removeEventListener("keydown", escape, true);
    };
  }
}

export const SeveralIn = createContext<Several | undefined>(undefined);

/** The one element that says "Selected" to a screen reader, for every control that is. */
export const SELECTED_SAID = "said-selected";

const nothing = () => () => {};
const NONE: readonly string[] = [];
/** What's selected now. */
export function useSeveral() {
  const store = useContext(SeveralIn);
  const keys = useSyncExternalStore(store?.watch ?? nothing, () => store?.keys ?? NONE);
  return { store, keys };
}

/** What a dial's own props are changed with, for one that can be selected. */
export interface Dialled {
  onPointerDown: (e: PointerEvent<HTMLElement>) => void;
  onPointerMove: (e: PointerEvent<HTMLElement>) => void;
  onDoubleClick: (e: MouseEvent<HTMLElement>) => void;
  onKeyDown: (e: KeyboardEvent<HTMLElement>) => void;
}

export function useSelect<P extends Omit<Dialled, "onDoubleClick"> & { onDoubleClick: () => void }>(select: string | undefined, dial: P, reset: () => void, items: MenuItem[] | undefined, disabled?: boolean) {
  const store = useContext(SeveralIn), put = useRef(reset), shift = useRef<{ x: number; y: number }>(undefined);
  put.current = reset;
  const key = store && !disabled ? select : undefined;
  useLayoutEffect(() => (key === undefined ? undefined : store!.add(key, put)), [store, key]);
  const selected = useSyncExternalStore(store?.watch ?? nothing, () => key !== undefined && store!.has(key));
  if (key === undefined) return { selected: false, props: dial as P & Dialled, items, attrs: {} };
  const line: MenuItem = { name: selected ? "Deselect" : "Select", onPress: () => store!.toggle(key) };
  // After "Rename" and "Type a value…", which are about this one alone.
  const all = items ?? [], after = all.reduce((at, m, i) => (m.name === "Rename" || m.name === "Type a value…" ? i + 1 : at), 0);
  const props = {
    ...dial,
    "data-select": key,
    ...(selected && { "aria-describedby": SELECTED_SAID }),
    onPointerDown(e: PointerEvent<HTMLElement>) {
      shift.current = e.shiftKey ? { x: e.clientX, y: e.clientY } : undefined;
      dial.onPointerDown(e);
    },
    // A click with Shift turns nothing: only once it's a drag does it turn.
    onPointerMove(e: PointerEvent<HTMLElement>) {
      const from = shift.current;
      if (from && Math.hypot(e.clientX - from.x, e.clientY - from.y) <= CLICK) return;
      shift.current = undefined;
      dial.onPointerMove(e);
    },
    onDoubleClick(e: MouseEvent<HTMLElement>) { if (!e.shiftKey) dial.onDoubleClick(); },
    onKeyDown(e: KeyboardEvent<HTMLElement>) {
      if (selected && (e.key === "Delete" || e.key === "Backspace") && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        if (!e.repeat) store!.reset();
        return;
      }
      dial.onKeyDown(e);
    },
  };
  return { selected, props, items: [...all.slice(0, after), line, ...all.slice(after)], attrs: { "data-selected": selected || undefined } };
}

/** Listens for the presses while the window is there. */
export function useListening(store: Several) {
  useEffect(() => store.listen(), [store]);
}

const NO_RESET = { current: () => {} };
/** Something that isn't a control is on screen and can be selected, such as a clip or a track's name. It's let go once it's
 *  nowhere. */
export function useSelectable(key: string | undefined) {
  const store = useContext(SeveralIn);
  useLayoutEffect(() => (key === undefined ? undefined : store?.add(key, NO_RESET)), [store, key]);
}
