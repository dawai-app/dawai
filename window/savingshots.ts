// Pictures of saving for chief-designer-1: it fails, just after Cmd S; and pretend=other. Into /work/shots/saving
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
import { mkdirSync } from "node:fs";
const g = await openGallery(), to = "/work/shots/saving"; mkdirSync(to, { recursive: true });
try {
  for (const scene of ["failing", "other"]) {
    const { page } = await g.open(`view=Song&pretend=${scene}&agents=0`);
    await page.setViewportSize({ width: 1080, height: 800 });
    if (scene === "failing") {
      await page.getByRole("button", { name: "Not saved" }).waitFor();
      await page.locator(".topbar").getByRole("button", { name: "Connect an agent" }).waitFor();
      await page.keyboard.press("Meta+s");
      await page.getByRole("dialog", { name: "Not saved" }).waitFor();
    }
    await settled(page);
    await page.screenshot({ path: `${to}/${scene}-1080.png` });
    console.log(scene);
  }
} finally { await g.close(); }
