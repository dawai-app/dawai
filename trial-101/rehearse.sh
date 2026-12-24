#!/bin/bash
# rehearse.sh <pr>: puts the program built from the checked commit on a draft release, once that pull request is merged
set -eu; cd /work/dawai; git fetch -q origin
M=$(gh pr view $1 --json mergeCommit -q .mergeCommit.oid); [ -n "$M" ] || { echo "not merged"; exit 1; }
git diff --quiet HEAD $M -- . ':!CHANGELOG.md' && [ -z "$(git status --short)" ] || { echo "my copy isn't what merged"; exit 1; }
CARGO_BUILD_JOBS=3 cargo build --locked -p dawai 2>&1 | tail -1
D=/work/rehearsal/$M; mkdir -p $D; F=dawai-${M:0:7}-linux-arm64-debug.tar.gz; cp target/debug/dawai $D/dawai; cd $D; tar czf $F dawai; sha256sum dawai $F | tee sha256.txt
gh release create rehearsal-${M:0:7} $F sha256.txt -R dawai-app/dawai --draft --target $M --title "For rehearsals: ${M:0:7} (never publish)" --notes "A debug build for Linux on ARM, for trying agents in Docker. Built from the files of $M, which is #$1 in main. sha256 of the program: $(head -1 sha256.txt | cut -d' ' -f1). Never publish this."
gh release list -R dawai-app/dawai -L 3
