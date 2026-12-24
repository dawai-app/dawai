# Throwaway test code

Not product code: see [the warning](../README.md). Results are in [measurements.md](../measurements.md).

- **`example-nodes/`** The nine example nodes in [node-files.md](../../node-files.md), with a stand-in for the kit. `cargo test`, and `cargo run --release --example speed`
- **`seven-tools/`** The tools in [tools.md](../../tools.md): `tools.json` is what agents are told, and the rest is a pretend dawai that answers. `./serve.py tools`, then `./serve.py look '{}'`. `./jobs.py` plays the five jobs and writes `jobs.md`
- **`voice-cost/`** What a voice made of nodes costs. `RUSTFLAGS="-C target-cpu=native" cargo run --release`
- **`one-file-nodes/`** Whether a node can be one file. `cargo test -- --nocapture`. Its tests: `laws.rs` (the project), `landing.rs` (when changes land), `sound.rs` (settings and connections), `undo.rs` (three people, any order). `cargo run --release -p daemon 40` times real, silent audio.
- **`song-format/`** The records, undo and landing in [song-format.md](../../song-format.md) and [core.md](../../core.md). `cargo run 300`, or more sessions.
- **`four-players/`** What fresh agents were told and asked about players, for [players.md](../players.md)
