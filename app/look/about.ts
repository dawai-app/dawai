// What the bar at the bottom says about something on the screen: its name, its value, and its hint or why it can't be pressed.
// It reads that off the page, so a control only has to be a control. See bar.tsx.

const CONTROL = "button, input, select, textarea, summary, a[href], [role=slider], [role=tab], [role=radio], [role=switch], [role=option], [role^=menuitem]";
/** What stands around a slider and is about it too, such as a knob's name and number. */
const AROUND = ".knob, .level, .amount, .drag-number, .round-knob";
const HINTED = "[data-hint]";

const plain = (words: string | null | undefined) => words?.replace(/\s+/g, " ").trim() ?? "";

/** The words on it, without what's only for the eye, such as its key, and without what stands aside, which is its value. */
function wordsOn(e: Element): string {
  return [...e.childNodes].map((n) => (n instanceof Element ? (n.matches("[aria-hidden=true], [aria-hidden=''], [data-aside], kbd") ? "" : wordsOn(n)) : n.nodeValue)).join("");
}

function nameOf(e: Element) {
  const by = e.getAttribute("aria-labelledby")?.split(" ").map((id) => document.getElementById(id)?.textContent).join(" ");
  const own = plain(by) || plain(e.getAttribute("aria-label"));
  if (own || !e.matches(CONTROL)) return own;
  return plain(e.matches("input, select, textarea") ? (e as HTMLInputElement).labels?.[0]?.textContent : wordsOn(e));
}

function valueOf(e: Element) {
  const said = e.getAttribute("data-value") ?? (e.matches("[role=slider]") ? e.getAttribute("aria-valuetext") : null);
  return plain(said ?? (e instanceof HTMLSelectElement ? e.selectedOptions[0]?.textContent : undefined));
}

export interface About { name: string; value: string; hint: string; gives?: boolean } // `gives`: the value goes first when there's little room
export const NOTHING: About = { name: "", value: "", hint: "" };

/** `at`: what the pointer is on, or the keyboard has reached. */
export function about(at: Element): About {
  const subject = at.closest(CONTROL) ?? at.closest(AROUND)?.querySelector("[role=slider]") ?? at.closest(HINTED);
  if (!subject) return NOTHING;
  const hinted = at.closest(HINTED) ?? subject.closest(HINTED);
  let name = nameOf(subject), hint = plain(hinted?.getAttribute("data-hint"));
  const reading = plain(subject.getAttribute("data-reading")), value = valueOf(subject) || reading;
  // Each thing once.
  if (hint && [":", ",", "."].some((then) => name.endsWith(`${then} ${hint}`))) name = name.slice(0, -hint.length - 2);
  if (value && hint.startsWith(value)) hint = hint.slice(value.length).replace(/^[,.:]?\s*/, "");
  if (name && hint.startsWith(`${name}: `)) hint = hint.charAt(name.length + 2).toUpperCase() + hint.slice(name.length + 3);
  if (hint === name || hint === value) hint = "";
  return { name, value: value === name ? "" : value, hint, ...(reading && { gives: true }) };
}
