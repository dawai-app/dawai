// Puts a new app where the old one is, if that's ours and no dawai runs. There's only ever one, and it's whole or not at all.
// A run can stop at any line, so the next one first tidies up after it.
import { constants, cpSync, lstatSync, mkdirSync, readdirSync, readFileSync, readlinkSync, realpathSync, renameSync, rmSync, statSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { NAME, PROGRAM } from "./ours.ts";

/** What the Mac knows this app by, or undefined if that can't be told. */
export function appId(app: string): string | undefined {
  try {
    return /<key>CFBundleIdentifier<\/key>\s*<string>([^<]*)<\/string>/.exec(readFileSync(join(app, "Contents/Info.plist"), "utf8"))?.[1];
  } catch {
    return undefined;
  }
}

const there = (path: string) => lstatSync(path, { throwIfNoEntry: false });
/** What's in a folder that may not be there. */
const namesIn = (folder: string) => (there(folder) ? readdirSync(folder) : []);

/** The first thing in the copy that isn't as it is in the app it came from, by its path in the app. */
function differs(from: string, copy: string, at = ""): string | undefined {
  const a = lstatSync(join(from, at)), b = there(join(copy, at));
  if (!b) return at;
  if (a.isSymbolicLink()) return b.isSymbolicLink() && readlinkSync(join(from, at)) === readlinkSync(join(copy, at)) ? undefined : at;
  if (a.isDirectory()) {
    if (!b.isDirectory()) return at;
    const names = readdirSync(join(from, at)).sort();
    if (readdirSync(join(copy, at)).sort().join("/") !== names.join("/")) return at || "Contents";
    for (const name of names) {
      const wrong = differs(from, copy, join(at, name));
      if (wrong !== undefined) return wrong;
    }
    return undefined;
  }
  return b.isFile() && a.mode === b.mode && readFileSync(join(from, at)).equals(readFileSync(join(copy, at))) ? undefined : at;
}

/**
 * `to`: its place. `other`: the other Applications folder, where none of ours may lie. `running`: every program that runs on
 * this Mac, by its whole path. `whole`: throws if the app's signature isn't right.
 *
 * Gives back what the person should know although it went well.
 */
export function swap({ from, to, other, id, running, whole }: { from: string; to: string; other: string; id: string; running: () => string[]; whole: (app: string) => void }): string | undefined {
  if (appId(from) !== id) throw new Error(`${from} isn't there, or isn't this app. Build it first.`);
  const folder = dirname(to);

  /** The window's program or ours, in an app of ours wherever that lies. One that's gone from the disk counts too. */
  const ours = (program: string) => {
    const app = /^(.*\.app)\/Contents\/MacOS\/([^/]+)$/.exec(program);
    if (!app || (app[2] !== NAME && app[2] !== PROGRAM)) return false;
    return appId(app[1]!) === id || !there(join(app[1]!, "Contents/Info.plist"));
  };
  /** Throws if this is no time to change anything. Else whether one of ours is in the place. */
  const look = () => {
    const had = there(to);
    if (had && (!had.isDirectory() || appId(to) !== id)) throw new Error(`${to} is there already and isn't this app. Nothing was changed.`);
    for (const dir of [folder, other]) {
      // Hidden ones are what a stopped run of this left behind.
      for (const name of namesIn(dir).filter((name) => name.endsWith(".app") && !name.startsWith("."))) {
        const app = join(dir, name);
        if (appId(app) !== id || (had && statSync(app).ino === statSync(to).ino)) continue;
        throw new Error(`There's a dawai at ${app}, and there's only to be one. Move that one to the Bin, then run this again. Nothing was changed.`);
      }
    }
    const inside = had ? [to, realpathSync(to)].map((app) => `${app}/`) : [];
    const runs = running().find((program) => ours(program) || inside.some((app) => program.startsWith(app)));
    if (runs) throw new Error(`dawai is running, from ${runs}. Quit it first. Nothing was changed.`);
    return !!had;
  };

  /** Copies of ours beside the place, the newest first: `new` on their way in, `old` on their way out. */
  const beside = (what: "new" | "old") => namesIn(folder).filter((name) => new RegExp(`^\\.${NAME}-${what}-\\d+\\.app$`).test(name)).sort().reverse().map((name) => join(folder, name));
  const isWhole = (app: string) => {
    try {
      whole(app);
      return true;
    } catch {
      return false;
    }
  };

  try {
    look();
    mkdirSync(folder, { recursive: true });
    // A run that stopped between its two renames left the place empty. The old one goes back before anything else.
    if (!there(to)) {
      // A whole one if there's one. Else what was there, which may have run all the same.
      const olds = beside("old").filter((app) => appId(app) === id), was = olds.find(isWhole) ?? olds[0];
      if (was) renameSync(was, to);
    }
    // Half-made copies were never anybody's dawai, and they're big.
    for (const app of beside("new")) rmSync(app, { recursive: true, force: true });

    // Whole beside the old one first, so there's never half an app in its place.
    let at = Date.now();
    const hidden = (what: "new" | "old") => join(folder, `.${NAME}-${what}-${at}.app`);
    while (there(hidden("old"))) at++; // never the name of one that's still there
    const next = hidden("new"), old = hidden("old");
    try {
      cpSync(from, next, { recursive: true, verbatimSymlinks: true, mode: constants.COPYFILE_FICLONE });
      whole(next);
      const replaces = look(); // again, because copying took a while
      let aside = false, placed = false;
      try {
        if (replaces) {
          renameSync(to, old);
          aside = true;
        }
        renameSync(next, to);
        placed = true;
        whole(to);
        const wrong = differs(from, to);
        if (wrong !== undefined) throw new Error(`In ${to}, ${wrong} isn't as it is in ${from}.`);
      } catch (e) {
        try {
          if (placed) renameSync(to, next);
          if (aside) renameSync(old, to);
        } catch (also) {
          throw new Error(`${(e as Error).message}\n${aside ? `The old dawai couldn't be put back. It lies at ${old}: ` : `What's in ${to} couldn't be taken out: `}${(also as Error).message}`);
        }
        throw e;
      }
    } finally {
      try {
        rmSync(next, { recursive: true, force: true });
      } catch { /* the next run takes it away, and what went wrong before this is what's to be told */ }
    }
  } catch (e) {
    const { code, message } = e as NodeJS.ErrnoException;
    if (code !== "EACCES" && code !== "EPERM" && code !== "EROFS") throw e;
    throw new Error(`macOS didn't allow it: ${message}\nThis never asks for a password or for more rights. The dawai you had is as it was.`);
  }

  // The new one is in its place and checked, so nothing beside it is needed any more.
  const stays: string[] = [];
  for (const app of beside("old")) {
    try {
      rmSync(app, { recursive: true, force: true });
    } catch {
      stays.push(app);
    }
  }
  return stays.length ? `The new dawai is in ${basename(to)}'s place, but this couldn't be taken away: ${stays.join(", ")}` : undefined;
}
