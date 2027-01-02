// What every drag in the window needs: from the press until it's let go, called off with Escape, or lost. What's dragged, and what's
// shown meanwhile, is up to whoever starts it. While it goes on nothing is sent: they ask once, when it's `done`.

const CLICK = 6; // pixels. Moved less than this, it's a click

/** `done`: it was let go after a move. `dropped`: Escape, a let-go that wasn't seen, or whoever started it called it off, and then
 *  everything is to be as before. `click`: it was let go without having moved. */
export type Ended = "done" | "dropped" | "click";
export interface Dragging {
  /** At each move once it's no click any more, and once more where it's let go. */
  move: (m: PointerEvent) => void;
  /** Once, whatever ends it. */
  over: (how: Ended) => void;
  /** Only a move to the left or right makes it a drag. */
  sideways?: boolean;
}

/** While something is dragged the window says so, and the notices let it through: see frame.css. */
export const dragging = (on: boolean) => document.documentElement.toggleAttribute("data-dragging", on);

/** Follows the pointer from this press on, wherever it goes. Gives back what calls it off, which does nothing once it's over.
 *  Whoever starts one calls it off when they go away. */
export function follow(press: Pick<PointerEvent, "pointerId" | "clientX" | "clientY">, { move, over, sideways }: Dragging): () => void {
  let moved = false, on = true;
  const far = (m: PointerEvent) => Math.hypot(m.clientX - press.clientX, sideways ? 0 : m.clientY - press.clientY) >= CLICK;
  const end = (how: Ended) => {
    if (!on) return;
    on = false;
    if (moved) dragging(false);
    removeEventListener("pointermove", moves);
    removeEventListener("pointerup", up);
    removeEventListener("pointercancel", lost);
    removeEventListener("keydown", escape, true);
    removeEventListener("contextmenu", menu, true);
    over(how);
  };
  const drop = () => end("dropped");
  const step = (m: PointerEvent) => {
    if (!(moved ||= far(m))) return;
    dragging(true); // before `move`, which looks at what's under the pointer
    move(m);
  };
  const moves = (m: PointerEvent) => {
    if (m.pointerId !== press.pointerId) return;
    if (!(m.buttons & 1)) return drop(); // it was let go where that couldn't be seen
    step(m);
  };
  const up = (u: PointerEvent) => {
    if (u.pointerId !== press.pointerId) return;
    step(u);
    end(moved ? "done" : "click");
  };
  const lost = (c: PointerEvent) => { if (c.pointerId === press.pointerId) drop(); };
  const escape = (k: KeyboardEvent) => {
    if (k.key !== "Escape" || !moved) return;
    k.preventDefault();
    k.stopPropagation();
    drop();
  };
  // The right button during a drag opens nothing. Before it, the menu is what was meant: with Control held, a click is one on a Mac.
  const menu = (e: Event) => {
    if (!moved) return drop();
    e.preventDefault();
    e.stopPropagation();
  };
  addEventListener("pointermove", moves);
  addEventListener("pointerup", up);
  addEventListener("pointercancel", lost);
  addEventListener("keydown", escape, true);
  addEventListener("contextmenu", menu, true);
  return drop;
}
