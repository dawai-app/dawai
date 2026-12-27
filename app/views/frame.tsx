// What stays in place while the views change: it puts the top bar, the pinned row, the next 8 bars, the browser at the
// left and the panel on the right in their places.
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { Button, Choices, off as switchedOff } from "../look/index.ts";

/** What the Master tab says while Master is marked. The same mark as "Clipped" on its level in Clips. */
function Clipped({ onSeen }: { onSeen?: () => void }) {
  return (<div className="over-said">
    <p>Master has been over 0 dB, so the loudest moments may crackle. Turn down Master, or the loudest tracks, in Clips.</p>
    <span><Button onPress={() => {
      document.querySelector<HTMLElement>('.side [role="tab"][aria-selected="true"]')?.focus(); // the button goes, so the keyboard goes to its tab
      onSeen?.();
    }}>Clear</Button></span>
  </div>);
}

const PANELS = ["Agents", "Master", "About"] as const;
export type Panel = (typeof PANELS)[number];

/** The browser, or the panel at the right. When it shuts with the keyboard in it, that goes to the button that opens it. */
function SidePanel({ side, name, children }: { side: "browser" | "side"; name: string; children: ReactNode }) {
  const at = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const here = at.current!, button = () => here.parentElement?.querySelector<HTMLElement>(`.sides [aria-label="${side === "side" ? "Agents" : "Browser"}"]`);
    return () => { if (here.contains(document.activeElement)) button()?.focus({ focusVisible: true } as FocusOptions); };
  }, []);
  return <aside ref={at} className={side} aria-label={name}>{children}</aside>;
}

/** Puts the parts in their places. */
export function Frame({ top, browser, pinned, road, side, open, master, measurements, about, notices, bar, panel, onPanel, clipped, onSeen, off, children }: { top: ReactNode; browser?: ReactNode; pinned?: ReactNode; road: ReactNode; side: ReactNode; open: boolean; master?: ReactNode; measurements?: ReactNode; about?: ReactNode; notices?: ReactNode; bar?: ReactNode; panel: Panel; onPanel: (panel: Panel) => void; clipped?: boolean; onSeen?: () => void; off?: boolean; children: ReactNode }) {
  return (
    <div className={"frame" + (bar ? " picking" : "") + (browser ? " has-browser" : "") + (open ? " has-side" : "")}>
      {top}
      {pinned}
      {browser && <SidePanel side="browser" name="Browser"><div className="scrolls" {...switchedOff(off)}>{browser}</div></SidePanel>}
      {road}
      <main className="view" {...switchedOff(off)}>{bar}{children}</main>
      {open && <SidePanel side="side" name={panel}>
        <Choices tabs label="Panel" options={PANELS} value={panel} after={clipped ? { Master: <span className="clipped-word">clipped</span> } : undefined} onChoose={onPanel} />
        <div className={"scrolls" + (panel === "About" ? " about-panel" : "")} {...switchedOff(off)}>{panel === "Agents" ? side : panel === "About" ? about : <>{clipped ? <Clipped onSeen={onSeen} /> : null}{master}{measurements}</>}</div>
      </SidePanel>}
      {notices}
    </div>
  );
}
