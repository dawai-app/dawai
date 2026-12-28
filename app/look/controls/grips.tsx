// What makes a patch's cables pressable: something to press halfway along each, which the keyboard reaches too.
import { hinted } from "../hinted.ts";
import { useEffect, useRef, type ReactNode, type RefObject } from "react";
import { useArrows } from "./arrows.ts";
import { useMenu, type MenuItem } from "./basic.tsx";
import type { Point } from "./music.tsx";

export interface BoardCable {
  id: string;
  kind: "sound" | "control" | "trigger";
  from: string;
  to: string; // a box, or the frame it leaves
  setting?: string; // the name of the knob it goes to
  track?: number;
  state?: "high" | "faded" | "silent";
  says: string; // "Envelope moves Cutoff, +24 semitones"
  menu?: MenuItem[]; // on Cmd+Enter or a right-click. Its keys work too, such as "⌫"
}

/** Pressing anywhere on a cable presses its grip. Left and right go between them. */
export function Grips({ cables, chosen, middle, onHover, onCable }: { cables: BoardCable[]; chosen?: string; middle: (c: BoardCable) => Point | undefined; onHover: (id?: string) => void; onCable: (id: string, at: HTMLElement) => void }) {
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const things = row.current!.parentElement!, press = (e: MouseEvent) => {
      const id = (e.target as Element).closest<SVGElement>("[data-cable]")?.dataset.cable, grip = id && row.current!.querySelector<HTMLElement>(`[data-grip="${CSS.escape(id)}"]`);
      if (grip) onCable(id, grip);
    };
    things.addEventListener("click", press);
    return () => things.removeEventListener("click", press);
  });
  return <Row at={row}>{cables.map((c) => { const at = middle(c); return at && <Grip key={c.id} cable={c} at={at} chosen={c.id === chosen} onHover={onHover} onPress={(e) => onCable(c.id, e)} />; })}</Row>;
}

function Row({ at, children }: { at: RefObject<HTMLDivElement | null>; children: ReactNode }) {
  const { ref, ...arrows } = useArrows<HTMLDivElement>("row");
  return <div role="group" aria-label="Connections" {...arrows} ref={(e) => { at.current = e; ref.current = e; }}>{children}</div>;
}

function Grip({ cable: c, at, chosen, onHover, onPress }: { cable: BoardCable; at: Point; chosen: boolean; onHover: (id?: string) => void; onPress: (e: HTMLElement) => void }) {
  const { props, menu } = useMenu(c.says, c.menu);
  return <>
    <button type="button" className="grip" data-item data-grip={c.id} aria-pressed={chosen} aria-label={c.says} {...hinted(c.says, c.says)} style={{ left: at.x, top: at.y }} {...props}
      onClick={(e) => onPress(e.currentTarget)} onFocus={() => onHover(c.id)} onBlur={() => onHover(undefined)} />
    {menu}
  </>;
}
