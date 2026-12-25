// The mark after the name of a track that an agent just changed, in Song, Clips and Sound.
import assert from "node:assert/strict";
import { test } from "node:test";
import { everyOne } from "./every.ts";
import { settled, theGallery } from "./open.ts";
import { pretend } from "./pretending.ts";

const gallery = theGallery();

test("every view with tracks that were just changed", { concurrency: 3 }, async (t) => { await everyOne(gallery, t, ["view=Song&state=changed", "view=Clips&state=changed", "view=Sound&state=changed"]); });

test("no name moves when a mark comes, a long one gives way, and it's read aloud", async () => {
  await Promise.all([["Song", ".head .track-name"], ["Clips", ".clips .names button"], ["Sound", ".source b"]].map(async ([view, names]) => {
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
    assert.equal(await after.page.locator(`${names} .just-changed`).nth(1).getAttribute("title"), "Moss: made the filter darker, bar 21");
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
