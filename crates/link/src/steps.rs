//! The steps of an edit, as a window asks for them. A new thing goes by a name the window made up, such as `?clip`, until
//! dawai has given it an id.
use serde_json::{Map, Value as Json};
use song::saving::text::read_field;
use song::{Id, KINDS, Kind, Step};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// What the window called its new things, and what they're called now.
pub type MadeUp = BTreeMap<String, Id>;

/// Why it isn't a request, and what to do about it.
#[derive(Debug, PartialEq)]
pub struct Wrong {
    pub wrong: String,
    pub fix: &'static str,
}

pub fn wrong<T>(wrong: impl Into<String>, fix: &'static str) -> Result<T, Wrong> {
    Err(Wrong {
        wrong: wrong.into(),
        fix,
    })
}

const FIX_STEP: &str = "A step has make, or set and a field, or remove, or do";
const FIX_NAME: &str = "Give each new thing a name of its own that starts with ?, such as ?clip";

/// What each new thing that a step makes is called, and its kind. The names of what actions make are looked at too, so none is
/// there twice. What those are is only known once they're done.
pub fn new_names(steps: &[Json]) -> Result<BTreeMap<String, Kind>, Wrong> {
    let mut new: BTreeMap<String, Kind> = BTreeMap::new();
    for step in steps {
        let Some(thing) = step.get("make") else {
            continue;
        };
        let kind = thing.get("kind").and_then(Json::as_str).unwrap_or_default();
        let Some(info) = KINDS.iter().find(|info| info.name == kind) else {
            let what = format!("there's no kind of thing called \"{kind}\"");
            return wrong(what, "Give one of those in plan/song-format.md");
        };
        let name = thing.get("id").and_then(Json::as_str).unwrap_or_default();
        if !name.starts_with('?') || new.insert(name.into(), info.kind).is_some() {
            return wrong(format!("a new {kind} can't be called \"{name}\""), FIX_NAME);
        }
    }
    let mut by_actions = BTreeSet::new();
    for names in steps.iter().filter_map(|step| step.get("as")) {
        let names = match names {
            Json::Array(names) => &names[..],
            name => std::slice::from_ref(name),
        };
        for name in names {
            let is_new = |name: &&str| {
                name.starts_with('?')
                    && !new.contains_key(*name)
                    && by_actions.insert(name.to_string())
            };
            if name.as_str().filter(is_new).is_none() {
                return wrong(format!("something new can't be called {name}"), FIX_NAME);
            }
        }
    }
    Ok(new)
}

pub fn read_step(step: Json, new: &MadeUp) -> Result<Step, Wrong> {
    let Json::Object(mut step) = step else {
        return wrong("a step isn't an object", FIX_STEP);
    };
    if let Some(Json::Object(thing)) = step.remove("make") {
        return make(thing, new);
    }
    if let Some(Json::String(id)) = step.remove("remove") {
        let id = find(&id, new)?;
        if id.kind() == Kind::Rack {
            let fix = "Use the action take_out_rack, or ungroup";
            return wrong("a rack can't be removed by a plain step", fix);
        }
        return Ok(Step::Remove(id));
    }
    let (Some(Json::String(id)), Some(Json::String(field))) =
        (step.remove("set"), step.remove("field"))
    else {
        return wrong("a step doesn't say what to do", FIX_STEP);
    };
    let id = find(&id, new)?;
    plain_set(id, &field)?;
    Ok(match step.remove("now") {
        Some(now) => {
            let now = value(id, &field, now, new)?;
            Step::set(id, field, now)
        }
        None => Step::clear(id, field),
    })
}

/// What a plain step may set of racks is a rack's name, and whether a macro in one is pinned. All else goes through an action:
/// it would skip the rule that only neighbours are grouped, or take devices out without joining the sound.
fn plain_set(id: Id, field: &str) -> Result<(), Wrong> {
    let fix = match (id.kind(), field) {
        (Kind::Rack, "name") => return Ok(()),
        (Kind::Rack, "on") => "Use the action switch_rack",
        (Kind::Rack, "in") => "Use the action move_rack",
        (Kind::Rack, _) => "Only its name is set by a plain step",
        (Kind::Node, "rack") => "Use the action group, ungroup or move_node",
        _ => return Ok(()),
    };
    let of = match id.kind() {
        Kind::Rack => "a rack",
        _ => "a device",
    };
    wrong(format!("a plain step can't set `{field}` of {of}"), fix)
}

fn make(mut thing: Map<String, Json>, new: &MadeUp) -> Result<Step, Wrong> {
    thing.remove("kind");
    let name = thing.remove("id");
    let id = find(
        name.as_ref().and_then(Json::as_str).unwrap_or_default(),
        new,
    )?;
    let mut fields: Vec<(Cow<'static, str>, song::Value)> = vec![];
    if id.kind() == Kind::Rack {
        return wrong(
            "a rack can't be made by a plain step",
            "Use the action group",
        );
    }
    for (field, holds) in thing {
        if id.kind() == Kind::Node && field == "rack" {
            let fix = "Use the action add_node with `in` the rack, or group";
            return wrong("a new device can't be put in a rack by a plain step", fix);
        }
        if id.kind() == Kind::Node && field == "pinned" {
            let fix = "Pin it with a plain set, once it's in its rack";
            return wrong("a new device in no rack can't be pinned", fix);
        }
        match holds {
            Json::Object(settings) if field == "set" => {
                for (setting, holds) in settings {
                    let field = format!("set.{setting}");
                    let holds = value(id, &field, holds, new)?;
                    fields.push((field.into(), holds));
                }
            }
            holds => {
                let holds = value(id, &field, holds, new)?;
                fields.push((field.into(), holds));
            }
        }
    }
    Ok(Step::make(id, fields))
}

pub fn value(id: Id, field: &str, holds: Json, new: &MadeUp) -> Result<song::Value, Wrong> {
    let read = read_field(id.kind(), field, holds, |name| new.get(name).copied());
    read.or_else(|why| {
        let fix = "Give it as a song's file has it. plan/song-format.md says how";
        wrong(format!("{field} can't be read: {why}"), fix)
    })
}

/// A new thing by its made-up name, or anything else by its id.
pub fn find(name: &str, new: &MadeUp) -> Result<Id, Wrong> {
    if let Some(id) = new.get(name) {
        return Ok(*id);
    }
    let id = name.parse();
    id.or_else(|_| {
        let fix = "Give an id from the song, or the name of something new in the same edit";
        wrong(format!("there's nothing called \"{name}\""), fix)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::Ticks;

    fn example(name: &str) -> Json {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    fn read_all(steps: &Json) -> Result<(Vec<Step>, MadeUp), Wrong> {
        let mut last = 59;
        let steps = steps.as_array().unwrap();
        let new = new_names(steps)?.into_iter().map(|(name, kind)| {
            last += 1;
            (name, Id::new(kind, last))
        });
        let new: MadeUp = new.collect();
        let steps = steps.iter().map(|step| read_step(step.clone(), &new));
        Ok((steps.collect::<Result<_, _>>()?, new))
    }

    #[test]
    fn the_edits_in_the_examples_are_understood() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let quarters = |x| song::Value::Time(Ticks::from_quarters(x));
        let sorted = |step: Step| match step {
            Step::Make { id, mut fields } => {
                fields.sort_by(|a, b| a.0.cmp(&b.0));
                Step::Make { id, fields }
            }
            step => step,
        };
        let edits = [
            (
                "window-edit",
                vec![
                    Step::make(
                        id("c60"),
                        [
                            ("at", quarters(96.0)),
                            ("for", quarters(16.0)),
                            ("from", quarters(0.0)),
                            ("in", id("t10").into()),
                            ("loop", quarters(8.0)),
                            ("name", "Reply".into()),
                        ],
                    ),
                    Step::make(
                        id("x61"),
                        [
                            ("at", quarters(0.0)),
                            ("in", id("c60").into()),
                            ("len", quarters(1.0)),
                            ("pitch", 46i64.into()),
                            ("vel", 100i64.into()),
                        ],
                    ),
                    Step::set(id("x33"), "pitch", 45i64),
                    Step::Remove(id("x34")),
                ],
            ),
            (
                "window-edit-drag",
                vec![Step::set(id("n21"), "set.cutoff", 900i64)],
            ),
            (
                "window-edit-again",
                vec![Step::set(id("x33"), "vel", 80i64)],
            ),
            (
                "window-edit-clear",
                vec![Step::clear(id("n21"), "set.cutoff")],
            ),
        ];
        for (name, want) in edits {
            let (steps, new) = read_all(&example(name)["steps"]).expect(name);
            let steps: Vec<_> = steps.into_iter().map(sorted).collect();
            assert_eq!(steps, want, "{name}");
            assert_eq!(new.len(), if name == "window-edit" { 2 } else { 0 });
        }
    }

    #[test]
    fn plain_steps_cant_make_or_change_a_rack() {
        for (wrong, fix) in [
            (
                json!([{"make": {"id": "?a", "kind": "rack", "in": "t3", "name": "Growl"}}]),
                "group",
            ),
            (
                json!([{"make": {"id": "?a", "kind": "node", "in": "t3", "is": "lfo", "rack": "k4"}}]),
                "add_node",
            ),
            (
                json!([{"make": {"id": "?a", "kind": "node", "in": "t3", "is": "macro", "pinned": true}}]),
                "plain set",
            ),
            (
                json!([{"set": "n5", "field": "rack", "now": "k4"}]),
                "group",
            ),
            (json!([{"set": "n5", "field": "rack"}]), "ungroup"),
            (
                json!([{"set": "k4", "field": "in", "now": "t3"}]),
                "move_rack",
            ),
            (
                json!([{"set": "k4", "field": "on", "now": false}]),
                "switch_rack",
            ),
            (json!([{"remove": "k4"}]), "take_out_rack"),
        ] {
            let refused = read_all(&wrong).expect_err(&wrong.to_string());
            assert!(refused.wrong.contains("rack"), "{refused:?}");
            assert!(refused.fix.contains(fix), "{refused:?}");
        }
        // A rack is renamed and a macro pinned by plain steps, and the same without racks is fine.
        let fine = json!([
            {"set": "k4", "field": "name", "now": "Growl"},
            {"set": "n5", "field": "pinned", "now": true},
            {"set": "n5", "field": "pinned"},
            {"set": "n5", "field": "name", "now": "Growl"},
            {"remove": "n5"},
        ]);
        assert!(read_all(&fine).is_ok());
    }

    #[test]
    fn a_made_up_name_only_counts_where_a_record_is_named() {
        let steps = json!([
            {"make": {"id": "?rain", "kind": "sample", "name": "?rain", "file": "a.wav"}},
            {"make": {"id": "?node", "kind": "node", "in": "t3", "set": {"sample": {"id": "?rain"}, "words": "?rain"}}},
            {"set": "n4", "field": "set.sample", "now": {"id": "?rain"}},
        ]);
        let (steps, new) = read_all(&steps).unwrap();
        let rain = song::Value::Id(new["?rain"]);
        let Step::Make { fields, .. } = &steps[0] else {
            panic!("{steps:?}");
        };
        assert!(fields.contains(&("name".into(), "?rain".into())));
        let Step::Make { fields, .. } = &steps[1] else {
            panic!("{steps:?}");
        };
        assert!(fields.contains(&("set.sample".into(), rain.clone())));
        assert!(fields.contains(&("set.words".into(), "?rain".into())));
        let node = "n4".parse().unwrap();
        assert_eq!(steps[2], Step::set(node, "set.sample", rain));
        // Two can't have the same name, and one that nobody made isn't there.
        for wrong in [
            json!([{"make": {"id": "?a", "kind": "clip"}}, {"make": {"id": "?a", "kind": "note"}}]),
            json!([{"set": "n4", "field": "set.sample", "now": {"id": "?b"}}]),
            json!([{"make": {"id": "?a", "kind": "clip"}}, {"do": "add_track", "as": "?a"}]),
            json!([{"do": "copy_clips", "copies": [], "as": ["?a", "?a"]}]),
            json!([{"do": "add_track", "as": "t4"}]),
        ] {
            assert!(read_all(&wrong).is_err(), "{wrong}");
        }
    }
}
