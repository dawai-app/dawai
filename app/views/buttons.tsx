// The buttons beside the note tools, and the small forms they open.
import { createContext, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import { Actions, Button, Popover } from "../look/index.ts";
import type { Picked } from "./picked.ts";
import { Guard } from "./row.tsx";
import { forTrack, type Slots, type ToolButton, type ToolPart } from "./slot.ts";

/** Which there are. The window says. */
export const Tools = createContext<Slots["tools"]>([]);

/** What's selected in Song. The window says. */
export const Selected = createContext<Picked | undefined>(undefined);
const never = () => () => {};

/** The bars that are selected in Song, if this track is among them. */
export function useSelectedBars(track: string) {
  const picked = useContext(Selected), all = useSyncExternalStore(picked?.watch ?? never, () => picked?.bars), here = all?.tracks.includes(track) ? all : undefined;
  return useMemo(() => here && ([here.from, here.to] as const), [here?.from, here?.to]);
}

export function ToolButtons(p: ToolPart) {
  const bars = useSelectedBars(p.track.id);
  return <Buttons {...p} bars={bars} />;
}
const Buttons = (p: ToolPart) => forTrack(useContext(Tools), p.track).map((t) => <Guard key={t.id} small name={t.name}><Some p={p} buttons={t.buttons} /></Guard>);

const Some = ({ p, buttons }: { p: ToolPart; buttons: Slots["tools"][number]["buttons"] }) => buttons(p).map((b) => (b.Form
  ? <Guard key={b.id} small name={b.name}><Opens p={p} name={b.name} off={b.off} Form={b.Form} /></Guard>
  : b.items && !b.off && !b.cannot ? <span key={b.id} title={b.about}><Actions small says={b.name} label={b.name} items={b.items} button={<>{b.name} <span aria-hidden>▾</span></>} /></span>
  : <Button key={b.id} small disabled={!!b.off} title={b.off ?? b.about} cannot={b.cannot} onPress={b.press}>{b.name}</Button>));

/** `buttons` is asked again whenever the song changes, and may answer with a new function each time. To React that would be
 *  another form, and what was typed would be gone. So it's always this one, which calls it. */
const Drawn = ({ by, p }: { by: NonNullable<ToolButton["Form"]>; p: Parameters<typeof by>[0] }) => by(p);

/** Its form is there only while it's open, so it starts afresh each time. `off` only stops it from being opened. */
function Opens({ p, name, off, Form }: { p: ToolPart; name: string; off?: string; Form: NonNullable<ToolButton["Form"]> }) {
  const [open, set] = useState(false), shut = !!off && !open, at = useRef<HTMLSpanElement>(null), panel = () => at.current!.querySelector<HTMLElement>(":scope > .popover")!;
  useEffect(() => {
    if (shut) return;
    // In it just before it opens, so there's something to give the keyboard to. Gone just after, when the button has it back.
    const e = panel(), before = (t: ToggleEvent) => { if (t.target === e && t.newState === "open") flushSync(() => set(true)); }, after = (t: ToggleEvent) => { if (t.target === e && t.newState === "closed") set(false); };
    e.addEventListener("beforetoggle", before);
    e.addEventListener("toggle", after);
    return () => {
      e.removeEventListener("beforetoggle", before);
      e.removeEventListener("toggle", after);
    };
  }, [shut]);
  if (shut) return <Button small disabled title={off}>{name}</Button>;
  return <span ref={at} className="opens"><Popover small label={name} button={name}>{open && <Drawn by={Form} p={{ ...p, close: () => panel().hidePopover() }} />}</Popover></span>;
}
