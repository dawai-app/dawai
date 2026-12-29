// Export in the Loudness panel, against a program that stands in for dawai: what's asked for is what the form says, and each
// file's end is said.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Step } from "../link/messages.ts";
import type { Id } from "../link/records.ts";
import { loudness, answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await loudness(shown.page);
  return shown;
};
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "export" || m.is === "cancel_export"));
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

test("the form sends what it says, and Cancel stops the file", async () => {
  const { page, faults } = await open();
  await button(page, "Export WAV…").click();
  await page.getByLabel("Bars", { exact: true }).selectOption("Some bars");
  await page.getByLabel("From bar").fill("5");
  await page.getByLabel("To the end of bar").fill("3");
  await page.getByText("That’s before the first bar.").waitFor();
  await button(page, "Export").click();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  await page.getByLabel("To the end of bar").fill("8");
  await page.getByLabel("Bits").selectOption("16-bit");
  await page.getByLabel("Sample rate").selectOption("44.1 kHz");
  await page.getByLabel("File name").fill("Night take");
  assert.deepEqual(await problems(page), []);
  await button(page, "Export").click();
  await page.getByRole("progressbar", { name: "Night take.wav" }).waitFor();
  await button(page, "Cancel: Night take.wav").click();
  await page.getByRole("progressbar").waitFor({ state: "detached" });
  const [sent, cancel] = await asked(page);
  const { ask: _, ...what } = sent as { ask: number };
  assert.deepEqual(what, { is: "export", depth: "16-bit", rate: 44100, name: "Night take", bars: { first: 5, last: 8 } });
  assert.equal((cancel as { export: number }).export, 1);
  assert.deepEqual(faults, []);
});

test("an export that fails says so, and Try again asks for the same", async () => {
  const { page, faults } = await open();
  await button(page, "Export stems…").click();
  await page.locator(".export-form .buttons .main").click();
  await page.getByRole("progressbar").waitFor();
  await page.evaluate(() => (window as unknown as Its).pretend.exporting([{ export: 1, name: "Song stems", by: "p1", how: "failed", why: "the disk is full" }]));
  await page.getByRole("alert").getByText("Export failed.").waitFor();
  assert.deepEqual(await problems(page), []);
  await button(page, "Try again").click();
  await page.getByRole("progressbar").waitFor();
  const [a, b] = await asked(page) as { ask: number }[];
  assert.deepEqual({ ...b, ask: 0 }, { ...a, ask: 0 });
  assert.deepEqual(faults, []);
});

test("a finished file says what happened to it, also somebody else's", async () => {
  const { page, faults } = await open();
  await page.evaluate(() => (window as unknown as Its).pretend.exporting([
    { export: 1, name: "Song 2.wav", by: "a2", by_name: "Moss", bars: { first: 17, last: 32 }, how: "done", seconds: 126.4, over: 412, silent: [{ first: 17, last: 18 }] },
    { export: 2, name: "Song 3.wav", by: "p1", off: ["Bass cutoff", "Lead level"], moved: ["Energy"], how: "done", seconds: 4, over: 0 },
  ]));
  await page.getByText("0:04. Automation was off on Bass cutoff and Lead level. The file follows it. Energy had been moved while playing. The file has it as the song does. In Exports, with your songs.").waitFor();
  await page.getByText("Moss: Song 2.wav", { exact: true }).waitFor();
  await page.getByText("2:06. Bars 17–18 are silent. Bars 17–32 loop, with no tail. 412 samples went over 0 dB and were clipped. In Exports, with your songs.").waitFor();
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/finder.png` });
  await button(page, "Show in Finder: Moss: Song 2.wav").click();
  await answered(page); // or the refusal below can be this press's
  const { ask: _, ...shows } = (await page.evaluate(() => (window as unknown as Its).pretend.heard.at(-1))) as { ask: number };
  assert.deepEqual(shows, { is: "show_export", export: 1 });
  const row = page.getByRole("listitem").filter({ hasText: "Moss: Song 2.wav" });
  assert.equal(await row.getByRole("alert").count(), 0);
  await pretend(page, (p) => { p.refusal = { wrong: "“Song 2.wav” isn't in Exports any more. It may have been moved, renamed or deleted." }; });
  await button(page, "Show in Finder: Moss: Song 2.wav").click();
  await row.getByText("“Song 2.wav” isn’t in Exports any more. It may have been moved, renamed or deleted.").waitFor();
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/gone.png` });
  await button(page, "Close: Moss: Song 2.wav").click();
  await page.getByText("Moss: Song 2.wav", { exact: true }).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("the form says what the file will have otherwise than what's heard, and stops once it's given back", async () => {
  const { page, faults } = await open(), off = page.locator(".export-form").getByText(/^Automation is off on/), moved = page.locator(".export-form").getByText(/^Energy was moved/), back = page.locator(".export-form").getByRole("button", { name: "Re-enable automation", exact: true });
  const described = () => page.locator(".export-form .main").evaluate((e) => (e.getAttribute("aria-describedby") ?? "").split(" ").flatMap((id) => document.getElementById(id)?.textContent ?? []).join(" "));
  const focused = () => page.evaluate(() => document.activeElement?.textContent);
  await button(page, "Export WAV…").click();
  assert.deepEqual([await off.count(), await moved.count(), await back.count(), await described()], [0, 0, 0, ""]);
  // Moss's ramps: on the levels of three tracks and Master and on a cutoff, which have automation, and on Energy, which has none.
  await pretend(page, (p) => {
    const all = [...p.song.values()].flatMap((t) => (t.kind === "node" ? [t] : []));
    const levels = all.filter((n) => n.is === "level"), main = levels.filter((n) => n.in === "main"), cutoff = all.filter((n) => n.is === "filter").slice(0, 1), five = [...levels.filter((n) => n.in !== "main").slice(0, 3), ...cutoff, ...main];
    const ramp = { by: "a2", does: "ramp", ends: 0 } as const, energy = all.find((n) => n.is === "macro" && n.name === "Energy")!;
    p.say({ is: "taken", taken: (p.taken = five.map((n) => ({ ...ramp, set: n.id as Id, field: n.is === "filter" ? "set.cutoff" : "set.level", back: "curve" as const, file: "curve" as const }))) });
    p.say({ is: "taken", taken: (p.taken = [...p.taken, { ...ramp, set: energy.id as Id, field: "set.value", back: "song", file: "song" }]) });
  });
  await moved.waitFor();
  assert.equal(await moved.innerText(), "Energy was moved while playing, and that isn’t in the song. The file has 35 %.");
  assert.match(await off.innerText(), /^Automation is off on \S+ level, \S+ level and 3 more, but the file follows it\. Re-enable it to hear what the file will have\./);
  assert.match((await described())!, /^Automation is off on .+ 35 %\.$/);
  assert.match(await page.locator(".export > .unseen").innerText(), /^Automation is off on .+ 35 %\.$/, "it's read out when it changes");
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/five.png` });
  await button(page, "3 more").press("Enter");
  assert.match(await off.innerText(), / and Master level, but/);
  assert.equal(await focused(), "Export");
  await back.press("Enter");
  await back.waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await focused(), "Export");
  assert.equal(await described(), "Energy was moved while playing, and that isn’t in the song. The file has 35 %.");
  await page.evaluate(() => { const p = (window as unknown as Its).pretend; p.say({ is: "taken", taken: (p.taken = []) }); });
  await settled(page);
  assert.deepEqual([await moved.count(), await described()], [0, ""]);
  assert.deepEqual(faults, []);
});

test("the form for stems doesn't name what's Master's", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => {
    const levels = [...p.song.values()].flatMap((t) => (t.kind === "node" && t.is === "level" ? [t] : [])), main = levels.find((n) => n.in === "main")!, one = levels.find((n) => n.in !== "main")!;
    p.say({ is: "taken", taken: (p.taken = [one, main].map((n) => ({ set: n.id as Id, field: "set.level", by: "a2", does: "ramp", ends: 0, back: "curve", file: "curve" }))) });
  });
  await button(page, "Export stems…").click();
  await page.getByText(/^Automation is off on \S+ level, but the file follows it\./).waitFor();
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/stems.png` });
  await page.locator(".export-form .buttons .quiet").click();
  await button(page, "Export WAV…").click();
  await page.getByText(/^Automation is off on \S+ level and Master level, but/).waitFor();
  assert.deepEqual(faults, []);
});

test("the form names the running players that these bars leave out, and the Done row those that ran", async () => {
  const { page, faults } = await open(), says = page.locator(".export-form p", { hasText: "running" });
  // Two on clips in bars 1 to 4 and 5 to 8, one on Master's level and one on the song.
  await pretend(page, (p) => {
    const main = [...p.song.values()].find((t) => t.kind === "node" && t.is === "level" && t.in === "main")!, clip = [...p.song.values()].find((t) => t.kind === "clip")!;
    const made = [["y901", "Gaps", clip.id, { from: 0, to: 16 }], ["y902", "Fills", clip.id, { from: 16, to: 32 }], ["y903", "Swell", main.id, true], ["y904", "Drift", "song", true]] as const;
    p.by("a2", ...made.map(([id, name, on]): Step => ({ make: { id: id as Id, kind: "player", name, on, code: "", seed: 1, by: "Moss", ...(name === "Swell" && { setting: "level" }) } }) as Step));
    p.say({ is: "players", players: (p.players = made.map(([, name, , left_out]) => ({ player: [...p.song.values()].find((t) => t.kind === "player" && t.name === name)!.id as Id, state: "running" as const, by: "a2", left_out }))) });
  });
  await button(page, "Export WAV…").click();
  const end = " are running. The file only has what they give where you’ve captured it. To have them there, use “Capture” first.";
  await says.waitFor();
  assert.equal(await says.innerText(), "Gaps, Fills and 2 more" + end);
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/players.png` });
  await page.getByLabel("Bars", { exact: true }).selectOption("Some bars");
  await page.getByLabel("From bar").fill("5");
  await page.getByLabel("To the end of bar").fill("6");
  await settled(page);
  assert.equal(await says.innerText(), "Fills, Swell and Drift" + end);
  await page.locator(".export-form .buttons .quiet").click();
  await button(page, "Export stems…").click();
  assert.equal(await says.innerText(), "Gaps, Fills and Drift" + end, "Master isn't in stems");
  await pretend(page, (p) => {
    p.say({ is: "players", players: (p.players = p.players.map(({ player }, i) => (i ? { player, state: "stopped" } : { player, state: "running", by: "a2", left_out: { from: 0, to: 16 } }))) });
    p.exporting([{ export: 1, name: "Song.wav", by: "p1", players: ["Gaps"], how: "done", seconds: 4, over: 0 }]);
  });
  await page.getByText("0:04. Gaps was running. The file only has what it gave where that was captured. Use “Capture”, then export again to have it there. In Exports, with your songs.").waitFor();
  assert.equal(await says.innerText(), "Gaps is running. The file only has what it gives where you’ve captured it. To have it there, use “Capture” first.");
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/done.png` });
  await page.evaluate(() => { const p = (window as unknown as Its).pretend; p.say({ is: "players", players: (p.players = []) }); });
  await settled(page);
  assert.equal(await says.count(), 0);
  assert.deepEqual(faults, []);
});

const mac = async () => {
  const shown = await gallery.open("view=Song&pretend&mac");
  await shown.page.setViewportSize({ width: 1080, height: 800 });
  await loudness(shown.page);
  return shown;
};
const sent = async (page: Page) => (await asked(page)).map((m) => (m as { folder?: number }).folder);
const LONG = "Bounces for the band, second week of rehearsals";

test("exports go to the folder that was chosen, until Use Exports", async () => {
  const { page, faults } = await mac();
  const choose = button(page, "Choose a folder to save in"), folder = page.locator(".export-form .folder"), back = button(page, "Use Exports");
  const focused = () => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));
  await button(page, "Export stems…").click();
  assert.equal(await folder.getAttribute("data-hint"), "In the folder with your songs.");
  assert.equal(await back.count(), 0);
  // Cancelled, nothing changes.
  await pretend(page, (p) => { p.dialog = {}; });
  await choose.click();
  await settled(page);
  assert.deepEqual([await folder.innerText(), await focused()], ["Exports", "Choose a folder to save in"]);
  // Refused, dawai's words are under the line.
  await pretend(page, (p) => { p.dialog = { wrong: "dawai can't write there", fix: "Choose another folder" }; });
  await choose.click();
  await page.locator(".export-form").getByRole("alert").getByText("dawai can’t write there. Choose another folder.").waitFor();
  assert.equal(await folder.innerText(), "Exports");
  await page.evaluate((name) => { (window as unknown as Its).pretend.dialog = { name }; }, LONG);
  await choose.click();
  await back.waitFor();
  assert.deepEqual([await folder.innerText(), await folder.getAttribute("data-hint"), await focused()], [LONG, LONG, "Choose a folder to save in"]);
  assert.equal(await page.locator(".export > .unseen").innerText(), `Save in ${LONG}.`);
  assert.equal(await page.locator(".export-form").getByRole("alert").count(), 0);
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/chosen.png` });
  // Kept for the other form.
  await page.locator(".export-form .buttons .quiet").click();
  await button(page, "Export WAV…").click();
  assert.equal(await folder.innerText(), LONG);
  await button(page, "Export").click();
  await page.getByRole("progressbar").waitFor();
  await pretend(page, (p) => p.exporting([{ export: 1, name: "Song.wav", by: "p1", folder: "Bounces", how: "done", seconds: 4, over: 0 }]));
  await page.getByText("0:04. In Bounces.").waitFor();
  // Also in another song.
  await pretend(page, (p) => { p.opens("Night song"); });
  await page.waitForFunction(() => document.title === "Night song"); // it closes the form, so wait until it's there
  await answered(page);
  await loudness(page);
  // And for the next one, until Use Exports.
  await button(page, "Export WAV…").click();
  await back.click();
  await back.waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual([await folder.innerText(), await focused()], ["Exports", "Choose a folder to save in"]);
  await button(page, "Export").click();
  await page.getByRole("progressbar").waitFor();
  assert.deepEqual(await sent(page), [1, undefined]);
  assert.deepEqual(faults, []);
});

test("an export whose folder can't be used goes to another only when one is chosen", async () => {
  const { page, faults } = await mac();
  const choose = button(page, "Choose a folder to save in"), folder = page.locator(".export-form .folder");
  await button(page, "Export WAV…").click();
  await choose.click();
  await button(page, "Use Exports").waitFor();
  await button(page, "Export").click();
  await page.getByRole("progressbar").waitFor();
  await pretend(page, (p) => p.exporting([{ export: 1, name: "Song.wav", by: "p1", folder: "Bounces", how: "failed", why: "the chosen folder isn't there any more" }]));
  await page.getByRole("alert").getByText("Export failed.").waitFor();
  assert.deepEqual(await problems(page), []);
  if (process.env.SHOT) await page.locator(".export").screenshot({ path: `${process.env.SHOT}/failed.png` });
  // The form is back at Exports.
  await button(page, "Export WAV…").click();
  assert.equal(await folder.innerText(), "Exports");
  await page.locator(".export-form .buttons .quiet").click();
  await pretend(page, (p) => { p.dialog = {}; });
  await button(page, "Choose folder…").click();
  await answered(page);
  assert.deepEqual(await sent(page), [1]);
  await pretend(page, (p) => { p.dialog = { name: "Backups" }; });
  await button(page, "Choose folder…").click();
  await page.getByRole("progressbar").waitFor();
  assert.deepEqual(await sent(page), [1, 2]);
  assert.equal(await page.getByRole("alert").count(), 0);
  // dawai started again, and knows no folder.
  await pretend(page, (p) => { p.exportFolders = []; });
  await button(page, "Export WAV…").click();
  assert.equal(await folder.innerText(), "Backups");
  await button(page, "Export").click();
  await page.locator(".export-form").getByRole("alert").getByText("That folder isn’t known any more. Choose it again.").waitFor();
  assert.equal(await folder.innerText(), "Exports");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
