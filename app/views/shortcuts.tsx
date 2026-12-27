// "Keyboard shortcuts": every key in look/keys.ts on one page over the window. "?" opens and shuts it, and so does Help in the
// Mac's menu, which says `dawai-shortcuts` to the window.
import { useEffect, useRef } from "react";
import { Button, keys } from "../look/index.ts";
import type { View } from "./model.ts";

/** Takes the keys while the page is open. It's asked before any other listener, so it's added when this file is read. */
let taken: ((e: KeyboardEvent) => void) | undefined;
addEventListener("keydown", (e) => taken?.(e), true);

const MODIFIERS: Record<string, [sign: string, word: string]> = { Option: ["⌥", "Option"], Shift: ["⇧", "Shift"], Cmd: ["⌘", "Command"] };
const SIGNS: Record<string, string> = { Enter: "↩", Delete: "⌫", Left: "←", Right: "→", Up: "↑", Down: "↓" };
const WORDS: Record<string, string> = { ",": "Comma", ".": "Full stop", "/": "Slash", "?": "Question mark", "+": "Plus", "−": "Minus" };
/** "Shift Cmd Z" as the menus write it, "⇧⌘Z", or in words, "Shift Command Z". A list, "Left, Right", key by key. */
function written(all: string, aloud: boolean) {
  return all.split(/, (?=\S)/).map((one) => {
    const parts = one.split(" "), held = Object.keys(MODIFIERS).filter((m) => parts.includes(m));
    const rest = parts.filter((p) => !(p in MODIFIERS)).join(" ");
    return aloud ? [...parts.filter((p) => p in MODIFIERS).map((m) => MODIFIERS[m]![1]), WORDS[rest] ?? rest].join(" ")
      : held.map((m) => MODIFIERS[m]![0]).join("") + (SIGNS[rest] ?? rest);
  }).join(", ");
}

/** The groups as they're listed: "Anywhere", then what's open now, then the others. */
function inOrder(view: View, soundTab: boolean) {
  const open = soundTab ? "Devices, in the Sound tab" : view === "Song" ? "Clips, notes, points, stutters and sections" : view === "Clips" ? "Grids, lists and tabs" : undefined;
  const names = Object.keys(keys);
  return [...new Set(["Anywhere", ...(open ? [open] : []), ...names])];
}

export function Shortcuts({ view, soundTab, onClose }: { view: View; soundTab: boolean; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [had] = useRef([document.activeElement as HTMLElement | null]).current;

  useEffect(() => {
    const page = ref.current!;
    if (!page.open) page.showModal();
    taken = (e) => {
      const command = e.metaKey || e.ctrlKey;
      // Chosen in the Mac's menu, such as Open: the page makes way for it.
      if (!e.isTrusted) return page.close();
      // Play and pause, and what stops sound or agents, go on as ever.
      if (e.key === " " || (e.key === "." && command)) return;
      e.stopImmediatePropagation();
      if (e.key === "?" && !command) {
        e.preventDefault();
        if (!e.repeat) page.close();
      } else if (command ? "qwhm".includes(e.key.toLowerCase()) : ["Escape", "Tab", "Enter", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"].includes(e.key)) {
        // Left to the browser and the Mac: shut, reach Close and press it, scroll, quit. Not copy: the Mac's Copy would shut it.
      } else e.preventDefault(); // or the Mac's menu would do it
    };
    return () => { taken = undefined; };
  }, []);

  const closed = () => {
    taken = undefined;
    onClose();
    if (had?.isConnected && had !== document.body) had.focus();
  };

  return (
    <dialog ref={ref} className="shortcuts" aria-labelledby="shortcuts-name" onClose={closed}>
      <header>
        <h2 id="shortcuts-name">Keyboard shortcuts</h2>
        <Button onPress={() => ref.current!.close()}>Close</Button>
      </header>
      <div className="groups">
        {inOrder(view, soundTab).map((group) => (
          <section key={group} aria-label={group}>
            <h3>{group}</h3>
            <dl>
              {keys[group]!.map((k) => (
                <div key={k.keys}>
                  <dt><kbd aria-hidden>{written(k.keys, false)}</kbd><span className="spoken">{written(k.keys, true)}</span></dt>
                  <dd>{k.does}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </dialog>
  );
}
