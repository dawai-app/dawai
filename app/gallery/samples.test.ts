// A sample that can't be heard is said in red where it's played, and how far loading is at the bottom.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";
import { sampled } from "../link/songs.ts";
import type { NotLoaded } from "../link/messages.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery(), s = sampled();
const tell = (page: Page, all: NotLoaded[]) => page.evaluate((all) => { const p = (window as unknown as Its).pretend; p.notLoaded = all; p.say({ is: "not_loaded", not_loaded: all }); }, all);
const gone: NotLoaded[] = [{ sample: s.hat, how: "missing" }, { sample: s.voice, how: "cant_be_read", why: "This file is damaged." }];

test("missing, loading and back, in every view, and nothing else moves", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=samples");
  await page.setViewportSize({ width: 1080, height: 720 });
  const lane = page.locator(`[data-lane="${s.drums.track}"]`), drawn = lane.getByRole("img"), box = page.locator(`[data-box-id="${s.drums.box}"] .node`);
  const where = () => page.locator(`[data-lane], .topbar`).evaluateAll((all) => all.map((e) => JSON.stringify(e.getBoundingClientRect())));
  await drawn.and(page.getByLabel(/Drums on the timeline: Drums beat$/)).waitFor();
  const before = await where();

  await tell(page, gone);
  await page.getByRole("img", { name: /Drums on the timeline: Drums beat: 1 sample missing\. “Hat\.wav” is missing/ }).waitFor();
  await page.getByRole("img", { name: /Vox on the timeline: Vox beat: Sample can’t be read\. “Voice\.wav” can’t be read: This file is damaged\./ }).waitFor();
  assert.deepEqual(await where(), before, "nothing moved");
  const at = (await lane.boundingBox())!;
  await page.mouse.move(at.x + 20, at.y + at.height / 2);
  await page.waitForFunction((track) => document.querySelector<HTMLElement>(`[data-lane="${track}"]`)!.dataset.hint === "Drums beat: “Hat.wav” is missing", s.drums.track);
  assert.equal(await page.locator(".notice").count(), 0, "a missing sample is no loading");
  assert.deepEqual(await problems(page), []);

  await page.keyboard.press("2");
  await page.getByRole("button", { name: /^Drums beat, Drums, .*1 sample missing, “Hat\.wav” is missing$/ }).waitFor();
  await page.getByRole("button", { name: /^Vox beat, Vox, .*Sample can’t be read, “Voice\.wav” can’t be read: This file is damaged\.$/ }).waitFor();
  assert.deepEqual(await problems(page), []);

  await page.keyboard.press("3");
  await wholeSong(page);
  const red = page.getByRole("button", { name: "Sampler, Sampler, 1 sample missing. “Hat.wav” is missing", exact: true });
  await red.waitFor();
  assert.match((await box.getAttribute("class"))!, /\bfailed\b/);
  assert.match((await page.locator(`[data-box-id="${s.vox.box}"] .node`).getAttribute("class"))!, /\bfailed\b/, "also where the word isn't “missing”");
  assert.deepEqual(await problems(page), []);

  // Loading isn't red, and the notice says how far it is: missing ones count as done.
  await page.keyboard.press("1");
  await tell(page, [{ sample: s.kick, how: "loading" }, { sample: s.snare, how: "loading" }, ...gone]);
  await says(page, "Loading samples: 2 of 4");
  assert.equal(await page.getByRole("progressbar", { name: "Loading samples: 2 of 4" }).getAttribute("aria-valuenow"), "50");
  assert.equal(await page.locator(".notices .aloud").textContent(), "Loading samples");
  assert.equal(await page.locator(".notice button").count(), 0, "nothing closes it");
  assert.deepEqual(await problems(page), []);
  await tell(page, [{ sample: s.snare, how: "loading" }, ...gone]);
  await says(page, "Loading samples: 3 of 4");
  await tell(page, [{ sample: s.voice, how: "loading" }]);
  await page.getByRole("img", { name: /Vox on the timeline: Vox beat: Loading/ }).waitFor();
  assert.deepEqual(await problems(page), []);

  // All there after all: the red and the notice go by themselves.
  await tell(page, []);
  await drawn.and(page.getByLabel(/Drums on the timeline: Drums beat$/)).waitFor();
  await page.locator(".notice").waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await where(), before);
  await page.keyboard.press("3");
  await wholeSong(page);
  await page.getByRole("button", { name: "Sampler, Sampler", exact: true }).first().waitFor();
  assert.equal(await page.locator(".node.failed").count(), 0);
  assert.deepEqual(faults, []);
});

test("samples that load before it could be read show no notice", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=samples");
  await page.getByRole("img", { name: /Drums on the timeline/ }).waitFor();
  const seen = await pretend(page, async (p) => {
    let came = false;
    const watch = new MutationObserver(() => { came ||= !!document.querySelector(".notice"); });
    watch.observe(document.body, { childList: true, subtree: true });
    p.say({ is: "not_loaded", not_loaded: [{ sample: "a105" as never, how: "loading" }] });
    await new Promise((done) => setTimeout(done, 100));
    p.say({ is: "not_loaded", not_loaded: [] });
    await new Promise((done) => setTimeout(done, 700));
    watch.disconnect();
    return came;
  });
  assert.equal(seen, false);
  assert.deepEqual(faults, []);
});
