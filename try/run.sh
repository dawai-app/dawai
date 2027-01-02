set -euo pipefail
BASE=221569b7a1a857c3b547b03329fc017edce1764e
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="$PWD/target"
uname -m; nproc; lscpu | grep -E "Model name|MHz|L2|L1d"; rustc -vV
mkdir -p bin trees
for tree in old a b; do
  mkdir "trees/$tree"
  git archive HEAD | tar -x -C "trees/$tree"
done
for file in $(git diff --name-only "$BASE" HEAD -- crates | grep -v examples/); do git show "$BASE:$file" > "trees/old/$file"; done
cp try/b/filter.rs try/b/line.rs trees/b/crates/kit/src/sound/
cp try/b/room.rs trees/b/crates/nodes/src/all/
diff -r trees/old/crates trees/a/crates | grep '^[<>]' || true
diff -rq trees/a/crates trees/b/crates || true
if [ "$(uname -m)" = aarch64 ]; then song=1; else song=; fi
for tree in old a b; do
  (cd "trees/$tree"; cargo build --quiet --locked --release -p nodes --example tail ${song:+-p dawai --example song_tail})
  cp target/release/examples/tail "bin/$tree-tail"
  [ -z "$song" ] || cp target/release/examples/song_tail "bin/$tree-song"
  echo "built $tree at $SECONDS s"
done
cmp bin/old-tail bin/a-tail && exit 1
cmp bin/a-tail bin/b-tail && exit 1
bad=0
for tree in a b; do
  echo "=== the sound, old against $tree"
  bin/old-tail compare "bin/old-tail sound" "bin/$tree-tail sound" || bad=1
  [ -z "$song" ] || bin/old-tail compare "bin/old-song sound" "bin/$tree-song sound" || bad=1
  echo "at $SECONDS s"
done
if [ -n "$song" ]; then
  echo "=== First song, in turns"; python3 try/turns.py 11 time song old a b || bad=1
  echo "at $SECONDS s"
  echo "=== while music plays, ns a sample, in turns"; python3 try/turns.py 25 steady tail old a b || bad=1
  echo "at $SECONDS s"
  for tree in old a; do echo "=== after a sound: $tree"; timeout 300 "bin/$tree-tail" tail 60 1 || bad=1; done
else
  for tree in old a b; do echo "=== after a sound: $tree"; timeout 700 "bin/$tree-tail" tail 60 3 || bad=1; echo "at $SECONDS s"; done
  echo "=== while music plays, ns a sample, in turns"; timeout 300 python3 try/turns.py 7 steady tail old a b || bad=1
fi
echo "done at $SECONDS s, bad=$bad"
exit $bad
