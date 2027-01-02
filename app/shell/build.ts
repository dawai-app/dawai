// Makes dawai.app in app/dist/mac, on a Mac with Apple's chip: `npm run app`.
//
// For a try, `npm run app -- --try <folder>`: that app has its own files, its songs and itself in that folder, takes any free
// ports and is always muted. So a double-click on it can't reach the owner's songs.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { TEXTS } from "./about.ts";
import { claims, idOf, NAME, notOurs, PROGRAM, START, type Start } from "./ours.ts";

const app = fileURLToPath(new URL("..", import.meta.url)), root = resolve(app, ".."), dist = join(app, "dist");
const run = (program: string, words: string[], cwd = root) => void execFileSync(program, words, { cwd, stdio: "inherit" });
const says = (program: string, words: string[]) => execFileSync(program, words, { cwd: root, encoding: "utf8" });

const [word, folder, ...more] = process.argv.slice(2);
if ((word !== undefined && (word !== "--try" || !folder)) || more.length) throw new Error("Write: npm run app, or npm run app -- --try <a folder for the try>");
if (process.platform !== "darwin" || process.arch !== "arm64") throw new Error("dawai.app can only be made on a Mac with Apple's chip");
const start: Start = { tries: folder === undefined ? null : resolve(folder) };
if (start.tries !== null && notOurs(start.tries)) throw new Error("That folder belongs to another app. Give another.");
if (start.tries === null && says("git", ["status", "--porcelain"]).trim()) throw new Error("There are changes here that aren't committed, so nobody could tell later what the owner's app was made from. Commit them, or take them away.");

/** Electron as its makers built it. It's kept in app/dist, and its sum is looked at each time. */
async function electron(): Promise<string> {
  const its = dirname(createRequire(import.meta.url).resolve("electron/package.json"));
  const { version } = JSON.parse(readFileSync(join(its, "package.json"), "utf8")) as { version: string }, name = `electron-v${version}-darwin-arm64.zip`;
  const sum = (JSON.parse(readFileSync(join(its, "checksums.json"), "utf8")) as Record<string, string>)[name], file = join(dist, "electron", name);
  const right = () => createHash("sha256").update(readFileSync(file)).digest("hex") === sum;
  if (existsSync(file) && right()) return file;
  console.log(`Fetching ${name}`);
  const answer = await fetch(`https://github.com/electron/electron/releases/download/v${version}/${name}`);
  if (!answer.ok) throw new Error(`Electron couldn't be fetched: ${answer.status}`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, Buffer.from(await answer.arrayBuffer()));
  if (right()) return file;
  rmSync(file);
  throw new Error("What came isn't the Electron that package-lock.json names. It was thrown away.");
}

run("cargo", ["build", "--release", "--locked", "-p", "dawai", "--target-dir", "target"]); // here whatever else is set, or an old one could go in
for (const part of ["window", "shell"]) run(process.execPath, [join(app, "node_modules/vite/bin/vite.js"), "build", "--config", `${part}/vite.config.ts`, "--logLevel", "error"], app);

const work = join(dist, "mac-new"), made = join(work, `${NAME}.app`), inside = join(made, "Contents"), resources = join(inside, "Resources");
rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });
run("ditto", ["-x", "-k", await electron(), work]);
renameSync(join(work, "Electron.app"), made);
renameSync(join(inside, "MacOS/Electron"), join(inside, "MacOS", NAME));

const plist = join(inside, "Info.plist"), commit = says("git", ["rev-parse", "HEAD"]).trim();
const ours = { CFBundleIdentifier: idOf(start), CFBundleName: NAME, CFBundleDisplayName: NAME, CFBundleExecutable: NAME, CFBundleIconFile: "dawai.icns", CFBundleShortVersionString: "0.1", CFBundleVersion: "0.1", LSApplicationCategoryType: "public.app-category.music", DawaiCommit: commit };
for (const [key, value] of Object.entries(ours)) run("plutil", ["-replace", key, "-string", value, plist]);
// Electron says for any app why it wants the microphone, the camera and the like. We use none of them.
const asks = says("plutil", ["-convert", "xml1", "-o", "-", plist]).matchAll(/<key>(NS\w+UsageDescription)<\/key>/g);
for (const key of [...[...asks].map(([, key]) => key!), "ElectronAsarIntegrity"]) run("plutil", ["-remove", key, plist]); // the last is about a file that goes
for (const [key, value] of Object.entries(claims(start))) run("plutil", ["-replace", key, "-json", JSON.stringify(value), plist]);
run("plutil", ["-convert", "xml1", plist]); // swap.ts reads it as text

// What macOS says when dawai first opens a sound file from one of these. FileProviderDomain is iCloud Drive and its like.
for (const place of ["DocumentsFolder", "DesktopFolder", "DownloadsFolder", "FileProviderDomain", "RemovableVolumes", "NetworkVolumes"]) run("plutil", ["-replace", `NS${place}UsageDescription`, "-string", "dawai reads the sound files you choose.", plist]);
// Its helpers keep small files in the Mac's own folders under their ids, so those are ours too.
const frameworks = join(inside, "Frameworks");
for (const helper of readdirSync(frameworks).filter((name) => name.endsWith(".app"))) run("plutil", ["-replace", "CFBundleIdentifier", "-string", `${idOf(start)}.helper`, join(frameworks, helper, "Contents/Info.plist")]);

const code = join(resources, "app"), program = join(inside, "MacOS", PROGRAM);
rmSync(join(resources, "default_app.asar"));
mkdirSync(code);
writeFileSync(join(code, "package.json"), JSON.stringify({ name: NAME, version: "0.1", commit, type: "module", main: "main.js" }));
writeFileSync(join(code, START), JSON.stringify(start));
copyFileSync(join(dist, "shell/main.js"), join(code, "main.js"));
cpSync(join(dist, "window"), join(code, "window"), { recursive: true });
mkdirSync(join(code, "licences"));
const [dawais, others, electrons, chromiums] = TEXTS.map(({ address }) => join(code, address));
copyFileSync(join(root, "LICENSE"), dawais!);
run("checks/full/licences", ["--to", others!]);
copyFileSync(join(work, "LICENSE"), electrons!);
copyFileSync(join(work, "LICENSES.chromium.html"), chromiums!);
// The icon in every size the Mac asks for.
const icons = join(work, "dawai.iconset");
mkdirSync(icons);
for (const size of [16, 32, 128, 256, 512]) for (const [twice, name] of [[1, ""], [2, "@2x"]] as const) execFileSync("sips", ["-z", String(size * twice), String(size * twice), join(app, "shell/icon.png"), "--out", join(icons, `icon_${size}x${size}${name}.png`)]);
run("iconutil", ["-c", "icns", icons, "-o", join(resources, "dawai.icns")]);
rmSync(join(resources, "electron.icns"));
copyFileSync(join(root, "target/release/dawai"), program);

// Whatever our program loads has to be the Mac's own.
const loads = says("otool", ["-L", program]).split("\n").slice(1).map((line) => line.trim().split(" ")[0]!).filter((file) => file && !/^\/(usr\/lib|System)\//.test(file));
if (loads.length) throw new Error(`Our program needs what other Macs don't have: ${loads.join(", ")}`);

// Last, because any change after it breaks it. "-" is by this Mac itself, without an account at Apple.
run("codesign", ["--force", "--sign", "-", program]);
run("codesign", ["--force", "--deep", "--sign", "-", made]);
run("codesign", ["--verify", "--deep", "--strict", made]);

const done = join(dist, "mac");
rmSync(done, { recursive: true, force: true });
mkdirSync(done);
renameSync(made, join(done, `${NAME}.app`));
rmSync(work, { recursive: true });
console.log(`Made app/dist/mac/${NAME}.app, ${start.tries === null ? "for the owner" : `for a try in ${start.tries}`}. "npm run put" puts it in place.`);
