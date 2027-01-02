set -euo pipefail
BASE=221569b7a1a857c3b547b03329fc017edce1764e
export PATH="$HOME/.cargo/bin:$PATH"
uname -m; nproc; lscpu | grep -E "Model name|MHz|L2|L1d"; rustc -vV
mkdir -p bin trees
for tree in old f g h; do
  mkdir "trees/$tree"
  # m: dated now. cargo takes older files for ones it has already built.
  git archive HEAD | tar -xm -C "trees/$tree"
done
for file in $(git diff --name-only "$BASE" HEAD -- crates | grep -v examples/); do
  if git cat-file -e "$BASE:$file" 2>/dev/null; then git show "$BASE:$file" > "trees/old/$file"; else rm "trees/old/$file"; fi
done
sed -i "s/const GONE: f32 = 1e-18;/const GONE: f32 = 1e-20;/" trees/g/crates/kit/src/sound/filter.rs
cp try/h/line.rs trees/h/crates/kit/src/sound/line.rs
diff -rq trees/old/crates trees/f/crates || true
diff -r trees/f/crates trees/g/crates || true
diff -r trees/f/crates trees/h/crates || true
if [ "$(uname -m)" = aarch64 ]; then song=1; else song=; fi
# Where code happens to lie in memory can make a node several percent slower or quicker. So each is built three ways.
flags=("" "-Cllvm-args=-align-all-functions=6 -Cllvm-args=-align-loops=64" "-Cllvm-args=-align-all-functions=5 -Cllvm-args=-align-loops=32")
build() { # tree, way
  export CARGO_TARGET_DIR="$PWD/target$2" RUSTFLAGS="${flags[$2]}"
  find "trees/$1/crates" -name '*.rs' -exec touch {} +
  (cd "trees/$1"; cargo build --quiet --locked --release -p nodes --example tail ${song:+-p dawai --example song_tail})
  cp "$CARGO_TARGET_DIR/release/examples/tail" "bin/$1$2-tail"
  [ -z "$song" ] || cp "$CARGO_TARGET_DIR/release/examples/song_tail" "bin/$1$2-song"
  echo "built $1$2 at $SECONDS s"
}
for way in 0 1 2; do for tree in old f h; do build "$tree" "$way"; done; done
[ -n "$song" ] || build g 0
unset RUSTFLAGS
export CARGO_TARGET_DIR="$PWD/target0"
bad=0
for pair in "old0 f0" "f0 h0" "old0 old1" "old1 old2"; do
  set -- $pair
  cmp -s "bin/$1-tail" "bin/$2-tail" && { echo "FAILED: $1 and $2 are the same program"; exit 1; }
done
# Nothing is timed here, so two at a time.
for tree in f h; do
  echo "=== the sound, old against $tree"
  for part in 0 1; do
    bin/old0-tail compare "bin/old0-tail sound $part 2" "bin/${tree}0-tail sound $part 2" > "said-$part" 2>&1 &
    going[part]=$!
  done
  for part in 0 1; do wait "${going[part]}" || bad=1; done
  cat said-0 said-1
  [ -z "$song" ] || bin/old0-tail compare "bin/old0-song sound" "bin/${tree}0-song sound" || bad=1
  echo "at $SECONDS s"
done
# From here on one thing at a time, because it's timed. No node is slow after a sound on ARM, as the runs before showed.
if [ -z "$song" ]; then
  for tree in old f g h; do echo "=== after a sound: $tree"; timeout 300 "bin/${tree}0-tail" tail 30 3 || bad=1; echo "at $SECONDS s"; done
fi
echo "=== while music plays, ns a sample, in turns"; timeout 500 python3 try/turns.py 5 steady tail old f h || bad=1
echo "at $SECONDS s"
if [ -n "$song" ]; then
  echo "=== First song, in turns"; timeout 600 python3 try/turns.py 3 time song old f h || bad=1
  echo "at $SECONDS s"
  echo "=== the lasting test"
  cd trees/f
  try() { echo "--- $1"; cargo test --quiet --locked -p nodes --test beyond_try 2>&1 | grep -vE '^\s*$|stack backtrace|RUST_BACKTRACE' | tail -25 || true; }
  cargo test --quiet --locked -p nodes --lib 2>&1 | tail -30 || true
  try "as it is"
  python3 - <<'P'
p = "crates/nodes/src/all/echo.rs"
s = open(p).read()
assert s.count("filter.settle();") == 1
open(p, "w").write(s.replace("filter.settle();", "let _ = filter;"))
P
  try "no settle in echo"
fi
echo "done at $SECONDS s, bad=$bad"
exit $bad
