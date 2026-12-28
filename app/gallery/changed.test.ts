// The mark after the name of a track that an agent just changed, in Song, Clips and Sound.
import assert from "node:assert/strict";
import { test } from "node:test";
import { everyOne } from "./every.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend } from "./pretending.ts";

const gallery = theGallery();

test("every view with tracks that were just changed", { concurrency: 3 }, async (t) => { await everyOne(gallery, t, ["view=Song&state=changed", "view=Clips&state=changed", "view=Sound&state=changed"]); });

test("no name moves when a mark comes, a long one gives way, and it's read aloud", async () => {
  await Promise.all([["Song", ".head .track-name"], ["Clips", ".clips .names button"], ["Sound", ".graph-rail .track-name"]].map(async ([view, names]) => {
    const places = async (state: string) => {
      const { page } = await gallery.open(`view=${view}&state=${state}`);
      await page.setViewportSize({ width: 1080, height: 900 });
      await settled(page);
      const all = await page.locator(names!).evaluateAll((es) => es.map((e) => {
        const text = document.createRange(), mark = e.querySelector(".just-changed")?.getBoundingClientRect(), box = e.getBoundingClientRect();
        text.selectNodeContents(e.querySelector(".cut") ?? e);
        const at = text.getBoundingClientRect();
        return { words: e.textContent, x: at.x, y: at.y, height: box.height, inside: !mark || (mark.left >= box.left && mark.right <= box.right + 0.5) };
      }));
      return { page, all };
    };
    const [before, after] = await Promise.all([places("usual"), places("changed")]);
    assert.ok(after.all.every((n) => n.inside), `${view}: the mark is never cut`);
    assert.deepEqual(after.all.map(({ x, y, height }) => ({ x, y, height })), before.all.map(({ x, y, height }) => ({ x, y, height })), view);
    assert.equal(await after.page.locator(`${names} .just-changed`).count(), 4);
    assert.ok(await after.page.getByRole("button", { name: /^Bass, just changed by Moss/ }).first().isVisible());
    assert.equal(await after.page.locator(`${names} .just-changed`).nth(1).getAttribute("data-hint"), "Moss: made the filter darker, bar 21");
    await Promise.all([before.page, after.page].map((p) => gallery.done(p)));
  }));
});

test("while paused an agent's change is marked, and it goes when that's undone", async () => {
  const { page } = await gallery.open("view=Song&pretend"), name = page.getByRole("button", { name: "Bass, just changed by Moss" });
  await page.getByRole("button", { name: "Bass", exact: true }).first().waitFor();
  await pretend(page, (p) => {
    const box = [...p.song.values()].find((t) => t.kind === "node" && t.is === "filter")!;
    p.about = [(box as { in: typeof p.about[number] }).in];
    p.by("a2", { set: box.id, field: "set.cutoff", now: 900 });
  });
  await name.waitFor();
  await page.getByRole("button", { name: /^Undo: / }).first().click();
  await name.waitFor({ state: "detached" });
  await gallery.done(page);
});

test("an agent's change to a filter shows on that knob alone, in place of its \"A\", read aloud, and not while a hand is on it", async () => {
  const { page } = await gallery.open("view=Song&pretend&open=bass&tab=sound"), knob = page.getByRole("slider", { name: "Cutoff, just changed by Moss" });
  const mark = page.locator(".knob .by.changed:visible");
  await page.getByRole("slider", { name: "Cutoff" }).waitFor();
  await pretend(page, (p) => {
    const box = [...p.song.values()].find((t) => t.kind === "node" && t.is === "filter")!;
    p.say({ is: "taken", taken: (p.taken = [{ set: box.id, field: "set.cutoff", by: "p1", back: "curve", does: "hand", on: false }]) });
  });
  const off = page.locator(".knob .off-mark:visible");
  await off.waitFor();
  await pretend(page, (p) => {
    const box = [...p.song.values()].find((t) => t.kind === "node" && t.is === "filter")!;
    p.by("a2", { set: box.id, field: "set.cutoff", now: 900 });
  });
  await knob.waitFor();
  assert.deepEqual([await mark.count(), await off.count()], [1, 0]);
  assert.match(await knob.getAttribute("aria-valuetext") ?? "", /automation off/);
  assert.match(await mark.getAttribute("data-hint") ?? "", /^Moss: .+, bar \d+$/);
  assert.equal(await page.getByRole("slider", { name: /just changed/ }).count(), 1);
  assert.deepEqual(await problems(page), []);
  const at = (await knob.boundingBox())!;
  await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
  await page.mouse.down();
  await mark.waitFor({ state: "hidden" });
  assert.equal(await page.getByRole("slider", { name: /just changed/ }).count(), 0);
  await page.mouse.up();
  await gallery.done(page);
});

test("an agent's change to a macro shows on the macro", async () => {
  const { page } = await gallery.open("view=Song&pretend"), macro = page.locator(".pinned .knob");
  await page.getByRole("slider", { name: "Energy" }).waitFor();
  await pretend(page, (p) => {
    const box = [...p.song.values()].find((t) => t.kind === "node" && t.is === "macro")!;
    p.by("a2", { set: box.id, field: "set.value", now: 70 });
  });
  await page.getByRole("slider", { name: "Energy, just changed by Moss" }).waitFor();
  assert.equal(await macro.locator(".by.changed:visible").count(), 1);
  assert.deepEqual(await problems(page), []);
  await gallery.done(page);
});
