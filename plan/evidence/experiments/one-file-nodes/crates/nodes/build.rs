// Every file in src/all is a node. Nobody edits a list.
fn main() {
    println!("cargo:rerun-if-changed=src/all");
    let mut v: Vec<_> = std::fs::read_dir("src/all").unwrap().map(|e| e.unwrap().path().canonicalize().unwrap()).collect();
    v.sort();
    let s: String = v.iter().map(|p| format!("#[path = {p:?}] mod {};\n", p.file_stem().unwrap().to_str().unwrap())).collect();
    std::fs::write(format!("{}/all.rs", std::env::var("OUT_DIR").unwrap()), s).unwrap();
}
