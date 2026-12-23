// Records every text the Grid button has while other clips are shown, then checks zoom in Song still works.
const { chromium } = require("/opt/aaw/node_modules/playwright");
(async () => {
  const b = await chromium.launch();
  try {
    const p = await b.newPage({ viewport: { width: 1440, height: 900 } }); p.setDefaultTimeout(5000);
    p.on("pageerror", (e) => console.log("ERROR", e.message));
    const grid = () => p.locator("button", { hasText: /^Grid: / }).first().innerText();
    await p.goto("http://localhost:5310/?view=Clips&state=usual"); await p.locator(".editor").waitFor(); await p.waitForTimeout(400);
    await p.evaluate(() => { window.said = []; new MutationObserver((cs) => cs.forEach((c) => /^Grid: /.test(c.oldValue || "") && said.push(c.oldValue + " -> " + c.target.data))).observe(document.body, { subtree: true, characterData: true, characterDataOldValue: true }); });
    for (const n of ["Toms", "Whole phrase", "Stabs", "Toms"]) {
      await p.locator(".tile", { hasText: n }).press("Alt+Enter"); await p.locator(".editor .bar", { hasText: n }).waitFor(); await p.waitForTimeout(300);
      console.log(n, await grid(), JSON.stringify(await p.evaluate(() => said)));
    }
    await p.screenshot({ path: "/work/shots/w-clips.png" });
    for (const t of ["Automation", "Fills"]) { await p.locator(".editor").getByText(t, { exact: true }).first().click(); await p.waitForTimeout(300); await p.screenshot({ path: `/work/shots/w-${t}.png` }); }
    console.log("tabs", JSON.stringify(await p.evaluate(() => said)));
    await p.goto("http://localhost:5310/?view=Sound&state=usual"); await p.waitForTimeout(700); await p.screenshot({ path: "/work/shots/w-sound.png" });
    await p.goto("http://localhost:5310/?view=Song&state=usual"); await p.locator(".ruler-strip").waitFor(); await p.waitForTimeout(400);
    for (const k of ["+", "+", "+", "+"]) await p.keyboard.press(k); await p.waitForTimeout(200); console.log("Song zoomed", await grid());
    await p.screenshot({ path: "/work/shots/w-song.png" }); await p.keyboard.press("0"); await p.waitForTimeout(200); console.log("Song whole", await grid());
  } finally { await b.close(); }
})();
