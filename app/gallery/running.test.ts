// While something else moves a setting, its number is what's heard, and pointing at it says where it was left.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import type { Mover } from "../link/messages.ts";
import { frames, knob, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

/** Energy, Bass's level and the cutoff of Bass's filter, moved to these. */
const moves = (page: Page, to?: { energy: number; level: number; cutoff: number }) => page.evaluate((to) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
  const of = (is: string, inside?: string) => all.find((x) => x.is === is && (!inside || x.in === inside))!.id;
  p.place(0, 0, undefined, {}, to && { [all.find((x) => x.name === "Energy")!.id]: { value: to.energy }, [of("level", bass)]: { level: to.level }, ...(all.some((x) => x.name === "Hats") && { [all.find((x) => x.is === "filter" && x.in === all.find((n) => n.name === "Hats")!.id)!.id]: { cutoff: to.cutoff } }) });
}, to);

test("the number follows what's heard, keeps its width, and says where it was left without reading each step", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  const big = page.locator(".knob", { has: knob(page) }), number = big.locator(".reads"), wide = () => big.evaluate((e) => [e.getBoundingClientRect().width, e.querySelector(".reads")!.scrollWidth <= e.clientWidth]);
  const said = () => knob(page).getAttribute("aria-valuetext");
  const shows = (text: string) => page.waitForFunction((text) => document.querySelector(".knob.large .reads")!.textContent === text, text);
  const before = await wide();
  assert.equal(await number.textContent(), "35 %");
  assert.equal(await big.locator(".wave").isVisible(), false);
  await moves(page, { energy: 60, level: -20, cutoff: 820 });
  await shows("60 %");
  assert.equal(await big.locator(".wave").isVisible(), true);
  assert.equal(await said(), "Left at 35 %. Something else is moving it.");
  assert.equal(await knob(page).getAttribute("title"), await said());
  await moves(page, { energy: 72, level: -12.4, cutoff: 820 });
  await shows("72 %");
  assert.equal(await said(), "Left at 35 %. Something else is moving it.", "a step isn't read out");
  assert.deepEqual(await wide(), before);
  const level = page.getByRole("slider", { name: "Bass level" }).first();
  await level.hover();
  await page.waitForFunction(() => [...document.querySelectorAll(".level .bubble")].some((e) => /^-12\.4 dB, left at /.test(e.textContent!)));
  await frames(page);
  assert.deepEqual(await problems(page), []);
  await moves(page);
  await shows("35 %");
  assert.equal(await big.locator(".wave").isVisible(), false);
  assert.equal(await knob(page).getAttribute("title"), null);
  assert.equal(await said(), "35 %");
  assert.deepEqual(faults, []);
});

test("a knob in Sound runs too, settles without end zeros, and a hand that takes it goes on from there", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  const cutoff = page.locator(".patch .knob", { has: page.getByRole("slider", { name: "Cutoff" }) }).nth(1), number = cutoff.locator(".reads");
  await cutoff.waitFor();
  const width = () => cutoff.evaluate((e) => e.getBoundingClientRect().width), before = await width(), stored = await number.textContent();
  const shows = (text: string) => cutoff.evaluate((e, text) => new Promise<void>((done) => { const look = () => (e.querySelector(".reads")!.textContent === text ? done() : requestAnimationFrame(look)); look(); }), text);
  for (const [hz, words, still] of [[82, "82.0 Hz", "82 Hz"], [1200, "1.20 kHz", "1.2 kHz"]] as const) {
    await moves(page, { energy: 35, level: -20, cutoff: hz });
    await shows(words);
    await shows(still);
    assert.equal(await width(), before);
  }
  assert.equal(await cutoff.locator(".wave").isVisible(), true);
  const b = (await cutoff.getByRole("slider").boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 1);
  await pretend(page, () => {});
  await settled(page);
  assert.equal(await cutoff.locator(".wave").isVisible(), false, "a hand has it");
  assert.match((await number.textContent())!, /^1\.[23]\d* kHz$/);
  assert.notEqual(await number.textContent(), stored);
  await page.mouse.up();
  assert.deepEqual(faults, []);
});

/** The same three, with what has them there. All of them have the same. The song stands at 40.5, in its bar 11. */
const has = (page: Page, mover?: Mover) => page.evaluate((mover) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], hats = all.find((x) => x.name === "Hats")!.id, bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
  const at = { [all.find((x) => x.name === "Energy")!.id]: ["value", 72], [all.find((x) => x.is === "level" && x.in === bass)!.id]: ["level", -12.4], [all.find((x) => x.is === "filter" && x.in === hats)!.id]: ["cutoff", 820] } as Record<string, [string, number]>;
  const each = <T,>(f: (setting: string, x: number) => T) => Object.fromEntries(Object.entries(at).map(([id, [setting, x]]) => [id, { [setting]: f(setting, x) }]));
  p.place(40.5, 40.5, undefined, {}, each((_, x) => x), mover && each((setting) => (mover.does === "ramp" && mover.on && setting !== "value" ? { ...mover, to: setting === "level" ? -20 : 2000 } : mover)));
}, mover);

test("what moves a setting is named once dawai says it, and never otherwise", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  const small = page.locator(".patch .knob", { has: page.getByRole("slider", { name: "Cutoff" }) }).nth(1), cutoff = small.getByRole("slider");
  await small.waitFor();
  const shows = (text: string | null) => page.waitForFunction((text) => (document.querySelector(".knob.large .note")?.textContent ?? null) === text, text);
  const heard = () => Promise.all([knob(page), cutoff].map((k) => k.getAttribute("aria-valuetext"))), height = () => small.evaluate((e) => e.getBoundingClientRect().height), tall = await height();
  const signs = () => small.evaluate((e) => [".wave", ".by .mark", ".off-mark"].map((s) => !!e.querySelector(s)?.checkVisibility()));
  const stored = (await cutoff.getAttribute("aria-valuetext"))!;

  const ramp = { does: "ramp", by: "a2", on: true, to: 90, ends: 52 } as const;
  await has(page, ramp);
  await shows("Moss: to 90 %, 3 bars left");
  const said = ["Left at 35 %. Moss’s ramp is moving it to 90 %.", `Left at ${stored}. Moss’s ramp is moving it to 2 kHz.`];
  assert.deepEqual(await heard(), said);
  assert.equal(await cutoff.getAttribute("title"), `Left at ${stored}. Moss’s ramp is moving it to 2 kHz, 3 bars left.`);
  assert.deepEqual(await signs(), [false, true, false]);
  assert.equal(await height(), tall, "a small knob gets no new line");
  await frames(page);
  assert.deepEqual(await problems(page), []);
  await has(page, { ...ramp, ends: 44 });
  await shows("Moss: to 90 %, 1 bar left");
  assert.deepEqual(await heard(), said, "the bars that are left aren't read out");
  // It has arrived, or was stopped, and nothing brings back what was stored.
  await has(page, { does: "ramp", by: "a2", on: false });
  await shows("Held");
  assert.deepEqual(await heard(), ["Left at 35 %. Held where Moss’s ramp left it.", `Left at ${stored}. Held where Moss’s ramp left it.`]);
  await has(page, { does: "ramp", on: true, to: 90, ends: 48 });
  await shows("Ramp: to 90 %, 2 bars left");
  assert.deepEqual(await signs(), [true, false, false], "nobody's");
  await has(page, { does: "curve" });
  await shows("Automation");
  assert.deepEqual(await heard(), ["Left at 35 %. Automation is moving it.", `Left at ${stored}. Automation is moving it.`]);
  assert.deepEqual(await signs(), [true, false, false]);
  await has(page, undefined);
  await shows(null);
  assert.deepEqual(await heard(), ["Left at 35 %. Something else is moving it.", `Left at ${stored}. Something else is moving it.`]);
  assert.deepEqual(faults, []);
});

test("a level says once that automation moves it, and that a ramp has turned that off", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=boxes");
  await pretend(page, (p) => {
    const all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id, level = all.find((x) => x.is === "level" && x.in === bass)!.id;
    p.by("a2", ...[{ make: { id: "?v", kind: "curve", node: level, setting: "level" } }, { make: { id: "?q", kind: "point", in: "?v", at: 0, value: -12.4, then: "line" } }] as never[]);
  });
  const level = page.getByRole("slider", { name: "Bass level" }).first(), left = /^Left at -?[\d.]+ dB\. /;
  const bubble = (text: RegExp) => level.evaluate((e, text) => new Promise<void>((done) => { const look = () => (new RegExp(text).test(e.querySelector(".bubble")!.textContent!) ? done() : requestAnimationFrame(look)); look(); }), text.source);
  await level.evaluate((e) => new Promise<void>((done) => { const look = () => (/moved by automation/.test(e.getAttribute("aria-valuetext")!) ? done() : requestAnimationFrame(look)); look(); }));
  await has(page, { does: "curve" });
  await bubble(/^-12\.4 dB, left at -?[\d.]+ dB, automation$/);
  assert.equal((await level.getAttribute("aria-valuetext"))!.replace(left, ""), "Automation is moving it.");
  await has(page, { does: "ramp", by: "a2", on: true, to: -20, ends: 52 });
  await bubble(/, left at -?[\d.]+ dB, Moss: to -20 dB, 3 bars left$/);
  await has(page, { does: "ramp", by: "a2", on: false });
  await bubble(/, left at -?[\d.]+ dB, automation off$/);
  assert.equal((await level.getAttribute("aria-valuetext"))!.replace(left, ""), "Automation off since Moss’s ramp.");
  assert.deepEqual(faults, []);
});
