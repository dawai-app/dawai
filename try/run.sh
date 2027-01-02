set -euo pipefail
BASE=221569b7a1a857c3b547b03329fc017edce1764e
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="$PWD/target"
uname -m; nproc; lscpu | grep -E "Model name|MHz|L2|L1d"; rustc -vV
mkdir -p bin trees
for tree in old c; do
  mkdir "trees/$tree"
  # m: dated now. cargo takes older files for ones it has already built.
  git archive HEAD | tar -xm -C "trees/$tree"
done
for file in $(git diff --name-only "$BASE" HEAD -- crates | grep -v examples/); do
  if git cat-file -e "$BASE:$file" 2>/dev/null; then git show "$BASE:$file" > "trees/old/$file"; else rm "trees/old/$file"; fi
done
diff -rq trees/old/crates trees/c/crates || true
if [ "$(uname -m)" = aarch64 ]; then song=1; else song=; fi
for tree in old c; do
  find "trees/$tree/crates" -name '*.rs' -exec touch {} +
  (cd "trees/$tree"; cargo build --quiet --locked --release -p nodes --example tail ${song:+-p dawai --example song_tail})
  cp target/release/examples/tail "bin/$tree-tail"
  [ -z "$song" ] || cp target/release/examples/song_tail "bin/$tree-song"
  echo "built $tree at $SECONDS s"
done
cmp bin/old-tail bin/c-tail && { echo "FAILED: the same program twice"; exit 1; }
bad=0
echo "=== the sound, old against c"
bin/old-tail compare "bin/old-tail sound" "bin/c-tail sound" || bad=1
[ -z "$song" ] || bin/old-tail compare "bin/old-song sound" "bin/c-song sound" || bad=1
echo "at $SECONDS s"
if [ -n "$song" ]; then
  echo "=== First song, in turns"; python3 try/turns.py 15 time song old c || bad=1
  echo "at $SECONDS s"
  echo "=== while music plays, ns a sample, in turns"; python3 try/turns.py 25 steady tail old c || bad=1
  echo "at $SECONDS s"
  echo "=== after a sound: c"; timeout 300 bin/c-tail tail 60 1 || bad=1
  echo "=== the lasting test"
  cd trees/c
  try() { echo "--- $1"; cargo test --quiet --locked -p nodes --test beyond_try 2>&1 | grep -vE '^\s*$|stack backtrace|RUST_BACKTRACE' | tail -25 || true; }
  try "as it is"
  one() { # file, text that goes, what comes
    python3 - "$@" <<'P'
import sys
p, a, b = sys.argv[1:]
s = open(p).read()
assert s.count(a) == 1, (p, a, s.count(a))
open(p, "w").write(s.replace(a, b))
P
  }
  one crates/nodes/src/all/echo.rs "filter.settle();" "let _ = filter;"
  try "no settle in echo"
  git -C ../.. show HEAD:crates/nodes/src/all/echo.rs > crates/nodes/src/all/echo.rs
  one crates/nodes/src/all/room.rs "            line.settle();
            *low = low.unless_tiny();" "            let _ = (line, low);"
  try "no settle for the lines of room"
else
  for tree in old c; do echo "=== after a sound: $tree"; timeout 900 "bin/$tree-tail" tail 60 3 || bad=1; echo "at $SECONDS s"; done
  echo "=== while music plays, ns a sample, in turns"; timeout 300 python3 try/turns.py 9 steady tail old c || bad=1
fi
echo "done at $SECONDS s, bad=$bad"
exit $bad
