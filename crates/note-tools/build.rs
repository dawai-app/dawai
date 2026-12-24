//! Makes every file in `src/all` a note tool, so there's no list to edit.
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=src/all");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("src/all");
    let files = fs::read_dir(folder).unwrap();
    let mut paths: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    paths.sort();
    let (mut modules, mut tools) = (String::new(), String::new());
    for path in paths {
        let file = path.file_name().unwrap().to_str().unwrap();
        if file.starts_with('.') {
            continue;
        }
        let id = file.strip_suffix(".rs").unwrap_or("");
        if !good_id(id) {
            println!(
                "cargo::error=crates/note-tools/src/all/{file}: a note tool is one file named after its id, in small letters, digits and _, such as `octave_up.rs`"
            );
            continue;
        }
        writeln!(modules, "#[path = {path:?}]\nmod r#{id};").unwrap();
        writeln!(tools, "r#{id}::tool(),").unwrap();
    }
    let all = format!("{modules}\nfn all() -> Vec<Tool> {{\nvec![{tools}]\n}}\n");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("all.rs");
    fs::write(out, all).unwrap();
}

fn good_id(id: &str) -> bool {
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(fits)
        && !["self", "super", "crate"].contains(&id)
}
