// The keys that work everywhere in the window.
import { useEffect, useRef } from "react";
import type { Goto } from "../goto.tsx";
import { pressLoop } from "../loop.ts";
import { canSilence, type Act, type Fault, type Now, type Song, type Trouble, type View } from "../model.ts";
import type { Picked } from "../picked.ts";
import { zoomKey } from "../scroll.ts";
import type { Timeline } from "../timeline.ts";

export function useKeys({ go, act, selected, trouble, fault, view, line, song, now, picked, setView, list, findSound, setPinned, mixer, master }: { go: Goto["go"]; act: Act; selected?: string; trouble?: Trouble; fault?: Fault; view: View; line: Timeline; song: Song; now: Now; picked: Picked; setView: (view: View) => void; list: (open: boolean) => void; findSound: () => void; setPinned: (open: boolean) => void; mixer: () => void; master: () => void }) {
  const mixes = useRef(mixer);
  mixes.current = mixer;
  const goes = useRef(go);
  goes.current = go;
  const masters = useRef(master);
  masters.current = master;

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return; // what has the keyboard took it
      if ((e.target as HTMLElement).matches("input, textarea, select") || e.altKey || e.metaKey || e.ctrlKey) return;
      const key = e.key.toLowerCase(), to = ({ 1: "Song", 2: "Clips", 3: "Sound" } as Record<string, View>)[key]; // caps lock may be on
      if (to) setView(to);
      else if (view === "Song" && zoomKey(key, line)) {}
      else if (key === "?") list(true);
      else if (key === "x") { if (!e.repeat) mixes.current(); }
      // With Shift it's Master's devices, and without it Mute. A menu or a panel that's open keeps the keyboard.
      else if (key === "m" && e.shiftKey) {
        if (document.querySelector(":popover-open, dialog:modal")) return;
        if (!e.repeat) masters.current();
      }
      else if (trouble) return; // the rest changes something
      else if (e.repeat && [" ", "m", "s", "l"].includes(key)) {} // held down: once is enough
      // Shift with the comma key gives another sign on some keyboards, so it goes by the key too.
      else if (key === "." || key === "," || (e.shiftKey && (e.code === "Comma" || key === "<" || key === ";"))) { if (!e.repeat) goes.current(key === "." ? "on" : e.shiftKey ? "start" : "back"); }
      else if (key === " ") act.play();
      else if ((key === "m" || key === "s") && selected === "main") {} // Master can't be muted or soloed
      else if (key === "m" && selected) { if (!song.going?.some((t) => t.id === selected)) act.mute(selected); }
      else if (key === "s" && selected) act.solo(selected);
      else if (key === "/") findSound();
      else if (key === "l") pressLoop(song, act, now.beat(), view === "Song" ? picked.bars : undefined);
      else if (key === "k") {
        setPinned(true);
        // It's there a frame or two later.
        requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(".pinned [role=slider], .pinned .add-macro button")?.focus({ focusVisible: true } as FocusOptions)));
      }
      else return;
      e.preventDefault();
    };
    // Space would also press the focused button when it comes back up.
    const release = (e: KeyboardEvent) => e.key === " " && !(e.target as HTMLElement).matches("input, textarea, select") && e.preventDefault();
    // The emergency stop comes before anything else, also in a field that keeps its own keys.
    const stop = (e: KeyboardEvent) => {
      if (e.key !== "." || !(e.metaKey || e.ctrlKey) || trouble) return;
      e.preventDefault();
      if (!e.repeat) act.stopAgents();
    };
    const add = (e: KeyboardEvent) => {
      if (e.defaultPrevented || trouble || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "t" || act.cannot?.has("addTrack")) return;
      e.preventDefault();
      if (!e.repeat) void act.addTrack();
    };
    const back = (e: KeyboardEvent) => {
      if (e.defaultPrevented || trouble || !act.back || e.altKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "z" || (e.target as HTMLElement).matches("input, textarea")) return; // a field has its own
      e.preventDefault();
      act.back(e.shiftKey ? "redo" : "undo");
    };
    // Shift Space goes on from where the song stopped, or stops it, whatever has the keyboard, except where a space is being
    // typed. So it too comes before what has the keyboard. In a fault Space alone silences, while music may go on.
    const stops = canSilence(act, trouble, fault);
    const silence = (e: KeyboardEvent) => {
      if (e.key !== " " || !(e.shiftKey || stops) || e.altKey || e.metaKey || e.ctrlKey || (e.target as HTMLElement).matches("input, textarea, [contenteditable=true]")) return;
      e.preventDefault();
      e.stopPropagation(); // or what has the keyboard would take it for a Space
      if (e.repeat) return;
      if (!e.shiftKey) act.silence();
      else if (!trouble) act.goOn?.();
    };
    addEventListener("keydown", stop, true);
    addEventListener("keydown", silence, true);
    addEventListener("keydown", press);
    addEventListener("keydown", back);
    addEventListener("keydown", add);
    addEventListener("keyup", release);
    return () => {
      removeEventListener("keydown", stop, true);
      removeEventListener("keydown", silence, true);
      removeEventListener("keydown", press);
      removeEventListener("keydown", back);
      removeEventListener("keydown", add);
      removeEventListener("keyup", release);
    };
  }, [act, selected, trouble, fault, view, line, song, now, picked]);
}
