/** What a control's hint is put on it with, instead of `title`: the bar at the bottom shows it, and no box opens. A screen
 *  reader gets it from the control, unless those words are its name already (`name`). */
export const hinted = (words?: string, name?: string): { "data-hint"?: string; "aria-description"?: string } =>
  !words ? {} : words === name ? { "data-hint": words } : { "data-hint": words, "aria-description": words };

/** The same on something that's on the page already, for words that change under the pointer. */
export function hintOn(e: Element, words: string | undefined) {
  for (const [name, to] of Object.entries({ "data-hint": words, "aria-description": words })) {
    if (!to) e.removeAttribute(name);
    else if (e.getAttribute(name) !== to) e.setAttribute(name, to);
  }
}
