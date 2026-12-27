// Loudness at the top of the Master tab, and the limiter in Master's Sound tab, against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";
import type { FindingPush, FoundPush, Measuring } from "../link/messages.ts";
import { small } from "../link/songs.ts";
import type { Id } from "../link/records.ts";

const gallery = theGallery();
/** `view`: Master’s sound is reached from Clips and Sound, not from Song. */
const open = async (scene: string, view = "Song") => {
  const shown = await gallery.open(`view=${view}&pretend${scene}`);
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
    const { pretend } = window as unknown as Its, now = pretend.measured as Measuring;
    pretend.measuring({ ...now, how: "done", found: { loudness, peak: -1, over: 0, balance: [null, null, null, null, null, null], tracks: [] } });
  }, loudness);
};

/** The limiter's own box, in Master's Sound tab beside the panel. */
const shows = async (page: Page) => {
  await page.getByRole("button", { name: "Master: show its sound" }).click();
  await page.locator(".editor").getByRole("tab", { name: "Sound", exact: true }).click();
  await page.locator(".editor .patch").waitFor();
  return page.locator(".editor .patch");
};

test("the aim is the song's, the whole song is told against it, and the limiter is in the Sound tab alone", async () => {
  const { page, faults } = await open("=master"), part = page.locator(".mastering"), aim = part.getByRole("combobox", { name: "Target" });
  await part.getByText("Not measured yet").waitFor();
  assert.deepEqual(await problems(page), []);

  await aim.selectOption("−9 LUFS, club");
  await answered(page);
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ set: "song", field: "aim", now: -9 }]));
  await measured(page, -10.8);
  await part.getByText("−10.8 LUFS").waitFor();
  await part.getByText("1.8 below target").waitFor();
  // A new aim sounds no different, so the measurement still counts.
  await aim.selectOption("Another number");
  const own = part.getByRole("textbox", { name: "Target loudness" });
  await own.fill("-11.5");
  await own.press("Enter");
  await answered(page);
  await part.getByText("0.7 above target").waitFor();
  assert.equal(await aim.inputValue(), "Another number");
  assert.equal((await heard(page)).at(-1), JSON.stringify([{ set: "song", field: "aim", now: -11.5 }]));
  await own.fill("3");
  await own.press("Enter");
  await part.getByText("A number from −60 to 0.").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);

  assert.equal(await part.getByRole("slider").count(), 0, "no knobs here");
  assert.equal(await part.getByRole("radio").count(), 0, "and no On or Off");
  assert.equal(await part.getByRole("heading", { name: "Limiter" }).count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("nothing in the Master tab is wider than the panel, with a target set", async () => {
  const { page, faults } = await open("=master"), part = page.locator(".mastering");
  await part.getByRole("combobox", { name: "Target" }).selectOption("−14 LUFS, streaming");
  await answered(page);
  for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
    await page.setViewportSize({ width, height });
    await page.getByRole("button", { name: "Export stems…" }).waitFor();
    await settled(page);
    const past = await page.locator(".side > .scrolls").evaluate((panel) => {
      const end = panel.getBoundingClientRect().right - parseFloat(getComputedStyle(panel).paddingRight);
      return [...panel.querySelectorAll("*")].filter((e) => e.getBoundingClientRect().width > 1 && e.getBoundingClientRect().right > end + 0.5).map((e) => `${e.tagName} ${e.getAttribute("class") ?? ""} ${e.textContent}`);
    });
    assert.deepEqual(past, [], `${width} wide`);
  }
  assert.deepEqual(faults, []);
});

const START = "Match −9 LUFS", FINDING = "Finding Push for −9";
const sets = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "set_push").length);
/** Asks for −9 and presses the button. dawai is then at the second try. */
const finding = async (page: Page) => {
  await page.locator(".mastering").getByRole("combobox", { name: "Target" }).selectOption("−9 LUFS, club");
  await page.getByRole("button", { name: START }).click();
  await page.getByRole("progressbar", { name: FINDING }).waitFor();
  await answered(page);
  await page.evaluate(() => { const { pretend } = window as unknown as Its; pretend.measuring({ ...(pretend.measured as FindingPush), how: "going", try: 2, done: 0.4 } as FindingPush); });
  await page.getByText("try 2").waitFor();
};
const finds = (page: Page, found: FoundPush) => page.evaluate((found) => { const { pretend } = window as unknown as Its; pretend.measuring({ ...(pretend.measured as FindingPush), how: "found", found } as FindingPush); }, found);

test("Match finds the Push for the aim, sets it as one edit, and says how near it got", async () => {
  const { page, faults } = await open("=master", "Clips"), part = page.locator(".mastering"), push = (await shows(page)).getByRole("slider", { name: "Push" }), notice = page.locator(".notice");
  assert.equal(await part.getByRole("button", { name: /^Match / }).count(), 0, "there's no aim yet");
  const was = await push.getAttribute("aria-valuetext");
  await finding(page);
  assert.equal(await page.getByRole("button", { name: "Measure", exact: true }).isDisabled(), true, "one at a time");
  assert.equal(await sets(page), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await finds(page, { push: 4.3, loudness: -9.04, reached: true });
  await says(page, "Push is +4.3 dB now. The song reaches −9.0 LUFS.");
  await answered(page);
  assert.equal(await sets(page), 1);
  assert.match((await push.getAttribute("aria-valuetext"))!, /4\.3/);
  await notice.getByRole("button", { name: "Undo" }).click();
  await answered(page);
  assert.equal(await push.getAttribute("aria-valuetext"), was);

  assert.equal(await part.getByRole("button", { name: START }).getAttribute("title"), "Turns Push on the Limiter.");
  await finding(page);
  await finds(page, { push: 24, loudness: -9.8, reached: false, end: "up" });
  await says(page, "With Push all the way up, the song reaches −9.8 LUFS, not −9.");
  await answered(page);
  await part.getByRole("button", { name: START }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Push isn't set once it's cancelled, or if the song has changed meanwhile", async () => {
  const { page, faults } = await open("=master", "Clips"), patch = await shows(page), push = patch.getByRole("slider", { name: "Push" }), was = await push.getAttribute("aria-valuetext");
  await finding(page);
  // The keyboard goes from the button to Cancel, and back.
  const held = (name: string) => page.getByRole("button", { name }).evaluate((e) => e === document.activeElement);
  assert.equal(await held(`Cancel: ${FINDING}`), true);
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: START }).waitFor();
  assert.equal(await held(START), true);
  await answered(page);
  assert.equal(await sets(page), 0);
  assert.equal(await page.locator(".notice").count(), 0, "the person knows");

  await finding(page);
  await patch.getByRole("button", { name: "Limiter", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Switch off" }).click();
  // The button stays away until dawai has looked.
  await patch.getByRole("button", { name: "Limiter, Off" }).waitFor();
  await answered(page);
  await finds(page, { push: 4.3, loudness: -9, reached: true });
  await says(page, "Push wasn’t set. The song has changed meanwhile. Try again.");
  await answered(page);
  assert.equal(await push.getAttribute("aria-valuetext"), was);
  const match = page.locator(".mastering").getByRole("button", { name: START, disabled: true });
  await match.waitFor();
  assert.equal(await match.getAttribute("title"), "The Limiter is off.");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("with no limiter it says so, and Add a limiter puts one after Master's level", async () => {
  const { page, faults } = await open(""), part = page.locator(".mastering"), song = small().song;
  const level = song.find((t) => t.kind === "node" && t.in === "main" && t.is === "level")!.id as Id;
  await part.getByText("No limiter on Master, so loud moments can clip.").waitFor();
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
  await part.getByText("No limiter on Master, so loud moments can clip.").waitFor({ state: "detached" });
  assert.equal(await part.getByRole("button", { name: "Add a limiter" }).count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
