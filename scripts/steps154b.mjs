export async function steps(page) {
  const wait = () => page.waitForTimeout(700), shot = async (n) => { await wait(); await page.screenshot({ path: `/tmp/r154/${n}.png` }); };
  const said = async () => [await page.locator(".song .spoken").textContent(), await page.locator(".notice").allTextContents()];
  const drag = async (a, b, y) => { await page.mouse.move(a, y); await page.mouse.down(); await page.mouse.move(b, y, { steps: 8 }); };
  await page.waitForTimeout(1500);
  await page.mouse.move(1049, 400); console.log("cursor", await page.locator("[data-lane]").nth(3).evaluate((e) => e.style.cursor));
  await drag(1049, 790, 400); await shot("trimming"); await page.mouse.up(); await wait();
  await drag(438, 524, 400); await page.mouse.up(); await shot("trimmed"); console.log(await said());
  await drag(526, 436, 400); await page.mouse.up(); await wait();
  await drag(787, 1052, 400); await page.mouse.up(); await shot("back"); console.log(await said());
  await page.mouse.click(441, 173); await wait();
  await page.mouse.click(600, 340); await wait();
  await page.keyboard.press("Meta+e"); await shot("split"); console.log(await said());
  await page.keyboard.press("Meta+r"); await wait(); await page.keyboard.type("Answer, later"); await shot("naming");
  await page.keyboard.press("Enter"); await shot("named"); console.log(await said(), await page.evaluate(() => document.activeElement?.getAttribute("aria-label")));
  await page.keyboard.press("Alt+Shift+ArrowLeft"); await page.keyboard.press("Alt+Shift+ArrowLeft"); await shot("keys"); console.log(await said());
}
