#!/bin/bash
# resume.sh CPU...: goes on with the crash trial after a restart, one half on each processor given, such as: resume.sh 8 9
# every_byte.log says what's done, left.txt what is left. If the program is gone it is built again from cfbbcbd with equal.patch (the mended test and the shortcut).
set -e
H=$(cd "$(dirname "$0")" && pwd); T=/home/agent/crash-trial; mkdir -p $T
[ -e $T/every_byte.log ] || cp "$H/every_byte.log" $T/
for f in queue_from pause keep news; do [ "$H" = $T ] || cp "$H/$f.sh" $T/; done
if [ ! -x $T/saving-main ]; then
  cd /work/dawai && git fetch -q && git worktree prune && { git worktree remove --force $T/build 2>/dev/null || true; } && git worktree add -q --detach /home/agent/crash-trial/build cfbbcbd && cd /home/agent/crash-trial/build && git apply "$H/equal.patch"
  CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 nice -n 19 cargo test -q --locked --release -p song --test saving --no-run
  mkdir -p "$T"; cp "$(ls -t target/release/build/song/*/out/saving-* | grep -v '\.d$' | head -1)" $T/saving-main
  cd /work/dawai && git worktree remove --force $T/build
fi
# Apart from any branch, as the working copy may be on that one.
[ -d /home/agent/crash-trial/branch ] || { git -C /work/dawai fetch -q; git -C /work/dawai worktree prune; git -C /work/dawai worktree add -q --detach /home/agent/crash-trial/branch origin/aaw/reviewer-82-a414; }
rm -rf $T/claims $T/stop $T/session*; mkdir $T/claims; touch $T/run.out
[ -z "$BUILD_ONLY" ] || exit 0
for c in "$@"; do FROM=1 setsid bash -c "echo \$\$ > $T/session$c; exec bash $T/queue_from.sh $c" > /dev/null 2>&1 < /dev/null & done
sleep 2; bash $T/pause.sh CONT
