//! Made-up nodes: the song mustn't know any real ones.
use song::*;
use std::sync::Arc;

fn setting(
    id: &'static str,
    holds: Hold,
    start: impl Into<Value>,
    amount: Option<Hold>,
) -> Setting {
    Setting {
        id,
        holds,
        start: Some(start.into()),
        amount,
    }
}

fn recording(id: &'static str) -> Setting {
    Setting {
        id,
        holds: Hold::Names(&[Kind::Sample]),
        start: None,
        amount: None,
    }
}

pub fn nodes() -> Arc<Nodes> {
    let number = |low, high| Hold::Number { low, high };
    let steps = Some(number(-120.0, 120.0));
    Arc::new(Nodes::new(vec![
        NodeInfo {
            id: "plain",
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "wobbler",
            inputs: vec!["sound", "trigger"],
            settings: vec![
                // The ends as a 32-bit program would give them.
                setting("speed", number(f64::from(0.1f32), 20_000.0), 800.0, steps),
                setting("depth", number(0.0, 100.0), 20.0, steps),
                setting("shape", Hold::Choice(&["round", "square"]), "round", None),
                setting("count", Hold::Whole { low: 1, high: 8 }, 3i64, steps),
                setting("hold", Hold::Switch, false, None),
            ],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "sender",
            only_sends_on: true,
            inputs: vec!["sound"],
            settings: vec![setting("level", number(-60.0, 12.0), 0.0, steps)],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "crate",
            holds_nodes: true,
            inputs: vec!["notes", "out"],
            settings: vec![setting(
                "voices",
                Hold::Whole { low: 1, high: 64 },
                8i64,
                None,
            )],
            lists: vec![List {
                id: "rows",
                values: vec![
                    setting(
                        "name",
                        Hold::Text {
                            longest: 50,
                            lines: false,
                        },
                        "",
                        None,
                    ),
                    setting("note", Hold::Whole { low: 0, high: 127 }, 36i64, None),
                ],
            }],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "tape",
            inputs: vec!["notes"],
            settings: vec![
                recording("reel"),
                setting("level", number(-60.0, 12.0), 0.0, steps),
            ],
            lists: vec![List {
                id: "reels",
                values: vec![
                    recording("reel"),
                    setting("trim", number(-24.0, 24.0), 0.0, None),
                ],
            }],
            ..NodeInfo::default()
        },
    ]))
}
