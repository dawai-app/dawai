// In Sound, every track's devices stand side by side in the whole song. A press on one goes to its track's graph.
import type { Page } from "playwright";

export const wholeSong = async (page: Page) => {
  await page.getByRole("tab", { name: "Whole song", exact: true }).click();
  await page.locator(".song-card").first().waitFor();
};

/** The graph of the track that's pressed in the list at the left. */
export const graphOf = async (page: Page, track: string) => {
  await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: track, exact: true }).click();
  return page.locator(".patch");
};
