# Runs the shared screen check too; the script has to sit in app/ to find its parts, and goes afterwards.
cd /work/dawai/app
cat > try284.tmp.ts <<'T'
import { chromium } from "playwright";
import { problems } from "./look/check-screen.ts";
const b = await chromium.launch(); try { const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
for (const [q, w] of [["state=usual&open=bass", 1440], ["state=live&open=bass", 1440], ["state=full", 1440], ["state=trouble", 1440], ["state=clips&open=bass", 1100]] as const) { await p.setViewportSize({ width: w, height: 800 }); await p.goto("http://localhost:5310/?view=Song&" + q); await p.waitForTimeout(700); const f = await problems(p); console.log("check", q, w, f.length ? [...new Set(f)].slice(0, 5) : "fine"); } } finally { await b.close(); }
T
(npx vite --config gallery/vite.config.ts > /work/shots/server.log 2>&1 &); for i in $(seq 40); do curl -sf -o /dev/null http://localhost:5310/ && break; sleep 0.5; done
timeout 120 node /work/shots/v284.cjs 2>&1 | grep -vi "undici\|trace-w" | cut -c1-500
timeout 60 node try284.tmp.ts 2>&1 | grep -vi "undici\|trace-w" | cut -c1-900
[ -n "$KEEP" ] || { pkill -f "gallery/vite.config.ts"; sleep 1; }
rm -f try284.tmp.ts; echo "left: $(pgrep -af 'vite|chrom' | grep -v pgrep | wc -l)"
