import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";

const look = import.meta.dirname;
const outside = (file: string, text: string) => [...text.matchAll(/(?:from|import|import\(|require\()\s*["']([^"']+)["']/g)].map((m) => m[1]!)
  .filter((to) => (to.startsWith(".") ? relative(look, join(dirname(file), to)).startsWith("..") : to.startsWith("/") || to === "electron"));

test("the look imports only packages and itself: it knows nothing about the song, the engine or Electron", () => {
  const files = globSync("**/*.{ts,tsx,css}", { cwd: look }).filter((f) => f !== "alone.test.ts"); // it quotes some below
  assert.ok(files.length > 10);
  assert.deepEqual(files.flatMap((f) => outside(join(look, f), readFileSync(join(look, f), "utf8")).map((to) => `${f} imports ${to}`)), []);
});

test("and that check finds one that does", () => {
  assert.deepEqual(outside(join(look, "controls/dials.tsx"), `import { a } from "../../views/model.ts"; import "../look.css"; import x from "react"; await import("electron");`), ["../../views/model.ts", "electron"]);
});
