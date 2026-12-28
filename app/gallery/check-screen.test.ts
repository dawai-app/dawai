// The screen check, checked: each planted fault is found, and a page without faults is let through.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { chromium, type Browser, type Page } from "playwright";
import { problems } from "../look/check-screen.ts";

let browser: Browser, page: Page;
before(async () => {
  browser = await chromium.launch();
  page = await browser.newPage();
});
after(() => browser.close());

const says = async (body: string, style = "") => {
  await page.setContent(`<html lang="en"><title>Test</title><style>
    body { background: #fff; color: #111; font: 14px sans-serif } button, li, [role] { min-width: 30px; min-height: 30px }
    :focus-visible { outline: 2px solid #00f } ${style}</style><main><h1>Test</h1>${body}</main></html>`);
  return (await problems(page)).join("\n");
};
const group = (kind: string, tab: number) => `<ul data-arrows="${kind}"><li data-item tabindex="${tab}">One <button tabindex="${tab}">Undo</button></li><li data-item tabindex="-1">Two <button tabindex="-1">Undo</button></li></ul>`;

test("a page with nothing wrong passes, wherever focus was", async () => {
  const fine = `<button>First</button><button id="mid" autofocus>Second</button>${group("list", 0)}`;
  assert.equal(await says(fine), "");
  assert.match(await says(`${fine}<p title="More">Words</p>`), /title opens a hint box.*More/);
  await says(fine);
  await page.focus("#mid");
  assert.deepEqual(await problems(page), []);
});

const scrolls = (colour: string) => `<div tabindex="0" style="height: 120px; overflow: auto; background: #fff"><h2 style="position: sticky; top: 0; height: 40px; margin: 0; background: #fff">Stays</h2>
  ${[1, 2, 3, 4, 5, 6].map((n) => `<p style="margin: 0; height: 40px; ${n === 5 ? `color: ${colour}` : ""}">Line number ${n}</p>`).join("")}</div>`;

test("lettering that's scrolled away is judged where it shows, and the page is put back", async () => {
  assert.equal(await says(scrolls("#111")), "");
  await page.locator("div").evaluate((e) => e.scrollTo(0, 25));
  assert.deepEqual(await problems(page), []);
  assert.equal(await page.locator("div").evaluate((e) => e.scrollTop), 25);
  assert.match(await says(scrolls("#ccc")), /contrast.*Line number 5/);
});

test("tiny buttons under something that stays put, beside faint words, are judged for their size where they show", async () => {
  // While it's covered, axe lets a button's size pass.
  await says(`<div id="in" tabindex="0" style="height: 300px; overflow: auto; position: relative; background: #fff"><h2 style="position: sticky; top: 0; z-index: 2; height: 100px; margin: 0; background: #fff">Stays</h2>
    <p style="height: 60px; margin: 0">Above</p><p style="height: 20px; margin: 0; color: #ccc">Faint words</p>
    ${["Freeze", "Answer", "Repeat"].map((name) => `<button style="display: block; min-height: 0; width: 80px; height: 20px; padding: 0; border: 0; background: #fff; color: #111">${name}</button>`).join("")}<p style="height: 600px">Below</p></div>`);
  await page.locator("#in").evaluate((e) => e.scrollTo(0, 160)); // the words and the buttons are under the heading now
  const found = (await problems(page)).join("\n");
  assert.match(found, /contrast.*Faint words/);
  assert.match(found, />Answer<.*24px/, "by the rule on size, not only by our own");
});

test("an open panel is judged by itself, and so is what it covers", async () => {
  const found = await says(`<p>Under it, and it can be read</p><button>Also under it</button><button popovertarget="p">Open</button><div popover id="p" style="inset: 0 auto auto 0; margin: 0; width: 400px; height: 200px; background: #223"><p style="color: #fff">Fine</p></div>`);
  assert.equal(found, "");
  await page.getByRole("button", { name: "Open" }).click();
  assert.deepEqual(await problems(page), []);
  await page.locator("[popover] p").evaluate((e) => (e.style.color = "#334"));
  assert.match((await problems(page)).join(), /contrast/i);
  await page.locator("[popover] p").evaluate((e) => (e.style.color = "#fff"));
  await page.locator("p").first().evaluate((e) => (e.style.color = "#eee"));
  assert.match((await problems(page)).join(), /contrast.*Under it/i);
});

test("an open panel inside something that scrolls is judged too, and what's beside it isn't in its way", async () => {
  const panel = (colour: string) => `<div tabindex="0" style="height: 200px; overflow: auto; position: relative"><p style="height: 400px">Under it</p>
    <div tabindex="0" style="height: 90px; overflow: auto"><p style="height: 200px">In the inner one</p><div popover id="p" style="position: absolute; inset: 0 auto auto 0; margin: 0; width: 400px; height: 150px; background: #223"><h2 style="color: ${colour}">Swing</h2></div></div>
    <div style="position: absolute; z-index: 5; inset: 0; background: #223">${" "}</div></div>`;
  const opened = async (colour: string) => {
    await says(panel(colour));
    await page.locator("#p").evaluate((e: HTMLElement) => e.showPopover());
    return problems(page);
  };
  assert.deepEqual((await opened("#fff")).filter((s) => s.includes("Swing")), []);
  assert.match((await opened("#334")).join("\n"), /contrast.*Swing/);
  assert.equal(await page.locator("[style*=visibility]").count(), 0, "everything is put back");
});

test("a part that's switched off needn't be reached, but has to be readable", async () => {
  const off = (colour: string) => `<button>On</button><div inert style="color: ${colour}"><button style="color: inherit; background: #fff">Off</button> Some words to read</div>`;
  assert.equal(await says(off("#555")), "");
  assert.match(await says(off("#ccc")), /contrast.*: <div style/);
});

test("text that only holds the keyboard's place needn't be reached, but a button can't call itself that", async () => {
  assert.equal(await says(`<div tabindex="-1" data-read style="height: 30px">Three steps</div>`), "");
  assert.match(await says(`<div tabindex="-1" data-read role="button">Press</div>`), /^Tab never reaches: <div/);
  assert.match(await says(`<button tabindex="-1" data-read>Press</button>`), /^Tab never reaches: <button/);
  assert.match(await says(`<div tabindex="-1" style="height: 30px">Three steps</div>`), /^Tab never reaches: <div/);
});

test("what names a key that does the same as pressing it is tried with that key", async () => {
  const notice = (does: string) => `<div role="status" data-key="Escape" onclick="this.remove()">Kept as bars 14 to 21</div><script>addEventListener("keydown", (e) => { if (e.key === "Escape") { ${does} } })</script>`;
  assert.equal(await says(notice(`document.querySelector("[data-key]")?.remove()`)), "");
  assert.match(await says(notice("")), /^Only the mouse can press, and Escape doesn't do the same: <div/);
});

test("things may be close together only where the nearest is taken", async () => {
  const two = (where: string) => `<div ${where} role="group" aria-label="Cuts" style="position: relative; height: 40px">${[0, 8].map((x) => `<button aria-label="Cut at ${x}" style="position: absolute; left: ${x}px; width: 24px; height: 30px; min-width: 0"></button>`).join("")}</div>`;
  assert.match(await says(two("")), /24px/);
  assert.equal(await says(two("data-nearest")), "");
  assert.match(await says(two("data-nearest").replace("width: 24px", "width: 12px")), /Too small to press/, "each still has its size");
});

const planted: [string, RegExp, string, string?][] = [
  ["a group Tab can't get into", /^Tab never reaches anything in: <ul/, group("list", -1)],
  ["a row outside a list", /^Tab never reaches: <li/, `<ul><li data-item tabindex="-1">Alone</li></ul>`],
  ["a button in a grid's item, where arrows don't go", /^Tab never reaches: <button tabindex="-1"/, group("grid", 0)],
  ["something called a button that can't be focused", /^Tab never reaches: <div role="button"/, `<div role="button">Press</div>`],
  ["something with a click that isn't a button", /^Only the mouse can press: <div onclick/, `<div onclick="1">Press</div>`],
  ["something with a hand for a pointer", /^Only the mouse can press: <div style/, `<div style="cursor: pointer">Press</div>`],
  ["no focus ring", /^Focus doesn't show on: <button/, `<button>Press</button>`, `:focus-visible { outline: none }`],
  ["no focus ring on something outlined anyway", /^Focus doesn't show on: <button/, `<button>Press</button>`, `button, button:focus-visible { outline: 2px dashed #555 }`],
  ["no focus ring inside something outlined", /^Focus doesn't show on: <button/, `<p style="outline: 2px solid #555"><button>Press</button></p>`, `:focus-visible { outline: none }`],
  ["a tiny button with room round it", /^Too small to press, 10 × 10: <button/, `<p style="padding: 40px"><button aria-label="Tiny" style="width: 10px; height: 10px; min-width: 0; min-height: 0; padding: 0; border: 0"></button></p>`],
  ["dark lettering over a gradient", /^Can't tell whether this is readable: <p/, `<p style="background: linear-gradient(#000, #111)">Some words to read</p>`],
  ["faint lettering", /contrast.*: <p/, `<p style="color: #aaa">Some words to read</p>`],
  ["small lettering", /^Lettering of 10 px: Some words/, `<p style="font-size: 10px">Some words to read</p>`],
];
for (const [what, expected, body, style] of planted) test(`finds ${what}`, async () => {
  const said = await says(body, style);
  assert.match(said, new RegExp(expected.source, "m"));
  assert.equal(said.split("\n").length, 1, `only that: ${said}`);
});
