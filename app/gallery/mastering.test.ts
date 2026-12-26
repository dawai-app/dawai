// Loudness and the limiter at the top of the Master tab, against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, type Its } from "./pretending.ts";
import { mastered, small } from "../link/songs.ts";
import type { Id } from "../link/records.ts";

const gallery = theGallery(), { limiter } = mastered();
const open = async (scene: string) => {
  const shown = await gallery.open(`view=Song&pretend${scene}`);
  await shown.page.getByRole("tab", { name: "Master" }).click();
  await shown.page.getByRole("heading", { name: "Loudness" }).waitFor();
  return shown;
};
const heard = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [JSON.stringify(m.steps)] : m.is === "turn" || m.is === "let_go" ? [`${m.set} ${m.field}`] : [])));
/** dawai measures the whole song, and it's this loud. */
const measured = async (page: Page, loudness: number) => {
  await page.getByRole("button", { name: "Measure", exact: true }).click();
  await page.getByRole("progressbar", { name: "Measuring" }).waitFor();
  await page.evaluate((loudness) => {
    const { pretend } = window as unknown as Its, now = pretend.measured!;
    pretend.measuring({ ...now, how: "done", found: { loudness, peak: -1, over: 0, balance: [null, null, null, null, null, null], tracks: [] } });
  }, loudness);
};

test("the aim is the song's, the whole song is told against it, and the knobs are the limiter's own", async () => {
  const { page, faults } = await open("=master"), part = page.locator(".mastering"), aim = part.getByRole("combobox", { name: "Aim for" });
  await part.getByText("Not measured yet").waitFor();
  assert.deepEqual(await problems(page), []);

  await aim.selectOption("−9 LUFS, club");
  await answered(page);
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ set: "song", field: "aim", now: -9 }]));
  await measured(page, -10.8);
  await part.getByText("−10.8 LUFS").waitFor();
  await part.getByText("1.8 below the aim").waitFor();
  // A new aim sounds no different, so the measurement still counts.
  await aim.selectOption("Another number");
  const own = part.getByRole("textbox", { name: "Loudness to aim for" });
  await own.fill("-11.5");
  await own.press("Enter");
  await answered(page);
  await part.getByText("0.7 above the aim").waitFor();
  assert.equal(await aim.inputValue(), "Another number");
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ set: "song", field: "aim", now: -11.5 }]));
  await own.fill("3");
  await own.press("Enter");
  await part.getByText("A number from −60 to 0.").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);

  await part.getByRole("slider", { name: "Push" }).focus();
  await page.keyboard.press("ArrowUp");
  await part.getByRole("slider", { name: "Ceiling" }).focus();
  await page.keyboard.press("ArrowDown");
  // A knob lets go a moment after its last key.
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "let_go").length === 2);
  await answered(page);
  // How many messages a key sends is the knob's business: what matters is which box and settings.
  assert.deepEqual([...new Set((await heard(page)).filter((h) => h.startsWith(limiter)))], [`${limiter} set.push`, `${limiter} set.ceiling`]);
  await part.getByText("before a change").waitFor();
  await part.getByRole("radio", { name: "Off" }).click();
  await part.locator(".knob [role=slider][aria-disabled=true]").first().waitFor();
  await answered(page);
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ set: limiter, field: "on", now: false }]));
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("with no limiter it says so, and Add a limiter puts one after Master's level", async () => {
  const { page, faults } = await open(""), part = page.locator(".mastering"), song = small().song;
  const level = song.find((t) => t.kind === "node" && t.in === "main" && t.is === "level")!.id as Id;
  await part.getByText("There’s no limiter on Master, so loud moments can clip.").waitFor();
  assert.deepEqual(await problems(page), []);
  await part.getByRole("button", { name: "Add a limiter" }).click();
  await answered(page);
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ do: "add_node", as: "?node", is: "limiter", after: level }]));
  // dawai then says which box that is.
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its;
    const made = [...pretend.song.values()].find((t) => t.kind === "node" && t.in === "main" && t.is === "limiter")!;
    pretend.louderIs({ set: made.id as never, field: "set.push" });
  });
  await part.getByRole("slider", { name: "Push" }).waitFor();
  assert.equal(await part.getByRole("button", { name: "Add a limiter" }).count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
