// What a person sees of a page, for the tests of the views.
import type { Locator, Page } from "playwright";

/** The view that's shown. */
export const shows = (page: Page) => page.getByRole("tab", { selected: true }).first().textContent();
/** What has the keyboard. */
export const focused = (page: Page) => page.evaluate(() => { const e = document.activeElement as HTMLElement; return { id: e.id, name: e.getAttribute("aria-label") ?? e.textContent ?? "", ring: getComputedStyle(e).outlineStyle }; });
/** Really on the screen. The browser can leave out a panel that it still calls visible. */
export const seen = (panel: Locator) => panel.evaluate((e) => { const r = e.getBoundingClientRect(); return e.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); });
/** The sound goes away, or another word for how it is. */
export const cut = (page: Page, to?: string) => page.evaluate((t) => (window as unknown as { cutSound: (t?: string) => void }).cutSound(t), to);
