const { chromium } = require("/opt/aaw/node_modules/playwright");
(async () => {
  const b = await chromium.launch();
  try {
    const p = await b.newPage({ viewport: { width: 1440, height: 900 } }); p.setDefaultTimeout(5000);
    p.on("pageerror", (e) => console.log("ERROR", e.message));
    const step = async (n, f) => { try { console.log(n + ":", JSON.stringify(await f())); } catch (e) { console.log(n + ": FAILED", e.message.split("\n")[0]); } };
    const go = async (q) => { await p.goto("http://localhost:5310/?view=Song&" + q); await p.locator(".ruler-strip").waitFor(); await p.waitForTimeout(400); };
    const shot = (n) => p.screenshot({ path: `/work/shots/x-${n}.png` }), T = (n) => p.locator(`section[aria-label="${n}"]`), wait = (n = 250) => p.waitForTimeout(n);
    const cur = () => p.locator("[aria-current=true]").allTextContents(), notes = () => p.locator(".lane.notes canvas").first().getAttribute("aria-label"), isOpen = () => p.locator(".song-track.open").evaluateAll((e) => e.map((x) => x.getAttribute("aria-label")));
    await go("state=usual");
    const lane = async (n) => (await T(n).locator(".timeline").first().boundingBox());
    const at = async (n, bar) => { const l = await lane(n); return [l.x + (l.width * (bar - 0.5)) / 72, l.y + 20]; }; // whole song: 72 bars
    await step("click a lane selects", async () => { const r = []; for (const n of ["Kick", "Dust"]) { await p.mouse.click(...await at(n, 3)); await wait(60); r.push(await cur()); } return r; });
    await step("M and S on Dust", async () => { await p.keyboard.press("m"); await p.keyboard.press("s"); await wait(); await shot("mute-solo"); const r = await T("Dust").locator(".two button").allTextContents(); await p.keyboard.press("m"); await p.keyboard.press("s"); return r; });
    await step("double-click the empty lane", async () => { await p.mouse.dblclick(...await at("Voice", 3)); await wait(); return isOpen(); });
    await step("double-click Bass at bar 45 (Rolling)", async () => { const was = await p.locator(".position").textContent(); await p.mouse.dblclick(...await at("Bass", 45)); await wait(); await shot("dbl"); return [await isOpen(), await notes(), await cur(), was, await p.locator(".position").textContent()]; });
    await step("again: never closes", async () => { const l = await lane("Bass"); await p.mouse.dblclick(l.x + 300, l.y + 20); await wait(); return [await isOpen(), await notes()]; });
    const side = async (d) => { const l = await lane("Bass"); await p.mouse.move(l.x + 300, l.y + 20); await p.mouse.wheel(d, 0); await wait(); };
    await step("scrolled away, then back", async () => { const r = []; await side(-6000); r.push(await notes()); await shot("away2"); await side(4000); await p.keyboard.press("0"); await wait(); r.push(await notes()); return r; });
    // The bar beside the ruler while the page scrolls under it
    await p.setViewportSize({ width: 1440, height: 700 }); await go("state=usual&open=bass");
    await step("bar under the ruler", async () => { const r = []; await T("Bass").locator(".timeline").first().click({ position: { x: 300, y: 20 } }); for (const y of [205, 225]) { await p.locator(".song").evaluate((e, y) => { e.scrollTop = y; }, y); await wait(150); await p.screenshot({ path: `/work/shots/x-bar-${y}.png`, clip: { x: 120, y: 130, width: 420, height: 160 } }); r.push(await p.locator(".song").evaluate((e) => [e.scrollTop, document.querySelector(".ruler").getBoundingClientRect().bottom, document.querySelector(".song-track.selected .head").getBoundingClientRect().top])); } return r; });
    await step("press a box in the open Sound", async () => { const box = T("Bass").locator('[data-tab="sound"] .node', { hasText: "Filter" }).first(); await box.scrollIntoViewIfNeeded(); await box.locator("button").first().click(); await wait(); await shot("box"); return true; });
    await step("double-click the box opens it", async () => { await T("Bass").locator('[data-tab="sound"] .node', { hasText: "Filter" }).first().locator("button").first().dblclick(); await wait(); await shot("box-open"); return p.locator(".box-panel").count(); });
    await p.setViewportSize({ width: 1440, height: 900 });
    await go("state=live&examples=broken&open=bass"); await step("a failed tool", async () => { await p.getByRole("button", { name: "Broken tool" }).click(); await wait(); await shot("broken"); await p.getByRole("button", { name: "Try again: Broken tool" }).click(); await wait(); return p.locator(".broken").count(); });
    await go("state=live"); await step("playing from Clips: double-click Bass", async () => { await p.mouse.dblclick(...await at("Bass", 45)); await wait(); await shot("live-dbl"); return [await isOpen(), await notes()]; });
    await step("clip mark", async () => { const out = []; for (const [w, q] of [[1440, "trouble"], [1440, "trouble&open=kick"]]) { await p.setViewportSize({ width: w, height: 900 }); await go("state=" + q);
      const h = T("Kick").locator(".head"); out.push(await h.evaluate((e) => { const r = (x) => { const b = e.querySelector(x)?.getBoundingClientRect(); return b && [b.x, b.y, b.width, b.height].map(Math.round); }; return { clip: r(".clipped"), name: r(".track-name"), launches: r(".launches"), level: r(".level"), head: [e.getBoundingClientRect().x, e.getBoundingClientRect().y].map(Math.round) }; }));
      const b = await h.boundingBox(); await p.screenshot({ path: `/work/shots/x-clip-${out.length}.png`, clip: { x: b.x - 14, y: b.y - 4, width: 420, height: 130 } }); }
      await T("Kick").locator(".track-name").evaluate((e) => { e.lastChild.textContent = "Kick, the second take"; }); await wait(60); const b = await T("Kick").locator(".head").boundingBox(); await p.screenshot({ path: "/work/shots/x-clip-long.png", clip: { x: b.x - 14, y: b.y - 4, width: 420, height: 130 } });
      const l = await T("Kick").locator(".head .level").boundingBox(); await p.mouse.click(l.x + l.width * 0.9, l.y + l.height / 2); await wait(); await p.screenshot({ path: "/work/shots/x-clip-high.png", clip: { x: b.x - 14, y: b.y - 4, width: 420, height: 130 } });
      const open = await isOpen(); await T("Kick").locator(".clipped").click(); await wait(); out.push(["cleared", await T("Kick").locator(".clipped").count(), "track still", open, await isOpen()]); return out; });
    await step("typing a level", async () => { await p.setViewportSize({ width: 1440, height: 900 }); await go("state=usual"); const h = async () => (await T("Hats").boundingBox()).y, was = await h(); await T("Kick").locator("[role=slider]").first().press("Enter"); await wait(); const b = await T("Kick").locator(".head").boundingBox(); await p.screenshot({ path: "/work/shots/x-typing.png", clip: { x: b.x - 14, y: b.y - 4, width: 420, height: 130 } }); return ["inputs", await T("Kick").locator(".typing input").count(), "next track moved", (await h()) - was]; });
    for (const q of ["full", "sevens", "trouble", "empty"]) await step("state " + q, async () => { await p.goto("http://localhost:5310/?view=Song&state=" + q); await wait(600); await shot("s-" + q); return true; });
    await p.setViewportSize({ width: 1100, height: 760 }); await go("state=clips&open=bass"); await shot("narrow");
  } finally { await b.close(); }
})();
