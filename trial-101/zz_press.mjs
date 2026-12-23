import { openGallery, settled } from "../gallery/open.ts";
import * as o from "../gallery/open.ts";
const g = await openGallery();
try {
 for (const agents of [0,1]) for (const how of ["mouse","slowed"]) {
  const r = await g.open(`view=Song&pretend&agents=${agents}`), page = r.page; page.setDefaultTimeout(4000);
  if (how==="slowed"){ const c=await page.context().newCDPSession(page); await c.send("Emulation.setCPUThrottlingRate",{rate:4}); }
  const b = page.locator(".topbar").getByRole("button",{name:"Connect an agent"});
  const n = () => page.locator(".steps").count();
  const out=[];
  for (const delay of [0,20,80,150,400,1200]) {
    await b.click(); await page.locator(".steps li").first().waitFor();
    await b.click({delay}); await settled(page); await new Promise(f=>setTimeout(f,400));
    const closed = await n()===0;
    if(!closed){await page.keyboard.press("Escape"); await page.locator(".steps").waitFor({state:"detached"});}
    // and a slow press opens it, and it stays
    await b.click({delay}); await settled(page); await new Promise(f=>setTimeout(f,300)); const opens = await n()===1;
    // copy, then outside, then the button by script
    await page.locator(".steps").getByRole("button",{name:"Copy",exact:true}).first().click({delay:80}); const stays = await n()===1;
    await page.mouse.click(720,700,{delay:80}); await settled(page); await new Promise(f=>setTimeout(f,300)); const outside = await n()===0;
    await b.evaluate(e=>e.click()); await settled(page); const script = await n()===1;
    await page.keyboard.press("Escape"); await page.locator(".steps").waitFor({state:"detached"});
    out.push(`${delay}ms closes ${closed} opens ${opens} copy-stays ${stays} outside-closes ${outside} by-script-opens ${script}`);
  }
  console.log(`agents=${agents} ${how}\n  `+out.join("\n  "), "faults", JSON.stringify(r.faults));
 }
} finally { await g.close?.(); process.exit(0); }
