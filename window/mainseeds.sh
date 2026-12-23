# The nine seeds on main at 6aaa0a6, in a copy and a build folder of its own: nothing of this branch is in it.
set -e
cd /work/dawai; [ -d /work/m ] || git worktree add -q --detach /work/m 6aaa0a64
cd /work/m; git status --short; git log -1 --oneline
export CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/work/m-target
cargo test --locked --release -p stage --test sessions --no-run
for s in 3411 3589 4891 8570 9026 10135 11952 13425 14258; do
  echo "== $s"; STAGE_SEED=$s STAGE_SESSIONS=1 cargo test --locked --release -q -p stage --test sessions once_everything 2>&1 | grep -A1 "both.rs\|sessions.rs:1\|test result" | cut -c1-1500 || true
done
