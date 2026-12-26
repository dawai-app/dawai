//! Builds every file in `sounds` at the top of the repository into the program, so there's no list to edit.
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=../../sounds");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../sounds");
    let folder = folder.canonicalize().unwrap();
    let mut paths: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    paths.sort();
    let mut all = String::from("[\n");
    for path in paths {
        let file = path.file_name().unwrap().to_str().unwrap();
        if file.starts_with('.') {
            continue;
        }
        let id = file.strip_suffix(".jsonl").unwrap_or("");
        let is_good = id.starts_with(|c: char| c.is_ascii_lowercase())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !is_good {
            println!(
                "cargo::error=sounds/{file}: a sound is one file named after its id, in small letters, digits and _, such as `my_clap.jsonl`"
            );
            continue;
        }
        writeln!(all, "({id:?}, include_str!({path:?})),").unwrap();
    }
    all.push(']');
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("sounds.rs"),
        all,
    )
    .unwrap();
}
