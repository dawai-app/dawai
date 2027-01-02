//! A song for the tests here, with nodes that have the names of real ones. The real ones are tried in crates/dawai.
use song::{
    By, Hold, Id, Kind, List, NodeInfo, Nodes, Part, Scale, Setting, Song, Step, TrackNodes, Value,
    Who, Written,
};
use stage::{Ask, Asked, Stage};
use std::sync::Arc;
use time::Ticks;

pub fn quarters(quarters: f64) -> Value {
    Ticks::from_quarters(quarters).into()
}

fn setting(id: &'static str, holds: Hold, start: Value, unit: &'static str) -> Setting {
    let number = matches!(holds, Hold::Number { .. });
    let moved = Hold::Number {
        low: -120.0,
        high: 120.0,
    };
    let scale = match (number, unit) {
        (true, "Hz" | "ms") => Scale::ByTimes,
        (true, _) => Scale::Evenly,
        _ => Scale::Never,
    };
    Setting {
        id,
        shown: None,
        holds,
        scale,
        start: Some(start),
        unit: if unit == "Hz" { "hz" } else { unit }, // the unit's one word, as the real ones have it
        fast: false,
        amount: number.then_some(moved),
        written: Written::new(move |x| format!("{x} {unit}").trim().into()).and_read(move |text| {
            let text = text.replace('\u{a0}', " ");
            text.trim().trim_end_matches(unit).trim().parse().ok()
        }),
        amount_written: Written::new(|x| format!("{x:+} st")),
    }
}

fn number(id: &'static str, [low, high]: [f64; 2], start: f64, unit: &'static str) -> Setting {
    setting(id, Hold::Number { low, high }, start.into(), unit)
}

fn node(id: &'static str, inputs: &[&'static str], settings: Vec<Setting>) -> NodeInfo {
    NodeInfo {
        id,
        gives_sound: true,
        inputs: inputs.to_vec(),
        settings,
        ..NodeInfo::default()
    }
}

fn nodes() -> Arc<Nodes> {
    let pitch = || Hold::Whole { low: 0, high: 127 };
    let name = Hold::Text {
        longest: 50,
        lines: false,
    };
    let rows = List {
        id: "rows",
        values: vec![
            setting("name", name, "".into(), ""),
            setting("note", pitch(), 36i64.into(), ""),
        ],
    };
    let all = vec![
        node("in", &["sound"], vec![]),
        node(
            "mute",
            &["sound"],
            vec![setting("mute", Hold::Switch, false.into(), "")],
        ),
        node(
            "level",
            &["sound"],
            vec![
                number("level", [-60.0, 6.0], 0.0, "dB"),
                number("pan", [-100.0, 100.0], 0.0, "%"),
            ],
        ),
        node("out", &["sound"], vec![]),
        NodeInfo {
            holds_nodes: true,
            runs_once: true,
            lists: vec![rows],
            ..node(
                "notes",
                &["out"],
                vec![
                    number("release", [1.0, 20_000.0], 20.0, "ms"),
                    setting("lowest", pitch(), Value::Whole(0), ""),
                    setting("highest", pitch(), Value::Whole(127), ""),
                ],
            )
        },
        // Fast, so sound can move it too.
        node(
            "saw",
            &[],
            vec![Setting {
                fast: true,
                ..number("tune", [-48.0, 48.0], 0.0, "st")
            }],
        ),
        node(
            "filter",
            &["sound"],
            vec![
                setting("kind", Hold::Choice(&["Low", "High"]), "Low".into(), ""),
                number("cutoff", [20.0, 20_000.0], 1000.0, "Hz"),
            ],
        ),
        NodeInfo {
            shows: vec![number("turned_down", [0.0, 24.0], 0.0, "dB")],
            ..node(
                "compressor",
                &["sound", "trigger"],
                vec![number("amount", [0.0, 100.0], 50.0, "%")],
            )
        },
        node(
            "drive",
            &["sound"],
            vec![number("amount", [0.0, 48.0], 6.0, "dB")],
        ),
        // The same unit as the compressor's amount.
        node(
            "squeeze",
            &["sound"],
            vec![number("amount", [0.0, 100.0], 50.0, "%")],
        ),
        NodeInfo {
            late_on_purpose: true,
            ..node(
                "delay",
                &["sound"],
                vec![
                    number("time", [1.0, 500.0], 4.0, "ms"),
                    setting("follow", Hold::Switch, false.into(), ""),
                ],
            )
        },
        NodeInfo {
            delays: 3.0,
            ..node("limiter", &["sound"], vec![])
        },
        node(
            "sampler",
            &[],
            vec![Setting {
                start: None,
                ..setting("recording", Hold::Recording, "".into(), "")
            }],
        ),
        NodeInfo {
            only_sends_on: true,
            runs_once: true,
            ..node(
                "feed",
                &["sound"],
                vec![number("level", [-60.0, 6.0], 0.0, "dB")],
            )
        },
        NodeInfo {
            gives_sound: false,
            runs_once: true,
            knob: Some("value"),
            ..node("macro", &[], vec![number("value", [0.0, 100.0], 0.0, "%")])
        },
    ];
    Arc::new(Nodes::new(all).with_track(TrackNodes {
        arrives: "in",
        mute: "mute",
        level: "level",
        leaves: "out",
    }))
}

/// How many random songs to try, or the first of their dice: the deep level asks for others than the test has itself.
pub fn from_outside(name: &str, usual: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.map_or(usual, |n| n.parse().expect("a number"))
}

/// A song being put together, and then changed by several.
pub struct Made {
    pub stage: Stage,
}

pub fn who(name: &str) -> Who {
    Who::new(name)
}

pub fn by(name: &str) -> By {
    By::new(&who(name), 0, 1)
}

/// In these tests someone's id is also their name.
pub fn name_of(who: &Who) -> String {
    who.to_string()
}

impl Made {
    pub fn new() -> Made {
        Made {
            stage: Stage::new(Song::new(nodes()), 48_000.0),
        }
    }

    pub fn song(&self) -> &Song {
        self.stage.song()
    }

    pub fn edit(&mut self, steps: Vec<Step>, name: &str) -> Asked {
        let asked = self.stage.edit(steps, Ask::person(by(name)));
        asked.unwrap().unwrap()
    }

    pub fn make<const N: usize>(&mut self, kind: Kind, fields: [(&'static str, Value); N]) -> Id {
        let id = self.stage.make_steps(|song| song.new_id(kind));
        self.edit(vec![Step::make(id, fields)], "Robin");
        id
    }

    pub fn track(&mut self, name: &str, order: f64) -> Id {
        let (id, steps) = self.stage.make_steps(|song| song.new_track(name, 1, order));
        self.edit(steps, "Robin");
        id
    }

    pub fn node(&mut self, holder: Id, is: &'static str, name: &str) -> Id {
        self.make(
            Kind::Node,
            [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", name.into()),
                ("on", true.into()),
            ],
        )
    }

    pub fn joined(&mut self, from: Id, to: Id, into: &'static str) -> Id {
        let ends = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", into.into()),
        ];
        self.make(Kind::Cable, ends)
    }

    /// A cable that moves a setting.
    pub fn moved(&mut self, from: Id, to: Id, into: &'static str, by: f64) -> Id {
        self.make(
            Kind::Cable,
            [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
                ("amount", by.into()),
            ],
        )
    }

    pub fn own(&self, track: Id, part: Part) -> Id {
        self.song().records().own_node(track, part).unwrap()
    }

    /// A box with a saw through a filter, out through the track's level.
    pub fn bass(&mut self, track: Id) -> [Id; 3] {
        let voice = self.node(track, "notes", "Voice");
        let saw = self.node(voice, "saw", "Saw");
        let filter = self.node(voice, "filter", "Filter");
        self.joined(saw, filter, "sound");
        self.joined(filter, voice, "out");
        let mute = self.own(track, Part::Mute);
        self.joined(voice, mute, "sound");
        [voice, saw, filter]
    }

    /// On the timeline. All in quarter notes.
    pub fn clip(&mut self, track: Id, name: &str, at: f64, long: f64, round: f64) -> Id {
        self.make(
            Kind::Clip,
            [
                ("in", track.into()),
                ("name", name.into()),
                ("at", quarters(at)),
                ("for", quarters(long)),
                ("loop", quarters(round)),
                ("from", quarters(0.0)),
            ],
        )
    }

    pub fn grid_clip(&mut self, track: Id, name: &str, row: Id) -> Id {
        self.make(
            Kind::Clip,
            [
                ("in", track.into()),
                ("name", name.into()),
                ("row", row.into()),
                ("loop", quarters(4.0)),
                ("from", quarters(0.0)),
            ],
        )
    }

    pub fn note(&mut self, clip: Id, at: f64, pitch: i64) -> Id {
        self.make(
            Kind::Note,
            [
                ("in", clip.into()),
                ("at", quarters(at)),
                ("pitch", pitch.into()),
                ("len", quarters(0.5)),
                ("vel", 96i64.into()),
            ],
        )
    }

    pub fn set(&mut self, id: Id, field: &'static str, to: impl Into<Value>, name: &str) -> u64 {
        self.edit(vec![Step::set(id, field, to)], name).number
    }
}

/// A drum such as dawai comes with, with one row that has its name.
pub fn ready(name: &str) -> song::saving::Sound {
    let text = r#"{"dawai":"sound","version":1,"name":"NAME","sort":"drum","short":"Low","about":"A low hit.","words":["boom"]}
{"id":"n1","kind":"node","in":"t1","is":"notes","name":"NAME","on":true,"set":{"highest":38,"lowest":38}}
{"id":"i1","kind":"entry","in":"n1","list":"rows","order":1.0,"set":{"name":"NAME","note":38}}
{"id":"n2","kind":"node","in":"n1","is":"saw","name":"Skin","on":true}
{"id":"n3","kind":"node","in":"n1","is":"filter","name":"Low","on":true}
{"id":"w1","kind":"cable","from":"n2","to":"n3","into":"sound"}
{"id":"w2","kind":"cable","from":"n3","to":"n1","into":"out"}
{"id":"w3","kind":"cable","from":"n1","to":"t1"}
"#;
    let text = text.replace("NAME", name);
    song::saving::Sound::read(&name.to_lowercase(), &text, &nodes()).unwrap()
}

/// Two tracks: a bass with a macro on its filter, and pads that send to a reverb.
pub struct Small {
    pub made: Made,
    pub bass: Id,
    pub voice: Id,
    pub filter: Id,
    pub energy: Id,
    pub answer: Id,
    pub idea: Id,
    pub row: Id,
}

pub fn small() -> Small {
    let mut made = Made::new();
    made.set(Id::SONG, "name", "Night Bus", "Robin");
    let bass = made.track("Bass", 1.0);
    let [voice, _, filter] = made.bass(bass);
    let energy = made.node(Id::SONG, "macro", "Energy");
    made.moved(energy, filter, "cutoff", 12.0);
    let pads = made.track("Pads", 2.0);
    let [pad_voice, ..] = made.bass(pads);
    let reverb = made.track("Reverb", 3.0);
    let send = made.node(pads, "feed", "Reverb");
    made.joined(pad_voice, send, "sound");
    let ends = [("from", Value::Id(send)), ("to", reverb.into())];
    made.make(Kind::Cable, ends);
    made.set(send, "set.level", -12.0, "Robin");
    let row = made.make(Kind::Row, [("name", "Row 1".into()), ("order", 1.0.into())]);
    let answer = made.clip(bass, "Answer", 0.0, 32.0, 16.0);
    for (at, pitch) in [(0.0, 36), (2.5, 44), (9.0, 43)] {
        made.note(answer, at, pitch);
    }
    let idea = made.grid_clip(bass, "Idea", row);
    made.note(idea, 0.0, 36);
    made.make(
        Kind::Section,
        [("name", "Verse".into()), ("at", quarters(16.0))],
    );
    Small {
        made,
        bass,
        voice,
        filter,
        energy,
        answer,
        idea,
        row,
    }
}
