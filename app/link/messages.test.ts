// Every example in crates/link/messages/ is what the types say, and nothing more. link's tests read the same files.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const here = fileURLToPath(new URL(".", import.meta.url)), folder = join(here, "../../crates/link/messages");
const files = readdirSync(folder).filter((f) => !f.startsWith(".")), read = (f: string) => readFileSync(join(folder, f), "utf8");
/** Which type a file has to be, by its name. */
const OTHERS: Record<string, string> = { "window-hello-place.json": "HelloAgain", "dawai-place.json": "Droppable", "window-hello-file.json": "HelloFile", "window-hello-sound.json": "HelloSound", "dawai-no-file.json": "NoFile", "dawai-no-sound.json": "NoFile", "dawai-ready.json": "Ready", "dawai-ready-sound.json": "Ready", "dawai-took.json": "Took", "dawai-read.json": "Read", "dawai-read-same.json": "Read", "window-hello-rack.json": "HelloRack", "window-hello-rack-instead.json": "HelloRack", "dawai-read-rack.json": "RackRead", "dawai-no-rack.json": "NoFile", "window-hello-app.json": "HelloApp", "window-hello-app-song.json": "HelloApp", "dawai-picked.json": "Picked", "dawai-picked-song.json": "Picked", "dawai-no-folder.json": "NotPicked", "window-hello-folders.json": "HelloFolders", "window-open_folder.json": "AskOfFolders", "window-look_again.json": "AskOfFolders", "window-remove_folder.json": "AskOfFolders", "window-sounds.json": "AskOfFolders", "window-sounds-search.json": "AskOfFolders", "window-rows.json": "AskOfFolders", "window-rows-in.json": "AskOfFolders", "dawai-rows.json": "OfFolders", "window-hello-folders-songs.json": "HelloFolders", "window-find_songs.json": "AskOfFolders", "window-rename_song.json": "AskOfFolders", "window-bin_song.json": "AskOfFolders", "window-show_song.json": "AskOfFolders", "window-inside.json": "AskOfFolders", "window-inside-version.json": "AskOfFolders", "dawai-inside.json": "OfFolders", "dawai-refused-inside.json": "OfFolders", "dawai-rows-songs.json": "OfFolders", "dawai-songs_found.json": "OfFolders", "dawai-folders-songs.json": "OfFolders", "dawai-refused-rename-song.json": "OfFolders", "window-on_screen.json": "OnScreen", "dawai-folders.json": "OfFolders", "dawai-folders-wrong.json": "OfFolders", "dawai-sounds.json": "OfFolders", "dawai-lengths.json": "OfFolders" };
const typeOf = (f: string) => OTHERS[f] ?? (f.startsWith("window-") ? "FromWindow" : "FromDawai");

/** What the compiler has to say about some values, each with the type it should be. */
function wrong(values: { type: string; json: string }[]) {
  const temp = mkdtempSync(join(here, ".check-"));
  try {
    const each = values.map(({ type, json }) => `(${json}) satisfies m.${type};`);
    writeFileSync(join(temp, "all.ts"), `import type * as m from "../messages.ts";\n${each.join("\n")}\n`);
    writeFileSync(join(temp, "tsconfig.json"), JSON.stringify({ extends: "../../tsconfig.json", compilerOptions: { types: [] }, include: ["all.ts"], exclude: [] }));
    execFileSync(process.execPath, [join(here, "../node_modules/typescript/bin/tsc"), "-p", temp], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
    return "";
  } catch (e) {
    const { stdout } = e as { stdout?: string };
    if (!stdout) throw e; // it never got as far as checking
    return stdout;
  } finally {
    rmSync(temp, { recursive: true });
  }
}

test("each file is named after who sends it and what it is", () => {
  for (const f of files) {
    const { is } = JSON.parse(read(f)) as { is: string };
    assert.match(f, new RegExp(`^(window|dawai)-${is}(-[a-z]+)*\\.json$`));
  }
});

test("each example is as the types say", () => {
  assert.equal(wrong(files.map((f) => ({ type: typeOf(f), json: read(f) }))), "");
});

test("there's an example of every message", () => {
  const source = readFileSync(join(here, "messages.ts"), "utf8"), all = [...source.matchAll(/\bis: "(\w+)"/g)].map((m) => m[1]!);
  const asks = source.slice(source.indexOf("interface Asks"), source.indexOf("export type AskName")).matchAll(/^ {2}(\w+):/gm);
  const ofFolders = source.slice(source.indexOf("interface AsksOfFolders"), source.indexOf("export type AskOfFolders")).matchAll(/^ {2}(\w+):/gm);
  const seen = new Set(files.map((f) => (JSON.parse(read(f)) as { is: string }).is));
  assert.deepEqual([...all, ...[...asks, ...ofFolders].map((m) => m[1]!)].filter((is) => !seen.has(is)), []);
});

test("the check itself notices a field that's wrong, missing or unknown", () => {
  const place = { is: "place", turn: 4, place: { at: 1, running: 1 }, levels: { t1: [0.5, 0.25] }, clipped: 0, moving: { n5: { cutoff: 812.3 } }, movers: { n5: { cutoff: { does: "curve" } } } }, says = (value: object) => wrong([{ type: "Droppable", json: JSON.stringify(value) }]);
  assert.equal(says(place), "");
  for (const value of [{ ...place, turn: "4" }, { is: "place", turn: 4, place: place.place, levels: {} }, { ...place, clipped: undefined }, { ...place, levels: { t1: 0.5 } }, { ...place, more: 1 }, { ...place, movers: { n5: { cutoff: { does: "ramp", on: true } } } }]) assert.match(says(value), /error TS/);
});
