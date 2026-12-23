//! Makes every file in `src/all` a node, so there's no list to edit. It also stops what a node may not do and the
//! compiler wouldn't: using anything outside the kit.
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=src/all");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("src/all");
    let mut paths: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    paths.sort();
    let mut modules = String::new();
    for path in paths {
        let file = path.file_name().unwrap().to_str().unwrap();
        if file.starts_with('.') {
            continue;
        }
        let id = file.strip_suffix(".rs").unwrap_or("");
        if !good_id(id) {
            wrong(
                file,
                "a node is one file named after its id, in small letters, digits and _, such as `my_node.rs`",
            );
            continue;
        }
        check(file, &fs::read_to_string(&path).unwrap());
        // `r#` because some ids, such as `in`, are words of Rust's own.
        writeln!(modules, "#[path = {path:?}]\nmod r#{id};").unwrap();
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("all.rs"),
        modules,
    )
    .unwrap();
}

fn good_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !["self", "super", "crate"].contains(&id)
}

fn wrong(place: &str, what: &str) {
    println!("cargo::error=crates/nodes/src/all/{place}: {what}");
}

fn check(file: &str, text: &str) {
    let mut nodes = 0;
    for (number, line) in (1..).zip(text.lines()) {
        let place = format!("{file}:{number}");
        for (word, before, after) in words(line) {
            match word {
                "node" if after.starts_with('!') => nodes += 1,
                "std" | "core" | "alloc" if after.starts_with("::") => {
                    wrong(
                        &place,
                        &format!("a node can't use `{word}`, only what `use kit::*;` brings in"),
                    );
                }
                "super" if after.starts_with("::") => wrong(
                    &place,
                    "a node can't use `super`. For tests, write `#[test]` straight in the file, with no `mod tests`",
                ),
                "crate" | "nodes" if after.starts_with("::") => {
                    wrong(
                        &place,
                        "a node can't use another node. Maths that two need goes in the kit",
                    );
                }
                "static" if !before.ends_with('\'') => {
                    wrong(&place, "a node keeps all it remembers in `State`")
                }
                "thread_local" => wrong(&place, "a node keeps all it remembers in `State`"),
                "unsafe" | "extern" => wrong(&place, &format!("a node can't use `{word}`")),
                _ => {}
            }
        }
    }
    match nodes {
        0 => wrong(
            file,
            "there's no `node!` in it. Every file in this folder is a node",
        ),
        1 => {}
        _ => wrong(
            file,
            "there's more than one `node!` in it. Each node has a file of its own",
        ),
    }
}

/// Each word in a line of code, with what comes before and after it. Leaves out comments, and text in quotes.
fn words(line: &str) -> Vec<(&str, &str, &str)> {
    let mut words = vec![];
    let (mut quoted, mut start, mut last) = (false, None, ' ');
    for (i, c) in line.char_indices().chain([(line.len(), ' ')]) {
        let letter = !quoted && (c.is_ascii_alphanumeric() || c == '_');
        match start {
            None if letter => start = Some(i),
            Some(from) if !letter => {
                words.push((&line[from..i], &line[..from], &line[i..]));
                start = None;
            }
            _ => {}
        }
        if c == '"' && last != '\\' {
            quoted = !quoted;
        }
        if !quoted && c == '/' && last == '/' {
            break;
        }
        last = c;
    }
    words
}
