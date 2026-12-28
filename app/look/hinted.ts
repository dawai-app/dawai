/** What a control's hint is put on it with, instead of `title`: the bar at the bottom shows it, and no box opens. A screen
 *  reader gets it from the control, unless those words are its name already (`name`). */
export const hinted = (words?: string, name?: string): { "data-hint"?: string; "aria-description"?: string } =>
  !words ? {} : words === name ? { "data-hint": words } : { "data-hint": words, "aria-description": words };
