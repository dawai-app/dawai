// For tests of the window on a song that a program sends it: what they do to that program and to the page.
import type { Page } from "playwright";
import type { Pretend } from "../link/pretend.ts";
import type { Dawai } from "../link/dawai.ts";

export type Its = { pretend: Pretend; dawai: Dawai };
/** Does something with the program that's pretended. */
export const pretend = <T>(page: Page, f: (p: Pretend) => T) => page.evaluate(`(${f})(window.pretend)`) as Promise<T>;
export const knob = (page: Page) => page.getByRole("slider", { name: "Energy" });
export const says = (page: Page, text: string | RegExp) => page.locator(".notice", { hasText: text }).waitFor();
export const frames = (page: Page, n = 4) => page.evaluate(async (n) => { for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame); }, n);

export async function turn(page: Page, up: number) {
  const b = (await knob(page).boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - up, { steps: 5 });
}
