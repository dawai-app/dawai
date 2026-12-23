# Draft: throwaway mixing tests

Not product code, and not for merging. Results are in the mixing architect's comments on issue #4.

- `src/main.rs`: loudness, stems, solo and delay changes. `cargo run --release`
- `limiter/limiter.rs`: the example limiter, changed so that peaks between samples stay under the ceiling and `push` can go below 0. It was tried in a copy of `example-nodes`, under the name `limiter2`, beside the one there.
- `limiter/compare.rs`: the comparison of the two. It needs both files in that copy, and `ebur128` for its tests.
- `blur/`: how far the balance bands are out near 60 Hz, and two rules for finding clashes. `clash2` is the rule in #117, and `clash3` tries it at three sample rates, with and without silence after each window: #117 uses it with. `cargo run --release --bin blur 48000`, `--bin clash`, `--bin clash2`
- `faster/spectrum.rs`: the frequency maths in `crates/measure`, about three times as fast for clashes. It goes in place of that crate's own `src/spectrum.rs` as in pull request #325. `meter.rs` is an example that times `Meter`.
