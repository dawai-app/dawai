// Puts a new app where the old one is, if that's ours and isn't running.
import { constants, cpSync, existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, renameSync, rmSync } from "node:fs";
import { basename, dirname, join } from "node:path";

/** What the Mac knows this app by, or undefined if that can't be told. */
export function appId(app: string): string | undefined {
  try {
    return /<key>CFBundleIdentifier<\/key>\s*<string>([^<]*)<\/string>/.exec(readFileSync(join(app, "Contents/Info.plist"), "utf8"))?.[1];
  } catch {
    return undefined;
  }
}

/** `running`: every program that runs on this Mac, by its whole path. `whole`: throws if the copy isn't. */
export function swap({ from, to, id, running, whole }: { from: string; to: string; id: string; running: () => string[]; whole: (app: string) => void }) {
  if (appId(from) !== id) throw new Error(`${from} isn't there, or isn't this app. Build it first.`);
  /** Whether one of ours is there. */
  const had = () => {
    const there = lstatSync(to, { throwIfNoEntry: false });
    if (!there) return false;
    if (!there.isDirectory() || appId(to) !== id) throw new Error(`${to} is there already and isn't this app. Nothing was changed.`);
    const inside = [to, realpathSync(to)].map((app) => `${app}/`);
    if (running().some((program) => inside.some((app) => program.startsWith(app)))) throw new Error("dawai is running. Quit it first. Nothing was changed.");
    return true;
  };
  had();
  mkdirSync(dirname(to), { recursive: true });
  // Whole beside the old one first, so there's never half an app in its place.
  const beside = (what: string) => join(dirname(to), `.${basename(to, ".app")}-${what}-${process.pid}.app`), next = beside("new"), old = beside("old");
  if (existsSync(next) || existsSync(old)) throw new Error(`${next} or ${old} is there already. Nothing was changed.`);
  try {
    cpSync(from, next, { recursive: true, verbatimSymlinks: true, mode: constants.COPYFILE_FICLONE });
    whole(next);
    const replaces = had(); // again, because copying took a while
    if (replaces) renameSync(to, old);
    try {
      renameSync(next, to);
    } catch (e) {
      if (replaces) renameSync(old, to);
      throw e;
    }
  } finally {
    rmSync(next, { recursive: true, force: true });
  }
  rmSync(old, { recursive: true, force: true });
}
