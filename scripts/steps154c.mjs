export async function steps(page) {
  const wait = () => page.waitForTimeout(700);
  const drag = async (a, b) => { await page.mouse.move(a, 400); await page.mouse.down(); await page.mouse.move(b, 400, { steps: 8 }); await page.mouse.up(); await wait(); };
  const lane = page.locator("[data-lane]").nth(3);
  await page.waitForTimeout(1500);
  await page.screenshot({ path: "/tmp/r154/before.png", clip: { x: 346, y: 370, width: 796, height: 60 } });
  await drag(1049, 790); await drag(438, 524); await drag(526, 436); await drag(795, 1052);
  await page.mouse.click(200, 700); await lane.focus(); await page.keyboard.press("Escape"); await page.mouse.move(100, 700); await wait();
  await page.screenshot({ path: "/tmp/r154/after.png", clip: { x: 346, y: 370, width: 796, height: 60 } });
  console.log((await page.locator("aside, .side, body").last().innerText()).match(/changed[^\n]*/g));
}
