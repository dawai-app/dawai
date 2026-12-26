// "Change" on what "Put in the song" put, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();

test("Change moves the copy from a small form, the notice says the new bars, and a refusal can show the clip in Song", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  const put = page.locator(".editor").getByRole("button", { name: "Put in the song" }), form = page.getByRole("dialog", { name: /^Where “.+” goes$/ });
  await page.getByText("Answer", { exact: true }).first().click();
  /** What dawai answers next: a copy at so many beats, for so long. */
  const comes = (id: string, at: number, long: number) => page.evaluate(([id, at, long]) => {
    const { pretend: p } = window as unknown as Its, bass = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.acts = { did: [{ made: { id, kind: "clip", in: bass, name: "Answer", loop: 4, from: 0, at, for: long } } as never], ids: { "?copy0": id as never } };
  }, [id, at, long] as const);

  await comes("c9000", 84, 4);
  await put.click();
  await says(page, "Put “Answer” in the song, bar 22.");
  // Everything in Song is picked, the copy too. What was picked goes over to the copy that takes its place.
  await page.getByRole("tab", { name: /^Song/ }).or(page.getByRole("button", { name: /^Song/ })).or(page.getByRole("radio", { name: /^Song/ })).first().click();
  await page.locator("[data-lane]").first().focus();
  await page.keyboard.press("ControlOrMeta+a");
  const picked = page.getByRole("status").filter({ hasText: /^\d+ clips selected$/ }), all = await picked.textContent();

  await page.getByRole("button", { name: "Change where it goes" }).click();
  await form.waitFor();
  assert.deepEqual([await form.getByLabel("From bar").inputValue(), await form.getByLabel("Bars").inputValue()], ["22", "1"]);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  await form.getByLabel("From bar").fill("none");
  await form.getByLabel("From bar").press("Enter");
  await form.getByText("Type a bar number, from 1.").waitFor();

  await comes("c9001", 96, 16);
  await pretend(page, (p) => { p.acts!.did.unshift({ gone: p.song.get("c9000" as never)! }); });
  await form.getByLabel("From bar").fill("25");
  await form.getByLabel("Bars").fill("4");
  await form.getByLabel("Bars").press("Enter");
  await says(page, "Put “Answer” in the song, bars 25–28.");
  await form.waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await picked.textContent(), all);

  // Someone else has changed it since.
  await pretend(page, (p) => {
    p.by("a2", { set: "c9001" as never, field: "name", now: "Answer" });
    p.refusal = { wrong: "Moss changed it since", why: "changed_since", causes: [{ who: "a2", number: p.number }] };
  });
  await page.getByRole("button", { name: "Change where it goes" }).click();
  await form.getByLabel("From bar").fill("30");
  await form.getByRole("button", { name: "Change" }).click();
  await says(page, "Moss changed “Answer” since, so it can’t be changed from here. Drag the clip or its ends instead.");
  await form.waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Show it", exact: true }).click();
  await page.locator(".song").waitFor();
  await page.getByRole("status").filter({ hasText: "Bass, 25.1, “Answer” selected" }).waitFor({ state: "attached" });
  assert.deepEqual(faults, []);
});
