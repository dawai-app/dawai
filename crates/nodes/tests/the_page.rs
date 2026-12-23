//! plan/node-files.md shows two nodes in full. They're the real ones.

#[test]
fn the_page_shows_the_real_nodes() {
    let page = include_str!("../../../plan/node-files.md");
    for (file, text) in [
        ("lfo.rs", include_str!("../src/all/lfo.rs")),
        ("compressor.rs", include_str!("../src/all/compressor.rs")),
    ] {
        assert!(
            page.contains(&format!("```rust\n{text}```")),
            "{file} isn't as plan/node-files.md shows it. Change whichever is wrong"
        );
    }
}
