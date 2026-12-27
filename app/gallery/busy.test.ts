// What the window says while the Mac can hardly keep up with the song, and of a file that there's no memory for.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Busy } from "../link/messages.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const HELPS = "It helps to switch off an effect, or to close other apps.";
const notice = (page: Page) => page.locator(".notice", { hasText: /keep up|breaking up/ });
const words = (page: Page) => notice(page).locator("span").first().innerText();
const tell = (page: Page, busy: Busy | null) => page.evaluate((busy) => { const { pretend: p } = window as unknown as { pretend: { busy: Busy | null; say(m: object): void } }; p.busy = busy; p.say({ is: "busy", busy }); }, busy);
const tracks = (page: Page) => page.evaluate(() => (window as unknown as { dawai: { known(): { music: { tracks: { id: string; name: string }[] } } } }).dawai.known().music.tracks.map(({ id, name }) => ({ id, name }))) as Promise<{ id: Busy["tracks"][number]; name: string }[]>;

test("it names the tracks that use the most, and shows the sound of the first in the view that's there", async () => {
  for (const view of ["Song", "Clips", "Sound"]) {
    const { page, faults } = await gallery.open(`view=${view}&pretend=busy`);
    await says(page, "Your Mac can hardly keep up.");
    const [first] = await tracks(page);
    assert.match(await words(page), new RegExp(`^Your Mac can hardly keep up\\. “.+” and “Master” use the most\\. ${HELPS}$`));
    await page.setViewportSize({ width: 1080, height: 700 });
    await settled(page);
    assert.deepEqual(await problems(page), [], view);
    await tell(page, { how: "nearly", tracks: [first!.id] });
    await says(page, `“${first!.name}” uses the most.`);
    await notice(page).getByRole("button", { name: `Show ${first!.name}` }).click();
    if (view !== "Sound") await page.getByRole("tab", { name: "Sound", selected: true }).waitFor();
    await page.getByRole("tab", { name: view, selected: true }).first().waitFor();
    assert.equal(await notice(page).count(), 1, "it's still so");
    assert.deepEqual(faults, []);
  }
});

test("closed, it comes back only when it gets worse or was over, and it goes by itself", async () => {
  const { page } = await gallery.open("view=Song&pretend=busy"), [one, two] = await tracks(page);
  await says(page, "Your Mac can hardly keep up.");
  const close = async () => { await notice(page).getByRole("button", { name: "Close" }).click(); await notice(page).waitFor({ state: "detached" }); };
  await close();
  // Another notice is told by the time that this has been read.
  await tell(page, { how: "nearly", tracks: [two!.id] });
  await pretend(page, (p) => p.say({ is: "troubles", troubles: [{ what: "nearly_full" }] }));
  await says(page, "The disk may be nearly full.");
  await frames(page);
  assert.equal(await notice(page).count(), 0, "not said again");
  await tell(page, { how: "breaking", tracks: [one!.id, two!.id] });
  await says(page, "The sound is breaking up, because your Mac can’t keep up.");
  assert.equal(await notice(page).getAttribute("role"), "alert");
  // The sound is fine again, but the song still takes nearly all the time: one that's there says so, and a closed one stays away.
  await tell(page, { how: "nearly", tracks: [one!.id] });
  await says(page, "Your Mac can hardly keep up.");
  assert.notEqual(await notice(page).getAttribute("role"), "alert");
  await tell(page, { how: "breaking", tracks: [one!.id] });
  await says(page, "The sound is breaking up, because your Mac can’t keep up.");
  await close();
  await tell(page, { how: "nearly", tracks: [one!.id] });
  await page.waitForFunction(() => (window as unknown as { dawai: { known(): { busy?: Busy } } }).dawai.known().busy?.how === "nearly");
  await frames(page);
  assert.equal(await notice(page).count(), 0, "it got weaker");
  await tell(page, { how: "breaking", tracks: [one!.id] });
  await says(page, "The sound is breaking up, because your Mac can’t keep up.");
  await tell(page, null);
  await notice(page).waitFor({ state: "detached" });
  // It isn't the song, so no track is named.
  await tell(page, { how: "not_the_song", tracks: [] });
  await says(page, "The sound is breaking up, but this song isn’t too much for your Mac. It can help to close other apps, or to try other headphones or speakers.");
  assert.equal(await notice(page).getByRole("button").count(), 1, "only Close");
  await close();
  await tell(page, null);
  await tell(page, { how: "breaking", tracks: [] });
  await says(page, `The sound is breaking up, because your Mac can’t keep up. ${HELPS}`);
  // With a long name the button is short, and still says which track to who hears it read.
  const long = "Warm analogue pads with a long tail";
  await page.evaluate(([id, now]) => { const { pretend: p } = window as unknown as { pretend: { by(who: string, step: object): void } }; p.by("a2", { set: id, field: "name", now }); }, [one!.id, long]);
  await page.waitForFunction((long) => (window as unknown as { dawai: { known(): { music: { tracks: { name: string }[] } } } }).dawai.known().music.tracks[0]!.name === long, long);
  await tell(page, { how: "breaking", tracks: [one!.id] });
  await says(page, `“${long}” uses the most.`);
  assert.equal(await notice(page).getByRole("button", { name: `Show it: ${long}` }).innerText(), "Show it");
});
