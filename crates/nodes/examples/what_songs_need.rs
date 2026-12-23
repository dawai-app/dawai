//! Prints what songs rely on for every node, one node to a line, as JSON. `checks/full/nodes-keep-old-songs` compares
//! main's with this branch's, and each is printed by its own copy of this file.
use kit::describe::{Setting, Unit, nodes};
use nodes as _;

fn main() {
    for def in nodes() {
        let list = match &def.list {
            Some(list) => format!(
                "{{\"id\": {:?}, \"settings\": {}}}",
                list.id,
                all(list.each)
            ),
            None => "null".into(),
        };
        println!(
            "{{\"id\": {:?}, \"settings\": {}, \"list\": {list}}}",
            def.id,
            all(def.settings)
        );
    }
}

fn all(settings: &[Setting]) -> String {
    let each: Vec<_> = settings.iter().map(one).collect();
    format!("[{}]", each.join(", "))
}

fn one(s: &Setting) -> String {
    // A `Level` at its lowest is silent. So the same number can mean something else once the range is wider.
    let silent = s.unit == Unit::Level && s.start <= s.lowest;
    format!(
        "{{\"id\": {:?}, \"unit\": \"{:?}\", \"start\": {:?}, \"silent\": {silent}, \"start_in_words\": {:?}, \"choices\": {:?}}}",
        s.id,
        s.unit,
        s.start,
        s.written(s.start),
        s.choices
    )
}
