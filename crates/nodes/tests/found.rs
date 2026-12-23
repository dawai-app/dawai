//! Every file in `src/all` is found through the kit's list, though nothing here names one. `./check full` runs this in
//! an optimised build too, where the linker leaves out whatever it thinks nobody needs.
use nodes as _;
use std::fs;

#[test]
fn every_file_is_found_without_being_named() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/all");
    let files = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut files: Vec<_> = files
        .filter_map(|file| file.strip_suffix(".rs").map(str::to_string))
        .collect();
    files.push("notes".into()); // the Notes box, whose description is in the kit
    files.sort();
    let found: Vec<_> = kit::describe::nodes().iter().map(|def| def.id).collect();
    assert_eq!(found, files);
}
