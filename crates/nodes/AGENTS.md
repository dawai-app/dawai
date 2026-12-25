# Nodes

Read [plan/node-files.md](../../plan/node-files.md) first. It has everything a node may use, with examples to copy.

- **A node is one file in `src/all/`,** named after its id. Edit nothing else to add one. The build finds it.
- **Check one node:** `NODE=lfo cargo test -p nodes --lib -- lfo:: every_node::`. It's one test program, because building a second took as long as the first.
- **Tests in a node file can't use `std`,** like the rest of it. `TAU`, for example, comes from the kit.
- **Hear it, and what it costs:** `cargo run --release -p nodes --example hear -- lfo cycle=2`
- **Format it:** `rustfmt --edition 2024 crates/nodes/src/all/*.rs`. `cargo fmt` can't see these files.
- **A new shared rule** goes in `tests/rules/mod.rs`, with a line in `src/every_node.rs` and a small node that breaks it in `tests/rules_notice.rs`.
- **Where a node should be silent,** use `assert_eq!(x, 0.0)`: `assert_near` lets -46 dB through.
- **A setting that slides:** try it with `.moves`, slowly, and not only with `.then`.
- **To test for a click** in something that also gets louder, look at the bend, `w[2] - 2.0 * w[1] + w[0]`, not the step.
- **Loops in recordings:** compare with the same recording written out in full, also for loops shorter than what's read at once.
- **If a node you believe is right fails the rule on rates,** look for a count of samples, or something read once a block. If it's still right, it goes to the chief architect. Nobody loosens the numbers.
- **Changing a shared rule:** run the old and the new side by side, on right nodes as well as wrong ones.
- **A setting takes 5 ms to arrive,** so a node waits that long before starting a fade of its own.
- **Fixed delays are whole samples at 48,000 Hz.**
