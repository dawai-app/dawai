// For tests of the window on a song that a program sends it: what they do to that program and to the page.
import type { Page } from "playwright";
import type { Pretend } from "../link/pretend.ts";
import type { Dawai } from "../link/dawai.ts";
import { settled } from "./open.ts";

export type Its = { pretend: Pretend; dawai: Dawai };
/** Does something with the program that's pretended. */
export const pretend = <T>(page: Page, f: (p: Pretend) => T) => page.evaluate(`(${f})(window.pretend)`) as Promise<T>;
/** The browser's halves, its headings that fold, and folding some of them away. */
export const half = (page: Page, name: "Devices" | "Files") => page.locator(".sounds").getByRole("radiogroup", { name: "Show" }).getByRole("radio", { name, exact: true });
export const heading = (page: Page, name: string) => page.locator(".sounds .fold > button").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
export const fold = async (page: Page, ...names: string[]) => { for (const name of names) await heading(page, name).click(); };
export const knob = (page: Page) => page.getByRole("slider", { name: "Energy" });
export const says = (page: Page, text: string | RegExp) => page.locator(".notice", { hasText: text }).waitFor();
export const frames = (page: Page, n = 4) => page.evaluate(async (n) => { for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame); }, n);

/** What was just done has been asked for, answered and drawn. What the window shows at once can come long before that, and
 *  the keyboard moves only after it. So wait for this before the next step, when that needs either. */
export const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await frames(page); await settled(page); };

/** Opens the Loudness panel by Master's button, unless it's open. A press beside it shuts it. */
export const loudness = async (page: Page) => {
  const panel = page.getByRole("dialog", { name: "Loudness" });
  if (!(await panel.isVisible())) await page.locator(".button.lufs:visible").first().click();
  await panel.getByRole("heading", { name: "Loudness" }).waitFor();
  return panel;
};

export async function turn(page: Page, up: number) {
  const b = (await knob(page).boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - up, { steps: 5 });
}

/** Capture is two presses: the top bar's button, which asks how many bars, and the panel's own. */
export async function capture(page: Page) {
  await page.locator(".topbar .keeps button").press("Enter");
  await page.getByRole("dialog", { name: "Capture" }).getByRole("button", { name: "Capture" }).press("Enter");
}
