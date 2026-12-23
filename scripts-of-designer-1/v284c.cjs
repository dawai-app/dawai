const { chromium } = require("/opt/aaw/node_modules/playwright");
(async () => { const b = await chromium.launch(); try {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } }); p.setDefaultTimeout(4000); p.on("pageerror", (e) => console.log("ERROR", e.message));
  await p.goto("http://localhost:5310/?view=Song&state=trouble"); await p.locator(".ruler-strip").waitFor(); await p.waitForTimeout(400);
  const T = (n) => p.locator(`section[aria-label="${n}"]`), y = async () => (await T("Hats").boundingBox()).y, was = await y(), s = T("Kick").getByRole("slider").first(), box = await s.boundingBox();
  await s.dblclick({ position: { x: box.width * 0.4, y: box.height / 2 } }); await p.waitForTimeout(200); let n = await T("Kick").locator(".typing input").count(); console.log("typing after a double click", n);
  if (!n) { await s.focus(); for (const k of ["Enter", "5"]) { await p.keyboard.press(k); await p.waitForTimeout(150); n = await T("Kick").locator(".typing input").count(); console.log("after", k, n); if (n) break; } }
  const h = await T("Kick").locator(".head").boundingBox(); await p.screenshot({ path: "/work/shots/x-typing.png", clip: { x: h.x - 14, y: h.y - 4, width: 420, height: 130 } }); console.log("next track moved", (await y()) - was);
  await p.keyboard.press("Escape"); const l = await T("Bass").locator(".timeline").first().boundingBox(); await p.mouse.dblclick(l.x + l.width * 44.5 / 72, l.y + 20); await p.waitForTimeout(300);
  console.log("opened", await p.locator(".song-track.open").getAttribute("aria-label"), await p.locator(".lane.notes canvas").first().getAttribute("aria-label")); await p.screenshot({ path: "/work/shots/x-final.png" });
} finally { await b.close(); } })();
