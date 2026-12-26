// A button's hint, its `title`, also for the keyboard: once it has rested on something for a moment, the words stand under it.
// The mouse has the system's own hint. Made once, for the whole window: nothing has to ask for it.
const REST = 600, GAP = 6, EDGE = 4;

/** What it says for the thing that has the keyboard, or nothing. */
function words(at: Element) {
  // Its own, or that of a span around it, as what opens a menu has it.
  let titled: Element | null = at;
  while (titled && !titled.getAttribute("title")) titled = titled.parentElement?.matches("span") ? titled.parentElement : null;
  if (!titled || !at.matches(":focus-visible")) return;
  if (at.matches(".knob > .face") || at.querySelector(".bubble")) return; // it shows its value already
  if (at.getAttribute("aria-expanded") === "true" || (at as HTMLButtonElement).popoverTargetElement?.matches(":popover-open")) return;
  return titled.getAttribute("title")!;
}

export function hints() {
  if (document.querySelector(".key-hint")) return;
  const box = document.createElement("div");
  box.className = "key-hint";
  box.popover = "manual"; // over panels and modal windows too, and it closes none of them
  box.setAttribute("aria-hidden", "true"); // the title is read already
  const text = document.createElement("span");
  box.append(text);
  document.body.append(box);
  let at: Element | undefined, waits: ReturnType<typeof setTimeout> | undefined, frame = 0;

  const hide = () => {
    cancelAnimationFrame(frame);
    if (box.matches(":popover-open")) box.hidePopover();
  };
  const leave = () => {
    clearTimeout(waits);
    at = undefined;
    hide();
  };
  /** Every frame while it shows: the words may change, and what it's about may move or go. */
  const follow = () => {
    const says = at?.isConnected && at === document.activeElement ? words(at) : undefined;
    if (!says) return hide();
    if (text.textContent !== says) text.textContent = says;
    if (!box.matches(":popover-open")) box.showPopover();
    const r = at!.getBoundingClientRect(), under = r.bottom + GAP, w = box.offsetWidth, h = box.offsetHeight;
    box.style.left = Math.max(EDGE, Math.min(r.left + r.width / 2 - w / 2, document.documentElement.clientWidth - w - EDGE)) + "px";
    box.style.top = (under + h <= innerHeight - EDGE ? under : r.top - GAP - h) + "px";
    frame = requestAnimationFrame(follow);
  };

  // In the capture phase, so that it has gone before anyone asks whether a panel is open, and Escape does what it does anyway.
  addEventListener("focusin", (e) => {
    leave();
    at = e.target as Element;
    waits = setTimeout(follow, REST);
  }, true);
  addEventListener("focusout", leave, true);
  addEventListener("pointerdown", leave, true);
  addEventListener("keydown", (e) => { if (e.key === "Escape" || ((e.key === "Enter" || e.key === " ") && e.target === at)) leave(); }, true);
}
