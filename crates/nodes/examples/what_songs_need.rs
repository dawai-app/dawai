//! Prints what songs rely on for every node, one node to a line, as JSON. `checks/full/nodes-keep-old-songs` compares
//! main's with this branch's, and each is printed by its own copy of this file.
//!
//! Something more to compare? Print it here, then compare it there. Never stop printing something: main's copy still
//! does, so the check would fail.
use kit::describe::{Def, Gives, Setting, Unit, nodes};
use nodes as _;

fn main() {
    for def in nodes() {
        println!("{}", node(def));
    }
}

fn node(def: &Def) -> String {
    let id = def.id;
    let takes: Vec<_> = def
        .takes
        .iter()
        .map(|x| format!("{x:?}").to_lowercase())
        .collect();
    let gives = match def.gives {
        Gives::FastControl => "Control(fast)".into(),
        other => format!("{other:?}"),
    };
    let runs = format!("{:?}", def.runs);
    let settings = all(def.settings);
    let list = match &def.list {
        Some(list) => format!(
            "{{\"id\": {:?}, \"settings\": {}}}",
            list.id,
            all(list.each)
        ),
        None => "null".into(),
    };
    format!(
        "{{\"id\": {id:?}, \"takes\": {takes:?}, \"gives\": {gives:?}, \"runs\": {runs:?}, \"settings\": {settings}, \"list\": {list}}}"
    )
}

fn all(settings: &[Setting]) -> String {
    let each: Vec<_> = settings.iter().map(one).collect();
    format!("[{}]", each.join(", "))
}

fn one(s: &Setting) -> String {
    let Setting {
        id,
        unit,
        lowest,
        highest,
        start,
        choices,
        fast,
        ..
    } = s;
    // A `Level` at its lowest is silent. So the same number can mean something else once the range is wider.
    let silent = *unit == Unit::Level && start <= lowest;
    let start_in_words = s.written(*start);
    let range_in_words = format!("{} to {}", unit.written(*lowest), unit.written(*highest));
    format!(
        "{{\"id\": {id:?}, \"unit\": \"{unit:?}\", \"lowest\": {lowest:?}, \"highest\": {highest:?}, \"range_in_words\": {range_in_words:?}, \"start\": {start:?}, \"silent\": {silent}, \"start_in_words\": {start_in_words:?}, \"choices\": {choices:?}, \"fast\": {fast}}}"
    )
}
