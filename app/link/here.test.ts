// Which of what happens to a window says that the person is there.
import assert from "node:assert/strict";
import { test } from "node:test";
import { attend } from "./here.ts";

test("the focus, a press and a key say it, a window that's only seen doesn't, and it can be called off", () => {
  const page = new EventTarget(), was = { document: globalThis.document, add: globalThis.addEventListener, remove: globalThis.removeEventListener };
  let focus = false, said = 0;
  Object.assign(globalThis, { document: { hasFocus: () => focus }, addEventListener: page.addEventListener.bind(page), removeEventListener: page.removeEventListener.bind(page) });
  try {
    const dawai = { here: () => { said++; }, isAttended: () => false }, happens = (what: string) => { const before = said; page.dispatchEvent(new Event(what)); return said - before; };
    const over = attend(dawai);
    assert.deepEqual([said, dawai.isAttended()], [0, false], "it opened behind another app");
    focus = true;
    assert.equal(dawai.isAttended(), true);
    assert.deepEqual(["focus", "pointerdown", "keydown", "blur", "visibilitychange", "pointermove", "wheel"].map(happens), [1, 1, 1, 0, 0, 0, 0]);
    over();
    assert.deepEqual([happens("focus"), happens("keydown"), dawai.isAttended()], [0, 0, false]);
    attend(dawai);
    assert.equal(said, 4, "it has the focus already");
  } finally {
    Object.assign(globalThis, { document: was.document, addEventListener: was.add, removeEventListener: was.remove });
  }
});
