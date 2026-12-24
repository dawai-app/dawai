export async function steps(page) {
  const wait = (ms = 500) => page.waitForTimeout(ms);
  const strip = page.getByRole("slider", { name: "Place in the song" }), row = page.getByRole("slider", { name: "Tempo and signature changes" });
  const panel = page.getByRole("dialog", { name: "Tempo, signature and key" }), button = page.getByRole("button", { name: /^Tempo, signature and key: / });
  const notices = async (when) => console.log(when, "|", (await page.locator(".notice").allInnerTexts()).map((t) => t.replace(/\n/g, " ")).join(" / "), "| row:", await row.count() ? await row.getAttribute("aria-valuetext") : "none");
  const bars = async () => (await strip.getAttribute("aria-valuemax"));
  await wait(1500);
  console.log("bars", await bars(), await button.getAttribute("title"));
  const goBar = async (n) => { await strip.focus(); await page.keyboard.press("Home"); for (let i = 1; i < n; i++) { await page.keyboard.press("ArrowRight"); await wait(150); } await wait(); };
  const change = async (bar, what) => { await goBar(bar); await button.click(); const b = panel.getByRole("button", { name: new RegExp(`^Change the ${what} from bar`) }); console.log("asked for bar", bar, "position", await page.locator(".position").innerText(), "offers", await b.getAttribute("aria-label")); await b.click(); await wait(); };
  await change(5, "signature");
  await panel.getByRole("textbox", { name: "Beats in a bar" }).fill("3"); await panel.getByRole("textbox", { name: "Beats in a bar" }).press("Enter"); await wait();
  await page.keyboard.press("Escape"); await wait();
  await notices("3/4 at bar 5");
  await page.keyboard.press("Meta+z"); await wait(800);
  await notices("after Cmd+Z of the top number");
  await page.keyboard.press("Meta+Shift+z"); await wait(800);
  await change(9, "tempo");
  await panel.getByRole("textbox", { name: "Tempo" }).fill("140"); await panel.getByRole("textbox", { name: "Tempo" }).press("Enter"); await wait();
  await page.keyboard.press("Escape"); await wait();
  await goBar(1); await button.click(); await panel.getByRole("radio", { name: "Glide to it" }).click(); await wait(); await page.keyboard.press("Escape"); await wait();
  await notices("tempo at bar 9, gliding");
  await page.screenshot({ path: "/tmp/r154/shots/row.png" });
  const x = async (bar) => { const box = await row.boundingBox(); return box.x + await page.evaluate(([b, w]) => 0, [bar, box.width]); };
  // Keyboard: along the marks, move, onto the other signature, and onto the start.
  await row.focus(); await notices("row focused");
  await page.keyboard.press("Alt+ArrowRight"); await wait(800); await notices("Option Right on the first mark");
  await page.keyboard.press("Alt+ArrowLeft"); await wait(800); await notices("Option Left");
  await change(3, "signature");
  await panel.getByRole("textbox", { name: "Beats in a bar" }).fill("7"); await panel.getByRole("textbox", { name: "Beats in a bar" }).press("Enter"); await wait();
  await page.keyboard.press("Escape"); await wait();
  await row.focus(); await page.keyboard.press("ArrowLeft"); await page.keyboard.press("ArrowLeft"); await notices("on the first mark");
  for (let i = 0; i < 4; i++) { await page.keyboard.press("Alt+ArrowRight"); await wait(800); await notices("Option Right"); if (await page.locator(".notice", { hasText: "took the place" }).count()) break; }
  await page.screenshot({ path: "/tmp/r154/shots/replaced.png" });
  for (let i = 0; i < 8; i++) { await page.keyboard.press("Alt+ArrowLeft"); await wait(600); if (await page.locator(".notice", { hasText: "at the start" }).count()) break; }
  await notices("moved left to the start");
  // The pointer: click a mark for its panel, then drag it.
  const box = await row.boundingBox(), end = Number(await bars());
  await row.focus(); await page.keyboard.press("ArrowRight"); await page.keyboard.press("ArrowRight"); await page.keyboard.press("Enter"); await wait();
  console.log("panel by Enter", await panel.isVisible());
  await page.screenshot({ path: "/tmp/r154/shots/panel.png" });
  await page.keyboard.press("Escape"); await wait();
  console.log("keyboard back on row", await row.evaluate((e) => e === document.activeElement));
  const at = box.x + box.width * 0.3;
  let found;
  for (let px = box.x + 2; px < box.x + box.width; px += 8) { await page.mouse.move(px, box.y + 8); if (await row.evaluate((e) => e.style.cursor === "pointer")) { found = px; break; } }
  console.log("first mark under the pointer at", found);
  await page.mouse.move(found + 4, box.y + 8); await page.mouse.down(); await page.mouse.move(found + 120, box.y + 8, { steps: 8 }); await wait(200);
  await page.screenshot({ path: "/tmp/r154/shots/drag.png" });
  await notices("while dragging"); await page.mouse.up(); await wait(800); await notices("let go");
  // Play across the glide.
  await goBar(1); await page.getByRole("button", { name: "Play", exact: true }).click(); await wait(6000);
  console.log("playing", await button.getAttribute("title"), await page.locator(".position").innerText());
  await page.screenshot({ path: "/tmp/r154/shots/playing.png" });
  await page.keyboard.press("Space"); await wait();
  // Delete them all from the row: the row goes and the keyboard goes to the ruler.
  for (let i = 0; i < 4 && await row.count(); i++) { await row.focus(); await page.keyboard.press("Delete"); await wait(800); await notices("Delete"); }
  console.log("keyboard on ruler", await strip.evaluate((e) => e === document.activeElement));
}
