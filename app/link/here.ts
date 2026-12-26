// Whether the person is at this window, for dawai to have the sound device open before they press Play.
import type { Dawai } from "./dawai.ts";

/** Until it's called off. A window that can be seen beside another app, without the focus, says nothing. */
export function attend(dawai: Pick<Dawai, "here" | "isAttended">): () => void {
  const { here } = dawai, on = ["focus", "pointerdown", "keydown"] as const, first = { capture: true }; // before whatever the press is on
  dawai.isAttended = () => document.hasFocus(); // for each new connection
  if (document.hasFocus()) here(); // it may have connected before this
  for (const e of on) addEventListener(e, here, first);
  return () => { for (const e of on) removeEventListener(e, here, first); dawai.isAttended = () => false; };
}
