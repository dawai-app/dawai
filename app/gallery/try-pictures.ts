// A try: three pictures as text.
import { settled, openGallery } from "./open.ts";
const gallery = await openGallery();
const { page } = await gallery.open("view=Song&pretend");
const shot = async (name: string) => { await settled(page); console.log(`PICTURE ${name} ${(await page.screenshot()).toString("base64")}`); };
await page.getByRole("button", { name: /^Energy: moves/ }).click();
await page.getByRole("button", { name: "+ Move something else…" }).click();
await page.locator(".tempo [data-pick=can]").waitFor();
await shot("picking");
await page.getByRole("button", { name: /Have Energy move the tempo/ }).click();
await page.getByRole("slider", { name: "How far Energy moves the tempo" }).waitFor();
await shot("list");
await page.keyboard.press("Escape");
await page.getByRole("button", { name: /^Tempo, signature and key: / }).click();
await page.getByRole("button", { name: "What moves this" }).waitFor();
await shot("panel");
await gallery.close();
process.exit(0);
