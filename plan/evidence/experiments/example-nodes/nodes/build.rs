// Every file in src/all is a node. No list to edit.
fn main() {
    println!("cargo:rerun-if-changed=src/all");
    let dir = format!("{}/src/all", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
    files.sort();
    let text: String = files.iter().map(|p| format!("#[path = {:?}] pub mod {};\n", p, p.file_stem().unwrap().to_str().unwrap())).collect();
    std::fs::write(format!("{}/all.rs", std::env::var("OUT_DIR").unwrap()), text).unwrap();
}
