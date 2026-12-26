// What the window says of a song that's open although a part of it was lost, and of a disk that's nearly full.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Trouble } from "../link/messages.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const END = "What was done after 14:32 on 22 December", FULL = "The disk may be nearly full. Your song is still saved. Make some room soon.";
const open = () => gallery.open("view=Song&pretend=damaged");
const all = (page: Page) => page.locator(".notice").evaluateAll((all) => all.map((e) => e.textContent!));
const close = (page: Page, text: string) => page.locator(".notice", { hasText: text }).getByRole("button", { name: "Close" }).click();
const gone = (page: Page, text: string) => page.locator(".notice", { hasText: text }).waitFor({ state: "detached" });

test("a damaged history: what's missing, that the rest is here, and the nearly full disk below it", async () => {
  const { page } = await open();
  await says(page, `${END}`);
  await says(page, FULL);
  const [first, second, ...more] = await all(page);
  assert.match(first!, /can’t be read, and is missing\. The rest is here\. What couldn’t be read is kept in the song’s folder\./);
  assert.ok(second!.startsWith(FULL));
  assert.deepEqual(more, []);
  for (const width of [1440, 1080]) {
    await page.setViewportSize({ width, height: 700 });
    await settled(page);
    assert.deepEqual(await problems(page), [], `at ${width}`);
  }
});

test("closed, it stays closed when the connection comes back, until dawai says it anew", async () => {
  const { page } = await open();
  await says(page, FULL);
  await close(page, END);
  await gone(page, END);
  // Another one is told by then, so what came with the connection has been read.
  await pretend(page, (p) => { p.troubles = [...p.troubles, { what: "not_remembered" }]; p.cut(); });
  await says(page, "Next time, dawai may open another song than this one");
  assert.deepEqual((await all(page)).map((text) => text.slice(0, 9)), [FULL.slice(0, 9), "Next time"]);
  // dawai has started again, and it's still so. That's said too, and what's missing isn't left out for it.
  await pretend(page, (p) => p.restart([...p.song.values()]));
  await says(page, END);
  await says(page, FULL);
  const now = await all(page), at = (text: string) => now.findIndex((t) => t.startsWith(text));
  assert.ok(at(END) >= 0 && at(END) < at(FULL), "the most serious first");
  assert.equal(at("Next time"), -1, "it waits for its turn");
  await close(page, END);
  await says(page, "Next time, dawai may open another song than this one");
});

test("the notice about a nearly full disk goes once that's over, and comes back only if it's so again", async () => {
  const { page } = await open(), tell = (troubles: Trouble[]) => page.evaluate((troubles) => { const { pretend: p } = window as unknown as { pretend: { troubles: Trouble[]; say(m: object): void } }; p.troubles = troubles; p.say({ is: "troubles", troubles }); }, troubles);
  await says(page, FULL);
  await tell([{ what: "end_lost" }]);
  await gone(page, FULL);
  assert.equal((await all(page)).length, 1, "the other stays");
  await tell([{ what: "end_lost" }, { what: "nearly_full" }]);
  await says(page, FULL);
  await close(page, FULL);
  await gone(page, FULL);
  await tell([{ what: "end_lost" }, { what: "nearly_full" }, { what: "cant_tell_who_has_it" }]);
  await says(page, "This disk can’t tell whether a song is open somewhere else.");
  await frames(page);
  assert.equal(await page.locator(".notice", { hasText: FULL }).count(), 0, "not said again");
});
