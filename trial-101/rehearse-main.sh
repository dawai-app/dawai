#!/bin/bash
# rehearse-main.sh: builds origin/main as it is now and puts it on a draft release (never published), then cargo clean
set -euo pipefail; cd /work/dawai
[ -z "$(git status --short)" ] || { echo "error: my copy isn't clean"; exit 1; }
git fetch -q origin; M=$(git rev-parse origin/main); git checkout -q --detach $M
echo "building $M"
CARGO_BUILD_JOBS=3 cargo build --locked -p dawai 2>&1 | tail -3
D=/work/rehearsal/$M; mkdir -p $D; F=dawai-${M:0:7}-linux-arm64-debug.tar.gz; cp target/debug/dawai $D/dawai
cargo clean 2>&1 | tail -1
cd $D; tar czf $F dawai; sha256sum dawai $F | tee sha256.txt
gh release create rehearsal-${M:0:7} $F sha256.txt -R dawai-app/dawai --draft --target $M --title "For rehearsals: ${M:0:7} (never publish)" --notes "A debug build for Linux on ARM, for trying agents in Docker. Built from main at $M. sha256 of the program: $(head -1 sha256.txt | cut -d' ' -f1). Never publish this."
gh release upload rehearsal-${M:0:7} $F -R dawai-app/dawai --clobber   # the create has twice left the program out
gh release view rehearsal-${M:0:7} -R dawai-app/dawai --json tagName,isDraft,assets -q '[.tagName,.isDraft,[.assets[].name]]'
echo "done $M"
