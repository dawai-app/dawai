// What stays in place while the views change: it puts the top bar, the pinned row, the next 8 bars, the browser at the
// left and the panel on the right in their places.
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { AboutBar, Button, off as switchedOff } from "../look/index.ts";

/** What the panel at the right shows. "About" takes it from the song's own menu. */
export type Panel = "Agents" | "About";

/** The browser, or the panel at the right. When it shuts with the keyboard in it, that goes to the button that opens it. */
function SidePanel({ side, name, onEscape, children }: { side: "browser" | "side"; name: string; onEscape?: () => void; children: ReactNode }) {
  const at = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const here = at.current!, button = () => here.parentElement?.querySelector<HTMLElement>(`.sides [aria-label="${side === "side" ? "Agents" : "Browser"}"]`);
    return () => { if (here.contains(document.activeElement)) button()?.focus({ focusVisible: true } as FocusOptions); };
  }, []);
  return <aside ref={at} className={side} aria-label={name} onKeyDown={onEscape && ((e) => {
    if (e.key !== "Escape" || e.defaultPrevented) return;
    e.preventDefault();
    onEscape();
  })}>{children}</aside>;
}

/** Puts the parts in their places. */
export function Frame({ top, browser, pinned, road, side, open, about, notices, foot, panel, onHideAbout, off, clips, children }: { top: ReactNode; browser?: ReactNode; pinned?: ReactNode; road: ReactNode; side: ReactNode; open: boolean; about?: ReactNode; notices?: ReactNode; foot?: ReactNode; panel: Panel; onHideAbout: () => void; off?: boolean; clips?: boolean; children: ReactNode }) {
  return (
    <div className={"frame" + (browser ? " has-browser" : "") + (open ? " has-side" : "") + (clips ? " shows-clips" : "")}>
      {top}
      {pinned}
      {browser && <SidePanel side="browser" name="Browser"><div className="scrolls" {...switchedOff(off)}>{browser}</div></SidePanel>}
      {road}
      <main className="view" {...switchedOff(off)}>{children}</main>
      {open && <SidePanel key={panel} side="side" name={panel === "About" ? "About this song" : "Agents"} onEscape={panel === "About" ? onHideAbout : undefined}>
        {panel === "About" && <div className="about-head"><h2>About this song</h2><Button kind="quiet" small onPress={onHideAbout}>Hide</Button></div> /* its head stays usable in a fault, when what's under it isn't */}
        <div className={"scrolls" + (panel === "About" ? " about-panel" : "")} {...switchedOff(off)}>{panel === "Agents" ? side : about}</div>
      </SidePanel>}
      {notices}
      {foot || <AboutBar />}
    </div>
  );
}
