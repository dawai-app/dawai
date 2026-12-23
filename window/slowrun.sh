# Runs test files of the app with every page slowed down: slowrun.sh <times> <pattern> <files…>
A=/work/dawai/app; R=/tmp/fwin/slow; rm -rf $R; mkdir -p $R/app $R/crates/kit $R/crates/time
cd $A && cp -r $(ls -A | grep -v -e node_modules -e dist) $R/app/ && ln -s $A/node_modules $R/app/node_modules && cp -r ../crates/link $R/crates/ && cp ../crates/kit/units.json $R/crates/kit/ && cp ../crates/time/examples.json $R/crates/time/ && cp -r ../plan $R/
cd $R/app && RATE=$1 python3 - <<'P'
import os
p='gallery/open.ts'; s=open(p).read(); a="async function show(page: Page, ask: string) {"
assert a in s
open(p,'w').write(s.replace(a,a+f'\n    await (await page.context().newCDPSession(page)).send("Emulation.setCPUThrottlingRate", {{ rate: {os.environ["RATE"]} }});',1))
P
n=$2; shift 2; node --test --test-reporter=spec "--test-name-pattern=$n" "$@" 2>&1 | grep -E "^ *✖|^ *✔|^ℹ (pass|fail|duration)|Error|actual|expected|test.ts:"
