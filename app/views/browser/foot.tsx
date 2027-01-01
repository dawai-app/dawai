// The browser's foot: the sound that was last listened to, with its waveform and a line that moves while it plays. It's
// the same preview as a press on the row, so sounds.tsx starts and stops it. The window keeps what it shows.
import { useRef, type ReactNode } from "react";
import { colours, Drawing, IconButton, useFrame, stir } from "../../look/index.ts";
import type { Wave } from "../../link/listen.ts";
import type { Item } from "./sounds.tsx";

/** `since` is gone while the same sound is asked for again: the line waits at the start. */
export interface Listened { item: Item; wave?: Omit<Wave, "since"> & { since?: number } }

/** `hint`: something here can be listened to. `listened`: the last one that was. `children`: Import. */
export function Foot({ hint, listened, cannot, onPreview, onStop, children }: {
  hint?: boolean;
  listened?: { name: string; plays: boolean; wave?: Listened["wave"] };
  cannot?: string;
  onPreview: () => void;
  onStop: () => void;
  children: ReactNode;
}) {
  if (!listened) return <div className="sounds-foot">{hint && <p className="dim"><span>Click to preview.</span> <span>Drag to a track.</span></p>}{children}</div>;
  const { name, plays, wave } = listened;
  return (
    <div className="sounds-foot shows" role="group" aria-label="Preview">
      <div className="first">
        <IconButton icon={plays ? "halt" : "play"} label={plays ? "Stop preview" : `Preview ${name}`} hint={plays ? "Stop preview" : "Preview"} cannot={plays ? undefined : cannot} onPress={plays ? onStop : onPreview} />
        <b data-hint={name}>{name}</b>
        {children}
      </div>
      <div className="heard-wave">{wave && <Shape wave={wave} plays={plays} />}</div>
    </div>
  );
}

function Shape({ wave: { parts, seconds, since }, plays }: { wave: NonNullable<Listened["wave"]>; plays: boolean }) {
  const line = useRef<HTMLElement>(null);
  // How far along it is, from 0 to 1. The line stays at the end of one that sounds on.
  useFrame(() => {
    const at = plays && since !== undefined ? Math.min(1, Math.max(0, (performance.now() - since) / 1000 / seconds)) : 0;
    const e = line.current;
    if (e && e.dataset.at !== String(at)) {
      e.dataset.at = String(at);
      e.style.left = `${at * 100}%`;
      stir(); // it moves by time alone, so the clock stays awake for it
    }
  });
  return (
    <>
      <Drawing moves={() => [parts]} draw={(c, w, h) => {
        c.fillStyle = colours.edge;
        // Every bar is the loudest of the parts that fall on it, so no short hit is left out in a narrow browser.
        const bars = Math.max(1, Math.floor(w / 2));
        for (let n = 0; n < bars; n++) {
          const from = Math.floor((n / bars) * parts.length), to = Math.max(from + 1, Math.floor(((n + 1) / bars) * parts.length));
          const tall = Math.max(1, Math.max(...parts.slice(from, to)) * h);
          c.fillRect(n * (w / bars), (h - tall) / 2, 1.25, tall);
        }
      }} />
      <i ref={line} aria-hidden />
    </>
  );
}
