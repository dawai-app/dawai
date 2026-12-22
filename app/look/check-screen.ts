// What every screen in dawai must pass. Call it from a screen's own test, in each state worth checking.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import type { Page } from "playwright";

const axe = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");

/** Everything wrong with the page as it stands, in words. Empty when it's fine. */
export async function problems(page: Page): Promise<string[]> {
  return [...(await readable(page)), ...(await reachable(page))];
}

/** Contrast, names for screen readers, sizes to press, and lettering of at least 12 px. */
async function readable(page: Page) {
  await page.evaluate(axe);
  return page.evaluate(async () => {
    const { axe } = window as unknown as { axe: { run: (options: object) => Promise<{ violations: { help: string; nodes: { html: string; any: { message: string }[] }[] }[] }> } };
    const found = (await axe.run({ runOnly: ["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"] })).violations.flatMap((v) =>
      v.nodes.map((n) => `${v.help}: ${n.html.slice(0, 140)} ${n.any[0]?.message ?? ""}`));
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

/** Goes through the page with Tab: everything that can be pressed is reached, and shows it. In a group with
 *  `data-item`s, one of them has to be: arrow keys do the rest. */
async function reachable(page: Page) {
  const total = await page.evaluate(() => {
    const all = [...document.querySelectorAll<HTMLElement>("button, input, select, textarea, a[href], [role=slider], [tabindex]")];
    const shown = all.filter((e) => e.checkVisibility({ visibilityProperty: true }) && !(e as HTMLButtonElement).disabled);
    shown.forEach((e) => (e.dataset.tried = "no"));
    (document.activeElement as HTMLElement | null)?.blur();
    return shown.length;
  });
  const found = new Set<string>();
  for (let i = 0; i <= total; i++) {
    await page.keyboard.press("Tab");
    const said = await page.evaluate(() => {
      const e = document.activeElement as HTMLElement | null;
      if (!e || e === document.body || e.dataset.tried === "yes") return "end";
      e.dataset.tried = "yes";
      let ring = false;
      for (let x: HTMLElement | null = e; x && !ring; x = x.parentElement) {
        const s = getComputedStyle(x);
        ring = s.outlineStyle !== "none" && parseFloat(s.outlineWidth) >= 1.5;
      }
      return ring ? "" : `Focus doesn't show on: ${e.outerHTML.slice(0, 140)}`;
    });
    if (said === "end") break;
    if (said) found.add(said);
  }
  const missed = await page.evaluate(() => {
    const no = [...document.querySelectorAll<HTMLElement>("[data-tried=no]")].filter((e) => !e.closest("[data-item]"));
    document.querySelectorAll<HTMLElement>("[data-tried]").forEach((e) => delete e.dataset.tried);
    return no.map((e) => `Tab never reaches: ${e.outerHTML.slice(0, 140)}`);
  });
  return [...found, ...missed];
}
