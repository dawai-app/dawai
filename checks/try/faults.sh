F=crates/nodes/src/all/sampler.rs; cp $F /tmp/keep.rs
try() {
  cp /tmp/keep.rs $F; python3 - "$2" "$3" <<'P'
import sys
p='crates/nodes/src/all/sampler.rs'; s=open(p).read(); assert s.count(sys.argv[1])==1, sys.argv[1]
open(p,'w').write(s.replace(sys.argv[1],sys.argv[2]))
P
  echo "FAULT $1:"; cargo test --no-fail-fast -p nodes -p engine --lib --test beyond_try --test partway 2>&1 | grep -E "^test .*FAILED|^error|could not compile" | sort -u | head -8
}
try "none" "let mut old" "let mut old"
try "nothing is cut softly" "if io.started.0[v] || io.jumped {" "if false && io.jumped {"
try "a jump is not looked at" "if io.started.0[v] || io.jumped {" "if io.started.0[v] {"
try "nothing comes in softly" "if in_box || io.note" "if in_box || true || io.note"
try "it also comes in softly in a box" "if in_box || io.note" "if io.note"
try "the old note stands still as it fades" "[old.speed; BLOCK]" "[0.0; BLOCK]"
cp /tmp/keep.rs $F
