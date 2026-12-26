set -uo pipefail
export SHOTS="$RUNNER_TEMP/shots" T="$RUNNER_TEMP/a try"; mkdir -p "$SHOTS"; touch "$RUNNER_TEMP/since"
APP="$T/Applications/dawai.app"
cd app && npm ci --ignore-scripts --no-audit --no-fund --loglevel=error || exit 1
npm run app -- --try "$T" && npm run put || exit 1
cat > "$RUNNER_TEMP/drive.mjs" <<'J'
import { createRequire } from "node:module";
const { chromium } = createRequire(process.cwd() + "/x.js")("playwright");
const [, , name, ...does] = process.argv, since = Date.now();
let b; while (!b) { try { b = await chromium.connectOverCDP("http://127.0.0.1:9333"); } catch (e) { if (Date.now() - since > 40000) throw e; await new Promise((r) => setTimeout(r, 100)); } }
let p; while (!(p = b.contexts()[0]?.pages()[0])) { if (Date.now() - since > 60000) throw new Error("no page"); await new Promise((r) => setTimeout(r, 100)); }
p.on("console", (m) => console.log("console:", m.text())); p.on("pageerror", (e) => console.log("pageerror:", e.message));
await p.waitForTimeout(100);
await p.getByRole("button", { name: "Play", exact: true }).waitFor({ timeout: 40000 }).catch((e) => console.log("NO PLAY", e.message));
console.log(name, "title:", await p.title(), "url:", p.url(), "song seen", Date.now() - since, "ms after connecting began");
for (const d of does) {
  if (d === "play") { await p.getByRole("button", { name: "Play", exact: true }).click(); await p.waitForTimeout(1500); }
  if (d === "undo") { await p.keyboard.press("Meta+z"); await p.waitForTimeout(500); }
  if (d === "clip") console.log("clipboard:", await p.evaluate(() => navigator.clipboard.writeText("from dawai").then(() => "written", (e) => String(e))));
  if (d === "perm") console.log("notifications:", await p.evaluate(() => Notification.requestPermission()), "node:", await p.evaluate(() => typeof process + typeof require), "origin", await p.evaluate(() => origin));
  if (d === "out") console.log("open:", await p.evaluate(() => String(window.open("https://example.com")))), await p.evaluate(() => { location.href = "https://example.com"; }).catch(() => {}), await p.waitForTimeout(700), console.log("still at", p.url());
  if (d === "close") { await p.close(); }
}
if (!does.includes("close")) await p.screenshot({ path: `${process.env.SHOTS}/${name}.png` });
process.exit(0);
J
is() { ps -axo pid=,ppid=,comm= | grep "a try" || echo "nothing of it runs"; }
opens() { echo "== opening"; date +%s.%N; open "$APP" --args --remote-debugging-port=9333; echo "open said $?"; }
quits() { echo "== quitting"; local s=$SECONDS; osascript -e 'tell application id "org.dawai.app.try" to quit'; for i in $(seq 60); do ps -axo comm= | grep -q "a try" || break; sleep 0.5; done; is; echo "took $((SECONDS-s)) s"; }
xattr -r "$APP" | sort | uniq -c | head; codesign -dv "$APP" 2>&1; spctl -a -vv "$APP" 2>&1; du -sh "$APP"; plutil -p "$APP/Contents/Info.plist"; ls "$APP/Contents/Resources" | grep -v lproj
opens; node "$RUNNER_TEMP/drive.mjs" 1-first play clip perm out; is; screencapture -x "$SHOTS/1-screen.png"
footprint $(pgrep -f "a try") 2>/dev/null | tail -5
echo "== putting while it runs"; npm run put 2>&1 | tail -8
echo "== a second start"; "$APP/Contents/MacOS/dawai"; echo "ended $?"; is
echo "== closing the window"; node "$RUNNER_TEMP/drive.mjs" 2-close close; sleep 1; is
echo "== opened again from the Dock"; open "$APP"; sleep 2; node "$RUNNER_TEMP/drive.mjs" 3-again
quits
echo "== crash"; opens; node "$RUNNER_TEMP/drive.mjs" 4-x; pkill -9 -f "a try/Applications/dawai.app/Contents/MacOS/dawai$" ; pkill -9 -f "MacOS/dawai --remote"; sleep 1; is
opens; node "$RUNNER_TEMP/drive.mjs" 5-after-crash; is; quits; pkill -TERM -f dawai-program; sleep 2; is
echo "== second version"; git -c user.name=x -c user.email=x@x commit -q --allow-empty -m x; npm run app -- --try "$T" && npm run put
ls -la "$T/Applications"; plutil -extract DawaiCommit raw "$APP/Contents/Info.plist"; opens; node "$RUNNER_TEMP/drive.mjs" 6-second; screencapture -x "$SHOTS/6-screen.png"; quits
echo "== written"; ls -la "$T" "$T/data" "$T/data/window" "$T/songs"; cat "$T/data/dawai.log"
echo "== outside"; find ~ /private/var/folders -newer "$RUNNER_TEMP/since" \( -iname "*dawai*" -o -iname "*electron*" \) -not -path "*/.npm/*" -not -path "$GITHUB_WORKSPACE/*" -not -path "$RUNNER_TEMP/*" 2>/dev/null
security find-generic-password -s "dawai Safe Storage" 2>&1 | head -3
exit 0
