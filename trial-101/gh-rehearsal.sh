#!/bin/bash
# gh-rehearsal.sh: builds the debug dawai of origin/main on GitHub's ARM machine and drafts a release. Nothing compiles here.
set -euo pipefail; cd /work/dawai; B=aaw/reviewer-93-rehearsal-build
[ -z "$(git status --short)" ] || { echo "error: my copy isn't clean"; exit 1; }
git fetch -q origin 2>/dev/null; M=$(git rev-parse --verify "${1:-origin/main}^{commit}"); S=${M:0:7}; echo "main $M"
git switch -q -C $B $M
cat > .github/workflows/checks.yml <<'Y'
# A throwaway: builds the debug dawai for rehearsals and keeps it as this run's artifact. Never to be merged.
name: checks
run-name: rehearsal build
on:
  workflow_dispatch:
    inputs:
      level:
        description: not used
        required: true
        type: choice
        options:
          - full
permissions:
  contents: read
jobs:
  build:
    name: rehearsal build
    runs-on: ubuntu-24.04-arm
    # The same system as where it's run: a newer one's program may not start there.
    container: rust:1-bookworm
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - run: cargo build --locked -p dawai
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: dawai
          path: target/debug/dawai
          if-no-files-found: error
          retention-days: 1
Y
git commit -qam "Rehearsal build on GitHub (throwaway, never to be merged)

Built with aaw (https://github.com/colinhallett/aaw)"
H=$(git rev-parse HEAD); git push -q -f origin HEAD >/dev/null 2>&1; git checkout -q --detach $M; git branch -q -D $B
gh api -X POST repos/dawai-app/dawai/actions/workflows/checks.yml/dispatches -f ref=$B -f 'inputs[level]=full'
R=; for i in $(seq 30); do sleep 5; R=$(gh api "repos/dawai-app/dawai/actions/runs?head_sha=$H" -q '.workflow_runs[0].id // empty'); [ -n "$R" ] && break; done; [ -n "$R" ] || { echo "error: no run"; exit 1; }; echo "run $R"
for i in $(seq 100); do s=$(gh api repos/dawai-app/dawai/actions/runs/$R -q '.status+" "+(.conclusion//"")'); [[ $s == completed* ]] && break; sleep 10; done; echo "$s"; [ "$s" = "completed success" ]
D=/work/rehearsal/$M; rm -rf $D; mkdir -p $D; gh run download $R -R dawai-app/dawai -n dawai -D $D; cd $D; chmod +x dawai
out=$(./dawai --help 2>&1 || true); echo "${out:0:60}"
F=dawai-$S-linux-arm64-debug.tar.gz; tar czf $F dawai; sha256sum dawai $F | tee sha256.txt
gh release create rehearsal-$S $F sha256.txt -R dawai-app/dawai --draft --target $M --title "For rehearsals: $S (never publish)" --notes "A debug build for Linux on ARM, for trying agents in Docker. Built on GitHub from the files of main at $M. sha256 of the program: $(head -1 sha256.txt | cut -d' ' -f1). Never publish this."
gh release upload rehearsal-$S $F -R dawai-app/dawai --clobber
gh release view rehearsal-$S -R dawai-app/dawai --json isDraft,assets -q '[.isDraft,[.assets[].name]]'
git -C /work/dawai push -q origin --delete $B >/dev/null 2>&1; echo "done $M"
