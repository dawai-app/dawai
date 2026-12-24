#!/bin/bash
# The window's screen tests on another song, and `project` used for real. Every part runs; it fails if any did.
set -uo pipefail
bad=0
(cd app && npx playwright install --with-deps chromium >/dev/null 2>&1) || { echo "FAILED: no browser"; exit 1; }
cargo build --locked -p dawai 2>&1 | tail -3 || bad=1
(cd app && npx vite build --config window/vite.config.ts --logLevel error) || bad=1
echo "== real use"; node trial/real.mjs || bad=1
echo "== screen tests"; (cd app && node --test --test-reporter=spec gallery/trouble.test.ts) || bad=1
[ $bad = 0 ] && echo "PASSED: all of it" || echo "FAILED: see above"
exit $bad
