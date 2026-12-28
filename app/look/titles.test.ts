// No `title` on anything in the window: it opens a hint box, and hints are shown in the bar at the bottom. Put `hinted(words)`
// on it instead, from look/hinted.ts. What a component of ours calls `title`, such as Blank's heading, is its own.
import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { parseSync } from "vite";

interface Node { type: string; start: number; [key: string]: any }

/** What a part of the window is given. An object with `title` and one of these is spread onto one. */
const OF_AN_ELEMENT = /^(className|role|style|aria-.*|data-.*|on[A-Z].*)$/;

function boxes(file: string, code: string): string[] {
  const found: string[] = [], { program, errors } = parseSync(file, code);
  assert.deepEqual(errors, [], file);
  const at = (n: Node, what: string) => found.push(`${file}:${code.slice(0, n.start).split("\n").length} ${what}`);
  const key = (p: Node) => (p.type === "Property" ? String(p.key.name ?? p.key.value) : "");
  const walk = (n: any) => {
    if (Array.isArray(n)) return n.forEach(walk);
    if (!n || typeof n !== "object") return;
    if (n.type === "JSXOpeningElement" && /^[a-z]/.test(n.name.name ?? "")) {
      if (n.name.name === "title") at(n, "<title>");
      for (const a of n.attributes) if (a.name?.name === "title") at(a, `title= on <${n.name.name}>`);
    }
    if (n.type === "AssignmentExpression" && n.left.property?.name === "title" && n.left.object.name !== "document") at(n, ".title =");
    if (n.type === "CallExpression" && n.callee.property?.name === "setAttribute" && n.arguments[0]?.value === "title") at(n, 'setAttribute("title")');
    if (n.type === "ObjectExpression" && n.properties.some((p: Node) => key(p) === "title") && n.properties.some((p: Node) => OF_AN_ELEMENT.test(key(p)))) at(n, "title: among an element's props");
    Object.values(n).forEach(walk);
  };
  walk(program);
  return found;
}

test("nothing in the window has a title, which would open a hint box", () => {
  const files = globSync("{look,views,window,link}/**/*.{ts,tsx}").filter((f) => !f.endsWith(".test.ts"));
  assert.ok(files.length > 100, `only ${files.length} files`);
  assert.deepEqual(files.flatMap((f) => boxes(f, readFileSync(f, "utf8"))), []);
});

test("it sees each way of putting one there", () => {
  const all = `const a = <span title="x" />, b = <svg><title>x</title></svg>, c = { role: "group", title: "x" };
e.currentTarget.title = "x"; e.setAttribute("title", "x");
const d = <Blank title="fine" />, f = { title: "fine", text: "" }; document.title = "fine";`;
  assert.deepEqual(boxes("x.tsx", all).map((f) => f.slice(0, 7)), ["x.tsx:1", "x.tsx:1", "x.tsx:1", "x.tsx:2", "x.tsx:2"]);
});
