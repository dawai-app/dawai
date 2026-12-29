// Looks at many pages side by side: each is readable, reached by keyboard, and nothing goes wrong in it.
import assert from "node:assert/strict";
import type { TestContext } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, type theGallery } from "./open.ts";

// These begin like any other song, and change a moment later. Looked at before that, buttons would go off halfway through.
const LATER: Record<string, string | RegExp> = { later: "Restart to hear", "agent-started": /started the music\.$/, "agent-stopped": /stopped the music\.$/, "song-ended": "The song has ended.", "song-silent": "Stopped after 5 minutes without sound.", stopped: "dawai has stopped", away: "Can’t reach dawai", lost: "Reconnecting to the sound…", fault: "The song can’t be changed any more, because of a fault in dawai", other: "dawai was updated while it was running" };
// Keep's box and the ramp's refusals are reached by pressing, so each is looked at once what it says is there.
export const SHOWS: Record<string, string> = {
  "keep-box": "Replaces 3 clips", "keep-elsewhere": "Bars 33–48", "keep-five": "Only 5 bars were played", "keep-jumped": "The song jumped", "keep-whole": "Use whole bars", "keep-remembered": "Only 305",
  "keep-moss": "Not changed. Moss", "keep-moss-elsewhere": "stay as Moss left them", "keep-gone": "None of those bars", "keep-all": "stay where they are", "keep-newer": "are left out", "keep-newest": "in the middle of its loop", "keep-newest-after": "in the middle of its loop",
  "ramp-range": "Use 0 to 100.", "ramp-there": "already at 90 %", "ramp-held": "Ana has hold", "ramp-over": "Use whole bars",
};

/** Each page has a context of its own, so the browser gives each its own process. How many are there at once is the outer test's
 *  `concurrency`. */
export const everyOne = (gallery: ReturnType<typeof theGallery>, t: TestContext, asks: string[]) => Promise.all(asks.map((ask) => t.test(ask, async () => {
  const { page, faults } = await gallery.open(ask), shows = LATER[new URLSearchParams(ask).get("pretend") ?? ""];
  const reached = SHOWS[new URLSearchParams(ask).get("state") ?? ""];
  if (shows || reached) {
    await page.getByText(shows ?? reached!, { exact: !!shows }).first().waitFor();
    await settled(page);
  }
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  await gallery.done(page);
})));
