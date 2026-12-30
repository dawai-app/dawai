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
- **Give `delays` as a time that's a whole number of samples at 48,000 Hz.**
- **The shared rules miss things,** so check by hand: anything tied to 48 kHz, sound up to 3 samples later than `delays` says, lists with more than one entry, loudness at 96,000, and a random control with a rate written into it.
- **A new field in `examples/what_songs_need.rs`** isn't compared with old songs until main prints it too: check it by hand.
- **When a test sound's level changes,** check every fixed limit it's compared with.
- **Recordings and repeats:** test with different roots and two different sides (`.stereo`); try a time setting twice as long, a negative speed and NaN (`as usize` makes it 0). Print level and silence for recordings of 5 to 1,000 ms, up to three octaves up. Across a song jump, use a tone that carries on and look at the biggest step. For quality, play a tone recorded at 44,100 on 48,000, take out the best-fitting tone and measure what's left.
- **Effects with feedback:** play a tone on the ringing pitch and drop the feedback quickly from its top. Output that was turned down can come out suddenly loud.
- **To show that a changed node sounds the same,** on a throwaway branch: put main's file beside it with another id and no tests, after the checks that count nodes, and compare both through `Try` with random settings. `Try` plays on after `finished`: a node has to give silence itself.
