export async function steps(page) {
  await page.waitForTimeout(1500);
  await page.screenshot({ path: "/tmp/r154/first.png" });
  console.log(await page.locator("[data-lane]").evaluateAll((a) => a.map((e) => [e.getAttribute("aria-label"), JSON.stringify(e.getBoundingClientRect())].join(" "))));
}
