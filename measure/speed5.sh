# Engine speed at ec5d1a2c and at this head, one build after the other in /work/ahead.
cd /work/ahead; H=$(git rev-parse HEAD)
cargo build -q --release -p engine --example speed && cp target/release/examples/speed /work/speed-after
git checkout -q --detach ec5d1a2c && cargo build -q --release -p engine --example speed && cp target/release/examples/speed /work/speed-before
git checkout -q aaw/builder-29-ahead; git status --short; git log --oneline -1
for i in 1 2 3; do for w in before after; do echo "== $w"; /work/speed-$w; done; done
