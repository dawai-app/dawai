# Nodes

Read [plan/node-files.md](../../plan/node-files.md) first. It has everything a node may use, with examples to copy.

- **A node is one file in `src/all/`,** named after its id. Edit nothing else to add one. The build finds it.
- **Check one node:** `NODE=lfo cargo test -p nodes --lib -- lfo:: every_node::`. It's one test program, because building a second took as long as the first.
- **Tests in a node file can't use `std`,** like the rest of it. `TAU`, for example, comes from the kit.
- **Hear it, and what it costs:** `cargo run --release -p nodes --example hear -- lfo cycle=2`
- **Format it:** `rustfmt --edition 2024 crates/nodes/src/all/*.rs`. `cargo fmt` can't see these files.
- **A new shared rule** goes in `tests/rules/mod.rs`, with a line in `src/every_node.rs` and a small node that breaks it in `tests/rules_notice.rs`.
