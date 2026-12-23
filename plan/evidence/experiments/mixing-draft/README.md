# Draft: throwaway mixing tests

Not product code, and not for merging. Results are in the mixing architect's comments on issue #4.

- `src/main.rs`: loudness, stems, solo and delay changes. `cargo run --release`
- `limiter/limiter.rs`: the example limiter, changed so that peaks between samples stay under the ceiling and `push` can go below 0. It was tried in a copy of `example-nodes`, under the name `limiter2`, beside the one there.
- `limiter/compare.rs`: the comparison of the two. It needs both files in that copy, and `ebur128` for its tests.
