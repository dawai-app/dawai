// The code of the two ready-made players, taken from their help pages when the window is built. It's the only thing the window
// takes from `crates`: see AGENTS.md.
import { readFileSync } from "node:fs";
import type { Plugin } from "vite";

export const PAGES = { vary: "vary-the-notes", repeat: "repeat-some-notes" } as const;
export const pageOf = (name: string) => new URL(`../crates/tools/src/help/${name}.txt`, import.meta.url);

/** `code` from the one line of a page that adds a player. */
export function codeOf(name: string, page: string): string {
  const lines = page.split("\n").filter((l) => l.startsWith('{"add": "player"'));
  if (lines.length !== 1) throw new Error(`${name}.txt has ${lines.length} lines that add a player. It needs exactly one.`);
  const { code } = JSON.parse(lines[0]!) as { code?: unknown };
  if (typeof code !== "string" || !code) throw new Error(`${name}.txt: the line that adds its player has no code.`);
  return code;
}

const ID = "virtual:ready-players";

export function readyPlayers(): Plugin {
  return {
    name: "ready-players",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    load(id) {
      if (id !== `\0${ID}`) return;
      const codes = Object.fromEntries(Object.entries(PAGES).map(([which, name]) => {
        this.addWatchFile(pageOf(name).pathname);
        return [which, codeOf(name, readFileSync(pageOf(name), "utf8"))];
      }));
      return `export default ${JSON.stringify(codes)};`;
    },
  };
}
