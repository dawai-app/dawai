// Connecting an agent: the button, the steps, the key that never shows, and what changes when one comes.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { INSTRUCTIONS, type Pretend } from "../link/pretend.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const open = (more = "&agents=0") => gallery.open(`view=Song&pretend${more}`);
const pretend = <T>(page: Page, f: (p: Pretend) => T) => page.evaluate(`(${f})(window.pretend)`) as Promise<T>;
const button = (page: Page) => page.locator(".topbar").getByRole("button", { name: "Connect an agent" });
const steps = (page: Page, another = false) => page.getByRole("dialog", { name: another ? "Connect another agent" : "Connect an agent" });
/** Out of the page, and not only out of sight: only then does the window know that they're closed. */
const gone = (page: Page) => page.locator(".steps").waitFor({ state: "detached" });
const framed = (page: Page) => page.evaluate(() => getComputedStyle(document.activeElement!).outlineStyle);
const comes = (page: Page) => pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Moss", person: false, is: "here" as const }]; p.say({ is: "people", people: p.people }); });
const KEY = "k3y-nobody-sees", ADDRESS = `http://127.0.0.1:7373/mcp/${KEY}`, DOTS = ADDRESS.replace(KEY, "••••••••");
const SAVES = "mkdir -p ~/.claude/skills/dawai && curl -sf http://127.0.0.1:7373/SKILL.md -o ~/.claude/skills/dawai/SKILL.md";

test("both buttons open the steps. What's shown has dots, and what's copied is the real thing", async () => {
  const { page, faults } = await open();
  await page.evaluate(() => { navigator.clipboard.writeText = async (text) => { (window as unknown as { copied: string }).copied = text; }; });
  await page.locator(".side").getByText("No agent has used dawai lately.").waitFor();
  assert.equal((await pretend(page, (p) => p.heard.map((m) => m.is as string))).includes("address"), false, "the key isn't here until it's wanted");
  for (const from of [page.locator(".side").getByRole("button", { name: "Connect an agent" }), button(page)]) {
    await from.click();
    const panel = steps(page);
    const add = "claude mcp add --scope user --transport http dawai ";
    for (const [i, [shown, copied]] of [[add + DOTS, add + ADDRESS], [DOTS, ADDRESS], [SAVES, SAVES], ["dawai’s instructions", INSTRUCTIONS]].entries()) {
      await panel.getByText(shown!, { exact: true }).waitFor();
      await panel.getByRole("button", { name: "Copy", exact: true }).first().click(); // the one before says "Copied"
      assert.equal(await page.evaluate(() => (window as unknown as { copied: string }).copied), copied, String(i));
    }
    assert.equal((await page.content()).includes(KEY), false, "the key is nowhere on the page");
    await panel.getByText("Agents see what you’ve selected.", { exact: true }).waitFor();
    assert.deepEqual(await problems(page), []);
    await page.keyboard.press("Escape");
    await gone(page);
  }
  assert.deepEqual(faults, []);
});

test("the button closes what it opened, and by keyboard it's reached, opened and left again", async () => {
  const { page } = await open();
  await button(page).click();
  for (const delay of [0, 150]) { // a person holds a button for about a tenth of a second
    await steps(page).getByRole("listitem").first().waitFor();
    await button(page).click({ delay });
    await gone(page);
    await settled(page);
    assert.equal(await steps(page).count(), 0, "and they stay closed");
    await button(page).click({ delay });
  }
  await steps(page).getByRole("listitem").first().waitFor();
  await page.keyboard.press("Escape");
  await gone(page);
  await button(page).focus();
  await page.keyboard.press("Enter");
  await steps(page).getByRole("listitem").first().waitFor();
  await steps(page).locator(":focus").waitFor();
  assert.equal(await framed(page), "none", "it's only text");
  // What's copied can be scrolled by keyboard, so it comes first.
  for (const next of ["The command for Claude Code", "Copy", "The address for any other app", "Copy", "The command that gives Claude Code the instructions", "Copy", "The instructions for any other app", "Copy"]) {
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => { const e = document.activeElement as HTMLElement; return e.getAttribute("aria-label") ?? e.innerText; }), next);
    assert.equal(await framed(page), "solid", next);
  }
  await page.keyboard.press("Escape");
  await gone(page);
  assert.equal(await button(page).evaluate((e) => e === document.activeElement), true);
  await page.keyboard.press("Enter");
  await steps(page).getByRole("listitem").first().waitFor();
  await button(page).focus();
  await page.keyboard.press("Enter");
  await gone(page);
});

test("why it's not saved is only text too, so opening it by keyboard puts no frame round it", async () => {
  const { page } = await gallery.open("view=Song&pretend=failing");
  await page.getByRole("button", { name: "Not saved" }).waitFor();
  await page.keyboard.press("Meta+s");
  await page.locator(".says:focus").waitFor();
  assert.equal(await framed(page), "none");
});

test("a press on Copy, or one on the button that's let go elsewhere, doesn't count when the button is pressed next", async () => {
  const { page } = await open();
  const copy = async () => { await steps(page).getByRole("button", { name: "Copy", exact: true }).first().click(); await page.keyboard.press("Escape"); };
  const leave = async () => { await button(page).hover(); await page.mouse.down(); await page.mouse.move(500, 700); await page.mouse.up(); await button(page).focus(); };
  await button(page).click();
  for (const does of [copy, leave]) {
    await steps(page).getByRole("listitem").first().waitFor();
    await does();
    await gone(page);
    await page.keyboard.press("Enter");
  }
  await steps(page).getByRole("listitem").first().waitFor();
});

test("a screen reader presses the button without a key or a pointer: it opens and closes, also after Escape", async () => {
  const { page } = await open(), press = () => button(page).evaluate((e) => (e as HTMLElement).click());
  for (let i = 0; i < 2; i++) {
    await press();
    await steps(page).getByRole("listitem").first().waitFor();
    await page.keyboard.press("Tab"); // a key in the panel says nothing about the button
    await page.keyboard.press("Escape");
    await gone(page);
  }
  await press();
  await steps(page).getByRole("listitem").first().waitFor();
  await press();
  await gone(page);
});

test("an agent comes while the steps are open: they stay, and all the rest is as for another one", async () => {
  const { page } = await open();
  await page.setViewportSize({ width: 1600, height: 900 }); // room for every name in the top bar
  await button(page).click();
  await steps(page).getByText(DOTS, { exact: true }).waitFor();
  await comes(page);
  await page.locator(".notice", { hasText: "Moss is here." }).waitFor();
  await steps(page, true).getByText(DOTS, { exact: true }).waitFor();
  assert.equal(await steps(page, true).getByRole("heading").innerText(), "Connect another agent");
  assert.equal(await page.locator(".side").getByText("No agent has used dawai").count() + await page.locator(".side").getByRole("button", { name: "Connect an agent" }).count(), 0);
  await page.keyboard.press("Escape");
  await page.locator(".people").getByRole("button", { name: "Moss" }).click();
  await page.getByText("Here. It used dawai in the last ten minutes, or has something waiting or running.").waitFor();
  assert.equal(await page.locator(".people button .mark.working").count(), 1, "only you");
});

test("names fill while an agent works and stay in their places. With five, one that works gets a place", async () => {
  const { page } = await open("&agents=5"), names = page.locator(".people > .name:not(.no-room)");
  await page.setViewportSize({ width: 1700, height: 900 }); // room for four names
  const now = () => names.evaluateAll((all) => all.map((e) => [e.querySelector("b")!.textContent, e.querySelector(".mark")!.classList[1]].join(" ")));
  const says = (is: Record<string, "working" | "quiet">) => page.evaluate((is) => { const p = (window as unknown as { pretend: Pretend }).pretend; p.people = p.people.map((one) => (one.person ? one : { ...one, is: is[one.name] ?? "here" })); p.say({ is: "people", people: p.people }); }, is);
  const until = async (...wanted: string[]) => { for (let i = 0; i < 100 && String(await now()) !== String(wanted); i++) await page.waitForTimeout(50); assert.deepEqual(await now(), wanted); };
  await until("You working", "Moss here", "Pico here", "Fern here");
  await says({ Pico: "working" });
  await until("You working", "Moss here", "Pico working", "Fern here");
  await says({ Moss: "quiet", Juniper: "working" });
  await until("You working", "Moss quiet", "Pico here", "Juniper working");
  assert.deepEqual(await problems(page), []);
  // It keeps that place once it's done.
  await says({ Moss: "quiet" });
  await until("You working", "Moss quiet", "Pico here", "Juniper here");
});

test("an agent from an earlier time isn't shown as here until it calls", async () => {
  const { page } = await open("&agents=1");
  await page.setViewportSize({ width: 1600, height: 900 }); // room for every name in the top bar
  await page.locator(".people").getByRole("button", { name: "Moss" }).waitFor();
  await pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Juno", person: false }]; p.say({ is: "people", people: p.people }); });
  await settled(page);
  assert.equal(await page.locator(".people").getByRole("button", { name: "Juno" }).count() + await page.locator(".notice", { hasText: "Juno is here." }).count(), 0);
  await pretend(page, (p) => { p.people = p.people.map((one) => ({ ...one, is: undefined })); p.say({ is: "people", people: p.people }); });
  await page.locator(".side").getByText("No agent has used dawai lately.").waitFor();
  assert.equal(await button(page).getAttribute("title"), "Connect an agent");
  await pretend(page, (p) => { p.people = p.people.map((one) => (one.id === "a9" ? { ...one, is: "here" as const } : one)); p.say({ is: "people", people: p.people }); });
  await page.locator(".notice", { hasText: "Juno is here." }).waitFor();
  await page.locator(".people").getByRole("button", { name: "Juno" }).waitFor();
  assert.equal(await page.locator(".people").getByRole("button", { name: "Moss" }).count(), 0);
});

test("those who were here already aren't said to come, not after a break either", async () => {
  const { page } = await open("&agents=2");
  await page.setViewportSize({ width: 1600, height: 900 }); // room for every name in the top bar
  await page.locator(".people").getByRole("button", { name: "Pico" }).waitFor();
  await pretend(page, (p) => p.cut());
  await page.waitForFunction(() => (window as unknown as { pretend: Pretend }).pretend.heard.filter((m) => m.is === "hello").length === 2);
  await settled(page);
  assert.equal(await page.locator(".notice").count(), 0);
});

test("while dawai can't be reached the button stays, and the steps say why they aren't there. Then they are", async () => {
  const { page } = await open();
  await pretend(page, (p) => p.cut(true));
  await page.getByText("Reconnecting to the sound…").waitFor();
  await button(page).click();
  const why = steps(page).getByText("This needs the part of dawai that plays, and it isn’t answering. The steps will be here once it’s back.");
  await why.waitFor();
  assert.equal(await steps(page).getByRole("listitem").count(), 0);
  await pretend(page, (p) => { p.down = false; });
  await steps(page).getByText(DOTS, { exact: true }).waitFor();
  assert.equal(await why.count(), 0);
});

test("a break too short to be called one, just as the steps open: they still come", async () => {
  const { page } = await open();
  await pretend(page, (p) => { p.holding = p.forgets = true; });
  await button(page).click();
  await page.waitForFunction(() => (window as unknown as { pretend: Pretend }).pretend.heard.some((m) => m.is === "address"));
  await pretend(page, (p) => { p.holding = false; p.cut(); });
  await steps(page).getByText(DOTS, { exact: true }).waitFor();
});

test("the old key was damaged: the steps say who has to do them again, and otherwise nothing", async () => {
  const { page } = await open(), why = steps(page).getByText("The old key was damaged, so there’s a new one. Do step 1 again in each app you connected before, then start that app again.");
  await page.evaluate(() => { navigator.clipboard.writeText = async (text) => { (window as unknown as { copied: string }).copied = text; }; });
  await button(page).click();
  await steps(page).getByText(DOTS, { exact: true }).waitFor();
  assert.equal(await why.count(), 0);
  await steps(page).getByText("Once is enough").waitFor();
  await page.keyboard.press("Escape");
  await pretend(page, (p) => { p.newKey = true; });
  await button(page).click();
  await why.waitFor();
  await steps(page).getByText("add this as an MCP server, or replace dawai’s old address with it").waitFor();
  assert.equal(await steps(page).getByText("Once is enough").count(), 0);
  // Claude Code refuses a name it has already, so the old one goes first.
  const command = "claude mcp remove --scope user dawai; claude mcp add --scope user --transport http dawai ";
  await steps(page).getByText(command + DOTS, { exact: true }).waitFor();
  await steps(page).getByRole("button", { name: "Copy", exact: true }).first().click();
  assert.equal(await page.evaluate(() => (window as unknown as { copied: string }).copied), command + ADDRESS);
});

test("a minute after a Copy nobody has come: the steps say what to try, also if they were closed, until somebody comes", async () => {
  const { page } = await gallery.own("view=Song&pretend&agents=1", (page) => page.clock.install()), panel = steps(page, true), nobody = panel.getByText("Nobody yet. Start the agent’s app again");
  await page.evaluate(() => { navigator.clipboard.writeText = async () => {}; });
  const wait = async (ms: number) => { await page.clock.runFor(ms); await settled(page); return nobody.count(); };
  await button(page).click();
  await panel.getByRole("listitem").first().waitFor();
  assert.equal(await wait(61_000), 0, "nothing was copied");
  const copy = () => panel.getByRole("button", { name: "Copy", exact: true }).first().click();
  await copy();
  await panel.getByRole("button", { name: "Copied" }).waitFor();
  assert.equal(await wait(40_000), 0);
  await copy(); // the next one: the minute starts again
  await panel.getByRole("button", { name: "Copied" }).nth(1).waitFor();
  assert.equal(await wait(40_000), 0);
  await page.keyboard.press("Escape");
  await gone(page);
  await wait(25_000);
  await button(page).click();
  await nobody.waitFor();
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Juno", person: false, is: "here" as const }]; p.say({ is: "people", people: p.people }); });
  await nobody.waitFor({ state: "detached" });
  assert.equal(await wait(61_000), 0, "that was for the one who came");
});

const REMOVES = "claude mcp remove --scope user dawai; claude mcp add --scope user --transport http dawai ";
const copies = (page: Page) => page.evaluate(() => { navigator.clipboard.writeText = async (text) => { (window as unknown as { copied: string }).copied = text; }; });
const press = (page: Page, name: string) => page.locator(".steps").getByRole("button", { name, exact: true }).first().click();
const heads = (page: Page, name: string) => page.locator(".steps").getByRole("heading", { name, exact: true }).waitFor();
/** What an agent's call does to who is here. */
const calls = (page: Page) => pretend(page, (p) => { p.people = p.people.map((one) => (one.person ? one : { id: one.id, name: one.name, person: false, is: "working" as const })); p.say({ is: "people", people: p.people }); });

test("a new key: it asks first, one that can't be saved says so, and then it says what to do, and why, from then on", async () => {
  const { page, faults } = await open("&agents=1"), panel = page.locator(".steps");
  await page.setViewportSize({ width: 1600, height: 900 }); // room for every name in the top bar
  await copies(page);
  await button(page).click();
  await press(page, "Make a new key");
  await heads(page, "Make a new key?");
  await panel.locator(":scope:focus").waitFor();
  assert.deepEqual(await problems(page), []);
  await press(page, "Keep this key");
  await heads(page, "Connect another agent");
  assert.equal(await pretend(page, (p) => p.heard.some((m) => (m.is as string) === "new_key")), false, "it only asked");

  await press(page, "Make a new key");
  await pretend(page, (p) => { p.refusal = { wrong: "dawai couldn't save a new one. The old one still works, and nothing has changed for your agents." }; });
  await press(page, "Make a new key");
  await heads(page, "The key hasn’t changed");
  await panel.getByText("dawai couldn’t save a new one. The old one still works, and nothing has changed for your agents.", { exact: true }).waitFor();
  assert.deepEqual(await problems(page), []);

  await press(page, "Try again");
  await heads(page, "You have a new key");
  const now = ADDRESS + "-2";
  for (const [shown, copied] of [[REMOVES + DOTS, REMOVES + now], [DOTS, now]]) {
    await panel.getByText(shown!, { exact: true }).waitFor();
    await press(page, "Copy");
    assert.equal(await page.evaluate(() => (window as unknown as { copied: string }).copied), copied);
  }
  assert.equal((await page.content()).includes(KEY), false, "no key is on the page");
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await gone(page);

  // Its name says so until it calls, and leads back to the steps. They say it from then on.
  await page.locator(".people").getByRole("button", { name: "Moss" }).click();
  await page.getByText("Can’t reach dawai since you made a new key.").waitFor();
  await page.getByRole("button", { name: "Connect again" }).click();
  await panel.getByText("You made a new key today. An app you connected before that needs step 1 again.").waitFor();
  await panel.getByText(REMOVES + DOTS, { exact: true }).waitFor();
  await panel.getByText("add this as an MCP server, or replace dawai’s old address with it").waitFor();
  assert.equal(await panel.getByText("Once is enough").count(), 0);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await gone(page);
  await calls(page);
  await page.locator(".people").getByRole("button", { name: "Moss" }).click();
  await page.getByText("Working now.").waitFor();
  assert.equal(await page.getByText("Can’t reach dawai").count(), 0);
  await page.keyboard.press("Escape");
  await pretend(page, (p) => { p.made = new Date(new Date().getFullYear() - 1, 11, 23, 12).getTime(); });
  await button(page).click();
  await panel.getByText(`You made a new key on 23 December ${new Date().getFullYear() - 1}.`).waitFor();
  assert.deepEqual(faults, []);
});

test("a break while the new key is made: nobody can say, so the steps come back and say what's true", async () => {
  const { page } = await open();
  await button(page).click();
  await press(page, "Make a new key");
  await pretend(page, (p) => { p.holding = p.forgets = true; });
  await press(page, "Make a new key");
  await page.waitForFunction(() => (window as unknown as { pretend: Pretend }).pretend.heard.some((m) => m.is === "new_key"));
  await pretend(page, (p) => { p.made = Date.now(); p.holding = false; p.cut(); });
  await page.locator(".steps").getByText("You made a new key today.").waitFor();
  await heads(page, "Connect an agent");
});

test("“Nobody yet” is above the steps, and an agent that was here already ends it by calling, also after a new key", async () => {
  const { page } = await gallery.own("view=Song&pretend&agents=1", (page) => page.clock.install()), panel = page.locator(".steps"), nobody = panel.getByText("Nobody yet.");
  await copies(page);
  const wait = async (ms: number) => { await page.clock.runFor(ms); await settled(page); return nobody.count(); };
  await button(page).click();
  await panel.getByRole("listitem").first().waitFor();
  await press(page, "Copy");
  assert.equal(await wait(61_000), 1);
  const [above, list] = [await nobody.boundingBox(), await panel.getByRole("list").boundingBox()];
  assert.ok(above!.y + above!.height <= list!.y, "above the steps");
  await calls(page);
  await nobody.waitFor({ state: "detached" });
  // While it works, nobody can say that no agent came. Then it's quiet again, and gets the new key.
  await press(page, "Copy");
  assert.equal(await wait(61_000), 0);
  await pretend(page, (p) => { p.people = p.people.map((one) => (one.person ? one : { ...one, is: "here" as const })); p.say({ is: "people", people: p.people }); });
  await wait(2000);
  await press(page, "Make a new key");
  await press(page, "Make a new key");
  await heads(page, "You have a new key");
  await press(page, "Copy");
  assert.equal(await wait(61_000), 1);
  assert.deepEqual(await problems(page), []);
  await calls(page);
  await nobody.waitFor({ state: "detached" });
});

test("agents can't connect at all: dawai's own words, and no steps", async () => {
  const { page } = await open("=taken&agents=0"), why = steps(page).getByText("Agents can’t connect right now: port 7373 is taken by another program. Quit that program, then quit dawai and open it again.");
  await button(page).click();
  await why.waitFor();
  assert.equal(await steps(page).getByRole("listitem").count(), 0);
  assert.equal(await steps(page).getByText("isn’t answering").count(), 0);
});

test("a low window: the steps scroll in their panel. A narrow one: the names give way to the icon, and nothing runs over", async () => {
  const { page } = await open();
  await page.setViewportSize({ width: 1080, height: 330 });
  await button(page).click();
  await steps(page).getByRole("listitem").first().waitFor();
  const { below, scrolls } = await steps(page).evaluate((e) => { const s = e.querySelector(".steps")!; return { below: e.getBoundingClientRect().bottom - innerHeight, scrolls: s.scrollHeight > s.clientHeight }; });
  assert.ok(below <= 0 && scrolls, `${below} ${scrolls}`);
  await page.keyboard.press("Escape");
  // As little room as there can be: what else can be in the top bar takes it.
  await page.setViewportSize({ width: 1080, height: 900 });
  const wide = (px: number) => page.locator(".topbar").evaluate((e, px) => { e.querySelector(".test-room")?.remove(); e.querySelector(".people")!.insertAdjacentHTML("beforebegin", `<i class="test-room" style="flex:none;width:${px}px"></i>`); }, px);
  const room = await page.locator(".people").evaluate((e) => e.clientWidth);
  for (const left of [200, 90, 60, 90, 200]) {
    await wide(room - left);
    await settled(page);
    assert.equal(await button(page).isVisible(), true);
    const over = await page.locator(".topbar").evaluate((bar) => { const at = [...bar.children].filter((e) => !e.matches("[popover]")).map((e) => e.getBoundingClientRect()); return at.some((r, i) => i > 0 && r.left < at[i - 1]!.right - 0.5); });
    assert.equal(over, false, `${left} pixels for the names`);
  }
});

test("dawai that can't say its address yet: nothing about connecting", async () => {
  const { page } = await open();
  await pretend(page, (p) => { p.takes = p.takes.filter((t) => t !== "address"); p.cut(); });
  await button(page).waitFor({ state: "detached" });
  assert.equal(await page.getByText("No agent has used dawai").count(), 0);
});
