// Whether the keyboard's place is drawn: once Tab or an arrow key has moved it, until the mouse is pressed. dawai decides this,
// not the browser, whose `:focus-visible` also comes on after Space or a shortcut. The styles go by `data-by-keys` on the
// page's root (styles/basic.css).
const root = document.documentElement;
let arrow = false, presses = 0;
const show = () => root.setAttribute("data-by-keys", "");

addEventListener("keydown", (e) => {
  presses++;
  arrow = e.key.startsWith("Arrow");
  if (e.key === "Tab" && !e.metaKey && !e.ctrlKey && !e.altKey) show();
}, true);
// An arrow counts only if the keyboard goes somewhere else: on a knob it turns it and stays.
addEventListener("focusin", () => { if (arrow) show(); }, true);
// What it moves to may take a frame or two to get the keyboard. On a Mac no arrow comes up while Cmd is held.
addEventListener("keyup", (e) => {
  if (!e.key.startsWith("Arrow") && e.key !== "Meta") return;
  const last = presses;
  requestAnimationFrame(() => requestAnimationFrame(() => { if (presses === last) arrow = false; }));
}, true);
addEventListener("pointerdown", () => { arrow = false; root.removeAttribute("data-by-keys"); }, true);
