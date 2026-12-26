// Puts the app that build.ts made in place: `npm run put`. For the owner that's the Mac's Applications. For a try it's in the
// try's own folder.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { idOf, NAME, otherApplications, places, readStart, START } from "./ours.ts";
import { swap } from "./swap.ts";

const from = fileURLToPath(new URL(`../dist/mac/${NAME}.app`, import.meta.url));
try {
  const start = readStart(readFileSync(join(from, "Contents/Resources/app", START), "utf8")), { app: to } = places(start, homedir());
  const also = swap({
    from, to, other: otherApplications(start, homedir()), id: idOf(start),
    running: () => execFileSync("ps", ["-axww", "-o", "comm="], { encoding: "utf8", maxBuffer: 1 << 26 }).split("\n"),
    whole: (app) => void execFileSync("codesign", ["--verify", "--deep", "--strict", app], { stdio: "inherit" }),
  });
  console.log(`dawai is in ${to}`);
  if (also) console.log(also);
} catch (e) {
  console.error((e as Error).message); // it's for a person, so without where in the code it was
  process.exitCode = 1;
}
