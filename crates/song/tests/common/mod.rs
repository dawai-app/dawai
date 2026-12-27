//! Made-up nodes: the song mustn't know any real ones.
#![allow(dead_code)] // each test file uses some of it
use song::*;
use std::sync::Arc;
use time::Ticks;

pub mod desk;
pub mod disk;
pub mod fits;

pub fn setting(
    id: &'static str,
    holds: Hold,
    start: impl Into<Value>,
    amount: Option<Hold>,
) -> Setting {
    Setting {
        id,
        shown: None,
        scale: match holds {
            Hold::Number { .. } | Hold::Whole { .. } => Scale::Evenly,
            _ => Scale::Never,
        },
        holds,
        start: Some(start.into()),
        unit: "",
        fast: false,
        amount,
        written: Written::default(),
        amount_written: Written::new(|x| format!("{x:+}")),
    }
}

/// A setting with a unit, which the song only knows from what it's handed.
pub fn in_unit(unit: &'static str, amount: &'static str, setting: Setting) -> Setting {
    Setting {
        unit,
        written: Written::new(move |x| format!("{x} {unit}")),
        amount_written: Written::new(move |x| format!("{x:+} {amount}")),
        ..setting
    }
}

fn recording(id: &'static str) -> Setting {
    Setting {
        id,
        shown: None,
        holds: Hold::Recording,
        scale: Scale::Never,
        start: None,
        unit: "recording",
        fast: false,
        amount: None,
        written: Written::default(),
        amount_written: Written::default(),
    }
}

/// The nodes for most examples. Tracks have none of their own.
pub fn nodes() -> Arc<Nodes> {
    Arc::new(Nodes::new(basic()))
}

fn basic() -> Vec<NodeInfo> {
    let number = |low, high| Hold::Number { low, high };
    let steps = Some(number(-120.0, 120.0));
    vec![
        NodeInfo {
            id: "plain",
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "wobbler",
            gives_sound: true,
            inputs: vec!["sound", "trigger"],
            settings: vec![
                // The ends as a 32-bit program would give them.
                Setting {
                    scale: Scale::ByTimes,
                    ..in_unit(
                        "Hz",
                        "st",
                        setting("speed", number(f64::from(0.1f32), 20_000.0), 800.0, steps),
                    )
                },
                Setting {
                    fast: true,
                    amount_written: Written::new(|x| format!("{x:+} %")),
                    ..setting("depth", number(0.0, 100.0), 20.0, steps)
                },
                setting("shape", Hold::Choice(&["round", "square"]), "round", None),
                setting("count", Hold::Whole { low: 1, high: 8 }, 3i64, steps),
                setting("hold", Hold::Switch, false, None),
            ],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "pause",
            gives_sound: true,
            late_on_purpose: true,
            inputs: vec!["sound"],
            // Sound can move it too, as a Delay's.
            settings: vec![Setting {
                fast: true,
                ..setting("time", number(1.0, 500.0), 20.0, steps)
            }],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "knob",
            settings: vec![in_unit(
                "%",
                "%",
                setting("turned_up", number(0.0, 100.0), 35.0, None),
            )],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "sender",
            runs_once: true,
            gives_sound: true,
            only_sends_on: true,
            inputs: vec!["sound"],
            settings: vec![setting("level", number(-60.0, 12.0), 0.0, steps)],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "crate",
            gives_sound: true,
            holds_nodes: true,
            inputs: vec!["out"],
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
            gives_sound: true,
            settings: vec![
                recording("reel"),
                setting("level", number(-60.0, 12.0), 0.0, steps),
                setting("turned_down", Hold::Switch, false, None),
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
    ]
}

/// All of those, and what every track has, a control, and a box like the real one: it can't go in
/// another.
pub fn all_nodes() -> Arc<Nodes> {
    Arc::new(with_tracks(vec![]))
}

/// All of those, and one more that a new song's final mix has after its level.
pub fn nodes_with_a_final_mix() -> Arc<Nodes> {
    let number = |low, high| Hold::Number { low, high };
    let squash = NodeInfo {
        id: "squash",
        runs_once: true,
        gives_sound: true,
        inputs: vec!["sound"],
        settings: vec![
            setting("push", number(-12.0, 24.0), 0.0, None),
            setting("ceiling", number(-24.0, 0.0), -1.0, None),
        ],
        ..NodeInfo::default()
    };
    Arc::new(with_tracks(vec![squash]).with_final_mix("squash", "Squash", "push"))
}

/// The same as [`all_nodes`], and its control can move the tempo, as a macro does.
pub fn nodes_with_a_macro() -> Arc<Nodes> {
    Arc::new(with_a_control(vec![], Some("value")))
}

pub fn with_tracks(more: Vec<NodeInfo>) -> Nodes {
    with_a_control(more, None)
}

fn with_a_control(more: Vec<NodeInfo>, knob: Option<&'static str>) -> Nodes {
    let number = |low, high| Hold::Number { low, high };
    let steps = Some(number(-120.0, 120.0));
    let sound = |id, runs_once| NodeInfo {
        id,
        runs_once,
        gives_sound: true,
        inputs: vec!["sound"],
        ..NodeInfo::default()
    };
    let level = setting("level", number(-60.0, 6.0), 0.0, steps);
    let mut all = basic();
    all.extend([
        sound("arrive", true),
        sound("leave", true),
        NodeInfo {
            settings: vec![setting("mute", Hold::Switch, false, None)],
            ..sound("hush", false)
        },
        NodeInfo {
            settings: vec![level.clone()],
            ..sound("loud", false)
        },
        NodeInfo {
            id: "sway",
            settings: vec![setting("depth", number(0.0, 100.0), 100.0, steps)],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "hand",
            runs_once: true,
            knob,
            settings: vec![setting("value", number(0.0, 100.0), 0.0, steps)],
            ..NodeInfo::default()
        },
        NodeInfo {
            id: "case",
            runs_once: true,
            plays_notes: true,
            holds_nodes: true,
            gives_sound: true,
            inputs: vec!["out"],
            settings: vec![level],
            lists: vec![List {
                id: "rows",
                values: vec![setting(
                    "note",
                    Hold::Whole { low: 0, high: 127 },
                    36i64,
                    None,
                )],
            }],
            ..NodeInfo::default()
        },
    ]);
    all.extend(more);
    Nodes::new(all).with_track(TrackNodes {
        arrives: "arrive",
        mute: "hush",
        level: "loud",
        leaves: "leave",
    })
}

pub fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

/// `16q` is a time in quarter notes, `4` a whole number, `4.0` a number, `t3` an id.
pub fn value(text: &str) -> Value {
    if let Some(quarters) = text.strip_suffix('q') {
        return Ticks::from_quarters(quarters.parse().unwrap()).into();
    }
    let whole = text.parse().map(Value::Whole).ok();
    let number = || text.parse().map(Value::Number).ok();
    let id = || text.parse().map(Value::Id).ok();
    match text {
        "yes" => true.into(),
        "no" => false.into(),
        _ => whole.or_else(number).or_else(id).unwrap_or(text.into()),
    }
}

pub fn make(id: Id, fields: &str) -> Step {
    let fields = fields.split(' ').map(|field| {
        let (name, text) = field.split_once('=').unwrap();
        (name.to_string(), value(text))
    });
    Step::make(id, fields)
}

pub fn set(id: &str, field: &'static str, to: &str) -> Step {
    Step::set(id.parse().unwrap(), field, value(to))
}
