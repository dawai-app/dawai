import assert from "node:assert/strict";
import { test } from "node:test";
import { colours as c, contrast, letters, trackColours, trackPaint } from "./tokens.ts";

const TEXT = 4.5, SHAPE = 3; // WCAG AA

function readable(what: string, front: string, back: string, least: number) {
  const got = contrast(front, back);
  assert.ok(got >= least, `${what}: ${front} on ${back} is ${got.toFixed(2)}, and needs ${least}`);
}

test("text is readable on every background", () => {
  for (const back of ["well", "ground", "raised", "lifted"] as const) {
    readable(`ink on ${back}`, c.ink, c[back], TEXT);
    readable(`dim on ${back}`, c.dim, c[back], TEXT);
  }
  for (const back of ["well", "ground", "raised"] as const) readable(`alarm on ${back}`, c.alarm, c[back], TEXT);
  readable("dark on ink", c.dark, c.ink, TEXT);
  readable("dark on alarm", c.dark, c.alarm, TEXT);
  readable("edge on ground", c.edge, c.ground, SHAPE);
  readable("edge on well", c.edge, c.well, SHAPE);
});

test("every track colour is readable, sounding and at rest", () => {
  trackColours.forEach((_, i) => {
    const p = trackPaint(i);
    readable(`track ${i + 1}: its name`, p.colour, c.ground, TEXT);
    readable(`track ${i + 1}: text on a sounding clip`, p.lit.text, p.lit.fill, TEXT);
    readable(`track ${i + 1}: text on a resting clip`, p.rest.text, p.rest.fill, TEXT);
    readable(`track ${i + 1}: notes on a resting clip`, p.rest.note, p.rest.fill, SHAPE);
    readable(`track ${i + 1}: notes in the editor`, p.editor.note, p.editor.fill, SHAPE);
    readable(`track ${i + 1}: dim text on its tint`, c.dim, p.tint, TEXT);
    readable(`track ${i + 1}: its dashed edge on its tint`, p.colour, p.tint, SHAPE);
    readable(`track ${i + 1}: sounding beside resting`, p.lit.fill, p.rest.fill, SHAPE);
  });
});

test("nothing is lettered smaller than 12", () => assert.ok(letters.small >= 12));
