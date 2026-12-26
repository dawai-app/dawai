// The two ready-made players: their code is taken from their help pages when the window is built.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { codeOf, pageOf, PAGES } from "../ready.ts";

test("each of the two help pages has the code of its player on exactly one line", () => {
  for (const name of Object.values(PAGES)) assert.match(codeOf(name, readFileSync(pageOf(name), "utf8")), /^function loop\(/);
});

test("a page without that line, or with two, stops the build", () => {
  const line = '{"add": "player", "name": "a", "to": "x", "code": "function loop() {}"}';
  assert.equal(codeOf("p", `p\n\n${line}\n`), "function loop() {}");
  assert.throws(() => codeOf("p", "p\n"), /has 0 lines/);
  assert.throws(() => codeOf("p", `${line}\n${line}\n`), /has 2 lines/);
});
