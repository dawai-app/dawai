#!/bin/bash
# Builds all of it before the quiet minutes: the engine's speed at three versions, and what's measured of the newest one.
# Programs go to /work/m625. Run it in a working copy with nothing uncommitted.
set -e
out=/work/m625; mkdir -p $out; here=$(git rev-parse HEAD)
export CARGO_BUILD_JOBS=3
sed 's/^fn /pub fn /' crates/dawai/examples/edit_speed.rs > /tmp/edit_speed_pub.rs
sed 's/^fn /pub fn /' crates/engine/examples/speed.rs > /tmp/speed_pub.rs
cp measure/zz_late.rs measure/zz_limiter.rs crates/dawai/tests/
cp measure/zz_slide.rs crates/engine/examples/
trap 'rm -f crates/dawai/tests/zz_*.rs crates/engine/examples/zz_*.rs; git checkout -q --detach '$here EXIT
# Both at once, so that every mistake comes in one go.
cargo build --release -p engine --example zz_slide --example speed --keep-going
cp target/release/examples/zz_slide $out/slide; cp target/release/examples/speed $out/speed-a2ed9248
cargo test --release -p dawai --test zz_late --test zz_limiter --no-run --no-fail-fast --message-format=json > $out/built.json
python3 - $out <<'PY'
import json, shutil, sys
for line in open(sys.argv[1] + "/built.json"):
    one = json.loads(line)
    name = one.get("target", {}).get("name", "")
    if one.get("executable") and name.startswith("zz_"):
        shutil.copy(one["executable"], f"{sys.argv[1]}/{name[3:]}")
PY
rm -f crates/dawai/tests/zz_*.rs crates/engine/examples/zz_*.rs
for was in ec5d1a2c 5f9ccd55; do
    git checkout -q --detach $was
    cargo build --release -p engine --example speed
    cp target/release/examples/speed $out/speed-$was
done
ls -la $out
