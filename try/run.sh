set -euo pipefail
BASE=221569b7a1a857c3b547b03329fc017edce1764e
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="$PWD/target"
uname -m; nproc; lscpu | grep -E "Model name|MHz|L2|L1d"; rustc -vV
mkdir -p bin trees
for tree in old c d e; do
  mkdir "trees/$tree"
  # m: dated now. cargo takes older files for ones it has already built.
  git archive HEAD | tar -xm -C "trees/$tree"
done
for file in $(git diff --name-only "$BASE" HEAD -- crates | grep -v examples/); do
  if git cat-file -e "$BASE:$file" 2>/dev/null; then git show "$BASE:$file" > "trees/old/$file"; else rm "trees/old/$file"; fi
done
sed -i "s/const TINY: f32 = 1e-20;/const TINY: f32 = 1e-18;/" trees/d/crates/kit/src/wide.rs
cp try/e/line.rs trees/e/crates/kit/src/sound/line.rs
diff -rq trees/old/crates trees/c/crates || true
diff -r trees/c/crates trees/d/crates || true
if [ "$(uname -m)" = aarch64 ]; then song=1; else song=; fi
for tree in old c d e; do
  find "trees/$tree/crates" -name '*.rs' -exec touch {} +
  (cd "trees/$tree"; cargo build --quiet --locked --release -p nodes --example tail ${song:+-p dawai --example song_tail})
  cp target/release/examples/tail "bin/$tree-tail"
  [ -z "$song" ] || cp target/release/examples/song_tail "bin/$tree-song"
  echo "built $tree at $SECONDS s"
done
cmp bin/old-tail bin/c-tail && { echo "FAILED: the same program twice"; exit 1; }
bad=0
cmp bin/c-tail bin/d-tail && { echo "FAILED: the same program twice"; exit 1; }
cmp bin/c-tail bin/e-tail && { echo "FAILED: the same program twice"; exit 1; }
# Nothing is timed here, so two at a time.
for tree in c d e; do
  echo "=== the sound, old against $tree"
  for part in 0 1; do
    bin/old-tail compare "bin/old-tail sound $part 2" "bin/$tree-tail sound $part 2" > "said-$part" 2>&1 &
    going[part]=$!
  done
  for part in 0 1; do wait "${going[part]}" || bad=1; done
  cat said-0 said-1
  [ -z "$song" ] || bin/old-tail compare "bin/old-song sound" "bin/$tree-song sound" || bad=1
  echo "at $SECONDS s"
done
# From here on one thing at a time, because it's timed.
for tree in old c d e; do echo "=== after a sound: $tree"; timeout 300 "bin/$tree-tail" tail 30 3 || bad=1; echo "at $SECONDS s"; done
echo "=== while music plays, ns a sample, in turns"; timeout 300 python3 try/turns.py 9 steady tail old c d e || bad=1
echo "at $SECONDS s"
if [ -n "$song" ]; then
  echo "=== First song, in turns"; python3 try/turns.py 5 time song old c d e || bad=1
  echo "at $SECONDS s"
  echo "=== the lasting test"
  cd trees/c
  try() { echo "--- $1"; cargo test --quiet --locked -p nodes --test beyond_try 2>&1 | grep -vE '^\s*$|stack backtrace|RUST_BACKTRACE' | tail -25 || true; }
  cargo test --quiet --locked -p kit 2>&1 | tail -30 || true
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
fi
echo "done at $SECONDS s, bad=$bad"
exit $bad
