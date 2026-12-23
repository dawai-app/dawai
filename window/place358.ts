import { openGallery } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery(), at = (p: any) => p.evaluate(() => { const e = document.activeElement!; return e === document.body ? "nothing" : `${(e as HTMLElement).innerText.slice(0, 30)}|${e.getAttribute("aria-label")}`; });
for (const name of ["Stop agents", "Keep what I’m hearing", "Mute Bass"]) {
  const { page } = await g.open("view=Song&pretend"), lost = page.getByText("Reconnecting to the sound…");
  await page.getByRole("button", { name, exact: true }).focus();
  await page.evaluate(() => (window as any).pretend.cut(true)); await lost.waitFor(); const during = await at(page);
  await page.evaluate(() => { (window as any).pretend.down = false; }); await lost.waitFor({ state: "detached" }); const after = await at(page);
  await page.keyboard.press("Tab"); console.log(`${name}: during ${during}, after ${after}, then Tab: ${await at(page)}`);
}
await g.close();
