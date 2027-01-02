// What every screen in dawai must pass. Call it from a screen's own test, in each state worth checking.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import type { ElementHandle, Page } from "playwright";

const axe = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const PRESSABLE = ["button", "input", "select", "textarea", "a[href]", "summary", "[tabindex]", "[contenteditable=true]",
  ...["button", "link", "slider", "checkbox", "switch", "radio", "tab", "option", "menuitem", "menuitemcheckbox", "menuitemradio", "spinbutton", "textbox", "combobox"].map((r) => `[role=${r}]`)].join();

/** Everything wrong with the page as it stands, in words. Empty when it's fine. */
export async function problems(page: Page): Promise<string[]> {
  return [...(await readable(page)), ...(await pressable(page)), ...(await reachable(page)), ...(await keyed(page)), ...(await boxed(page))];
}

/** Nothing has a `title`, which would open a hint box: hints are shown in the bar at the bottom. See titles.test.ts. */
const boxed = (page: Page) => page.evaluate(() => [...document.querySelectorAll("body [title]")].map((e) => `A title opens a hint box: ${e.outerHTML.slice(0, 140)}`));

/** Contrast, names for screen readers, and lettering of at least 12 px. */
async function readable(page: Page) {
  await page.evaluate(axe);
  return page.evaluate(async () => {
    interface Fault { html: string; element: HTMLElement; any: { message: string; data?: { messageKey?: string } }[] }
    interface Ran { violations: { id: string; help: string; nodes: Fault[] }[]; incomplete: { id: string; help: string; nodes: Fault[] }[] }
    const { axe } = window as unknown as { axe: { run: (where: unknown, options: object) => Promise<Ran> } };
    // An open panel or modal window is on top of the page, which axe doesn't know. So each is judged by itself, with the rest unseen.
    const panels = [...document.querySelectorAll<HTMLElement>(":popover-open, dialog:modal")];
    const only = async <T>(layer: HTMLElement | null, look: () => Promise<T>) => {
      // What the panel scrolls with has to be seen too, or axe fails. What else is in there doesn't.
      const around: HTMLElement[] = [];
      for (let x = layer?.parentElement; x && x !== document.body; x = x.parentElement) if (getComputedStyle(x).overflow !== "visible") around.unshift(x);
      const set = ([...panels.map((e) => [e, "hidden"]), ...(layer ? [[document.body, "hidden"]] : []),
        ...around.flatMap((x) => [[x, "visible"], ...[...x.children].map((e) => [e, "hidden"])]), ...(layer ? [[layer, "visible"]] : [])] as [HTMLElement, string][])
        .map(([e, to]) => [e, to, e.style.visibility] as const);
      set.forEach(([e, to]) => (e.style.visibility = to));
      const found = await look();
      set.forEach(([e, , was]) => (e.style.visibility = was));
      return found;
    };
    const run = async (elements?: HTMLElement[], rules?: string[]) => {
      const found: Awaited<ReturnType<typeof judge>> = [];
      for (const layer of [null, ...panels]) {
        const here = elements?.filter((e) => e.closest(":popover-open, dialog:modal") === layer) ?? layer ?? document;
        if (!Array.isArray(here) || here.length) found.push(...(await only(layer, () => judge(here, rules))));
      }
      return found;
    };
    // The rules that weren't sure of something, and always the one on size: it depends on what's beside a thing where it shows.
    const unsureOf = new Set(["target-size"]);
    const judge = async (where: unknown, rules = ["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]) => {
      const all = await axe.run(where, { runOnly: rules, elementRef: true, selectors: false, resultTypes: ["violations", "incomplete"] });
      all.incomplete.forEach((v) => unsureOf.add(v.id));
      // Lettering whose contrast it can't work out is a fault too. A tick or a cross isn't lettering.
      const unsure = all.incomplete.filter((v) => v.id === "color-contrast").map((v) => ({ ...v, help: "Can't tell whether this is readable" }));
      // In a group where the nearest to the pointer is taken, things may be close together: there's no hitting the wrong one's edge.
      const close = (v: { id: string }, n: Fault) => v.id === "target-size" && n.element.closest("[data-nearest]");
      return [...all.violations, ...unsure].flatMap((v) => v.nodes.filter((n) => !close(v, n)).map((n) => ({ n, rule: v.id, key: n.any[0]?.data?.messageKey ?? "", says: `${v.help}: ${n.html.slice(0, 140)} ${n.any[0]?.message ?? ""}` })))
        .filter((f) => !["shortTextContent", "nonBmp"].includes(f.key));
    };
    // Parts that are switched off can still be read, but axe passes over them. So they're on while it looks.
    const off = [...document.querySelectorAll("[inert]")];
    off.forEach((e) => e.removeAttribute("inert"));
    // Of one that the window's edge cuts through, axe can't always say why it can't tell.
    const hidden = (f: { key: string; n: Fault }) => /outsideViewport|bgOverlap|bscur/.test(f.key) || (!f.key && f.n.element.getBoundingClientRect().bottom > innerHeight);
    const first = await run(), found = first.filter((f) => !hidden(f)).map((f) => f.says), moved = new Map<Element, [number, number]>();
    // Scrolled away, or under something that stays put while the rest scrolls: judge it where it shows. Each is
    // brought to the middle in turn, unless it could already be judged beside an earlier one.
    // The rules that were sure of everything have judged it already.
    const rules = [...unsureOf, ...first.filter(hidden).map((f) => f.rule)];
    let left = [...new Set(first.filter(hidden).map((f) => f.n.element))];
    // A long list that only draws what's near lets rows go as it's scrolled. One that's gone can't be judged.
    while ((left = left.filter((e) => e.isConnected)).length) {
      const middle = left[0]!;
      for (let x = middle.parentElement; x; x = x.parentElement) if (!moved.has(x)) moved.set(x, [x.scrollLeft, x.scrollTop]);
      middle.scrollIntoView({ block: "center", inline: "center" });
      const here = left.filter((e) => { if (!e.isConnected) return false; const r = e.getBoundingClientRect(); return e === middle || (r.top >= 0 && r.left >= 0 && r.bottom <= innerHeight && r.right <= innerWidth); });
      const again = await run(here, [...new Set(rules)]);
      found.push(...again.filter((f) => !hidden(f) || f.n.element === middle).map((f) => f.says));
      const later = new Set(again.filter(hidden).map((f) => f.n.element));
      left = left.filter((e) => e !== middle && (!here.includes(e) || later.has(e)));
    }
    off.forEach((e) => e.setAttribute("inert", ""));
    moved.forEach(([x, y], e) => e.scrollTo(x, y));
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const e = walk.currentNode.parentElement!;
      if (!walk.currentNode.nodeValue!.trim() || e.matches("script, style")) continue;
      const size = parseFloat(getComputedStyle(e).fontSize);
      if (size < 12) found.push(`Lettering of ${size} px: ${walk.currentNode.nodeValue!.trim()}`);
    }
    return found;
  });
}

/** Everything that can be pressed is at least 24 px each way, and nothing is pressable by mouse alone. What names a key that does the same,
 *  with `data-key`, is tried with it last of all. */
async function pressable(page: Page) {
  return page.evaluate((PRESSABLE) => {
    const found: string[] = [], shown = (e: Element) => e.checkVisibility({ visibilityProperty: true });
    for (const e of document.querySelectorAll<HTMLElement>(PRESSABLE)) {
      if (!shown(e)) continue;
      const { width, height } = (e.matches("input, textarea") ? e.closest(".box, label") ?? e : e).getBoundingClientRect();
      if (width < 23.5 || height < 23.5) found.push(`Too small to press, ${Math.round(width)} × ${Math.round(height)}: ${e.outerHTML.slice(0, 140)}`);
    }
    for (const e of document.querySelectorAll<HTMLElement>("body *")) {
      if (Object.keys(e).some((k) => k.startsWith("__reactContainer$"))) continue; // React listens here for everything inside
      const props = (e as unknown as Record<string, Record<string, unknown>>)[Object.keys(e).find((k) => k.startsWith("__reactProps$")) ?? ""];
      const hand = getComputedStyle(e).cursor === "pointer" && getComputedStyle(e.parentElement!).cursor !== "pointer";
      const pressed = hand || e.onclick || props?.onClick || props?.onPointerDown || props?.onMouseDown;
      if (pressed && shown(e) && !e.dataset.key && !e.closest(PRESSABLE + ", label") && !e.querySelector(PRESSABLE)) found.push(`Only the mouse can press: ${e.outerHTML.slice(0, 140)}`);
    }
    return found;
  }, PRESSABLE);
}

/** What says a key does the same as pressing it really goes with that key. Panels that use it first may take it a few times. */
async function keyed(page: Page) {
  const found: string[] = [];
  for (const e of await page.locator("[data-key]").elementHandles() as ElementHandle<HTMLElement>[]) {
    const is = await e.evaluate((e) => ({ key: e.dataset.key!, html: e.outerHTML.slice(0, 140) })), there = () => e.evaluate((e) => e.isConnected && e.checkVisibility({ visibilityProperty: true }));
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    for (let i = 0; i < 4 && (await there()); i++) {
      await page.keyboard.press(is.key);
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    }
    if (await there()) found.push(`Only the mouse can press, and ${is.key} doesn't do the same: ${is.html}`);
  }
  return found;
}

/** Goes through the page with Tab, from the top: everything that can be pressed is reached, and shows it. In a group
 *  with arrow keys (`useArrows`), one of its items has to be: the arrows do the rest. `data-place` is around an item and
 *  its own controls, which Tab reaches once the arrows have got there. `data-read` is on text that only holds the keyboard's
 *  place when its panel opens, so that it's read from there: Tab goes on from it, and never back to it. */
async function reachable(page: Page) {
  const total = await page.evaluate((PRESSABLE) => {
    const top = document.createElement("span");
    top.tabIndex = -1;
    top.id = "check-top";
    (document.querySelector("dialog:modal") ?? document.body).prepend(top); // outside a modal window nothing can be focused
    top.focus();
    const all = [...(document.querySelector("dialog:modal") ?? document).querySelectorAll<HTMLElement>(PRESSABLE)];
    const shown = all.filter((e) => e !== top && e.checkVisibility({ visibilityProperty: true }) && !(e as HTMLButtonElement).disabled && !e.closest("[inert]") && !e.matches('div[data-read][tabindex="-1"]:not([role])')); // switched off on purpose
    // How each looks without focus, and what's around it, to compare with later.
    const looks = new Map<Element, string>();
    const outline = (e: Element) => { const s = getComputedStyle(e); return s.outlineStyle === "none" ? "" : `${s.outlineStyle} ${s.outlineWidth} ${s.outlineColor} ${s.outlineOffset}`; };
    for (const e of shown) {
      e.dataset.tried = "no";
      for (let x: Element | null = e; x && !looks.has(x); x = x.parentElement) looks.set(x, outline(x));
    }
    // The page judges each place that Tab gets to by itself, just before the next Tab takes it on. Asking from outside after
    // every one took most of the time.
    const said: string[] = [];
    let last: Element | null = top, isOver = false;
    const judge = () => {
      const e = document.activeElement as HTMLElement | null;
      if (isOver || e === last) return;
      last = e;
      if (!e || e === document.body || e.dataset.tried === "yes") return void (isOver = true);
      e.dataset.tried = "yes";
      for (let x: HTMLElement | null = e; x; x = x.parentElement) {
        const now = outline(x);
        if (now && now !== looks.get(x) && parseFloat(getComputedStyle(x).outlineWidth) >= 1.5) return;
      }
      said.push(`Focus doesn't show on: ${e.outerHTML.slice(0, 140)}`);
    };
    const before = (e: KeyboardEvent) => {
      if (e.key !== "Tab") return;
      judge();
      if (isOver) e.preventDefault(); // what's left of the last few goes nowhere
    };
    window.addEventListener("keydown", before, true);
    Object.assign(window, { checkTab: { judged: () => { judge(); return isOver; }, end: () => { window.removeEventListener("keydown", before, true); return said; } } });
    return shown.length;
  }, PRESSABLE);
  type Its = { checkTab: { judged: () => boolean; end: () => string[] } };
  // Sixteen at once: they arrive in this order all the same, and waiting for each, with the page drawn in between, took up to
  // three times as long.
  const keys = await page.context().newCDPSession(page), tab = { key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 };
  for (let i = 0; i <= total; i += 16) {
    await Promise.all(Array.from({ length: 32 }, (_, n) => keys.send("Input.dispatchKeyEvent", { type: n % 2 ? "keyUp" : "rawKeyDown", ...tab })));
    if (await page.evaluate(() => (window as unknown as Its).checkTab.judged())) break;
  }
  await keys.detach();
  const found = await page.evaluate(() => (window as unknown as Its).checkTab.end());
  const missed = await page.evaluate(() => {
    const groups = new Set<Element>(), said: string[] = [];
    for (const e of document.querySelectorAll<HTMLElement>("[data-tried=no]")) {
      const item = e.closest("[data-item], [data-place]"), group = item?.closest<HTMLElement>("[data-arrows]");
      if (!group || (e !== item && group.dataset.arrows !== "list")) said.push(`Tab never reaches: ${e.outerHTML.slice(0, 140)}`);
      else if (!group.querySelector("[data-item][data-tried=yes]") && !groups.has(group)) {
        groups.add(group);
        said.push(`Tab never reaches anything in: ${group.outerHTML.slice(0, 140)}`);
      }
    }
    document.querySelectorAll<HTMLElement>("[data-tried]").forEach((e) => delete e.dataset.tried);
    document.getElementById("check-top")?.remove();
    return said;
  });
  return [...found, ...missed];
}
