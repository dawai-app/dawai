//! Agents that try anything: edits of several steps, right, wrong and half wrong, and undos, on one song. Whatever they
//! send, the song goes on, and a refusal changes nothing.
use crate::names::Names;
use crate::test_song::{Small, by, from_outside, small, who};
use crate::{Call, Dawai, Playback, Refusal, Seen, Someone, Tries, edit, look, undo, words};
use serde_json::{Map, Value, json};
use song::random::Dice;
use song::{Hold, Id, Kind, Records, Song, Step, Who};
use stage::{Ask, Asked, Refused, Stage};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

const AGENTS: [&str; 3] = ["Fern", "Moss", "Juniper"];

struct Pretend {
    song: Small,
    seen: HashMap<Who, Seen>,
    tries: HashMap<Who, Tries>,
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.stage().is_playing(),
            at: self.stage().now().song,
        }
    }

    fn people(&self) -> Vec<Someone> {
        vec![]
    }

    fn joins(&mut self, _: &Who, _: &str) {}

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.song.made.stage.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.song.made.stage.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.song.made.stage.undo(number, ask)
    }

    fn is_loaded(&self, _: song::Id) -> bool {
        true
    }

    fn recording(&self, _: &str) -> Result<crate::Recording, crate::NotHere> {
        Err(crate::NotHere::Missing)
    }

    fn works(&mut self, _: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        Err("nothing slow is done here".into())
    }

    fn render(
        &mut self,
        _: song::Records,
        _: crate::ToHear,
        _: crate::Listens,
    ) -> Result<(), String> {
        Err("nothing is rendered here".into())
    }

    fn take_seen(&mut self, who: &Who) -> Option<Seen> {
        self.seen.remove(who)
    }

    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }

    fn take_tries(&mut self, who: &Who) -> Tries {
        self.tries.remove(who).unwrap_or_default()
    }

    fn keep_tries(&mut self, who: &Who, tries: Tries) {
        self.tries.insert(who.clone(), tries);
    }
}

/// Who writes the edits. Someone careful still gets some wrong, because of what the song is like.
struct Hand {
    dice: Dice,
    is_careful: bool,
}

type Tool = fn(&mut Call) -> Result<String, Refusal>;

impl Pretend {
    fn call(&mut self, name: &str, tool: &'static str, fields: &Value) -> Result<String, String> {
        let mut fields: Map<String, Value> = fields.as_object().unwrap().clone();
        let run: Tool = match tool {
            "look" => look::look,
            "edit" => edit::edit,
            _ => undo::undo,
        };
        fields.insert("me".into(), name.into());
        words::check(tool, &mut fields).map_err(|no| no.to_string())?;
        fields.remove("me");
        let mut call = Call {
            by: &who(name),
            name,
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        run(&mut call).map_err(|no| no.to_string())
    }
}

/// The same call in one of the agent's private tries, or one that applies, drops or takes back part of one.
fn privately(dice: &mut Dice, tool: &'static str, mut fields: Value) -> (&'static str, Value) {
    let name = dice.pick(["a", "b"]).unwrap();
    match (tool, dice.whole(1, 8)) {
        ("look", _) => (tool, fields),
        ("undo", _) => (tool, json!({"try": name})),
        (_, 1 | 2) => (tool, json!({"apply": name})),
        (_, 3) => (tool, json!({"drop": name})),
        _ => {
            fields["try"] = name.into();
            (tool, fields)
        }
    }
}

/// Mostly one that's right, and otherwise one that nobody should write.
fn text(hand: &mut Hand, right: &[&str], wrong: &[&str]) -> String {
    let is_wrong = !hand.is_careful && hand.dice.one_in(3);
    let from = if is_wrong { wrong } else { right };
    hand.dice.pick(from.iter().copied()).unwrap().into()
}

fn place(hand: &mut Hand) -> String {
    let wrong = [
        "0|1",
        "-1|1",
        "1|0",
        "1|9",
        "bar 3",
        "",
        "|",
        "1|1|1",
        "99999999999|1",
        "9000000000|1",
        "1|1e300",
        "NaN|1",
    ];
    text(
        hand,
        &[
            "1|1", "2|1", "5|1", "9|1", "17|3.5", "33|1", "64|4.75", "200|1",
        ],
        &wrong,
    )
}

fn length(hand: &mut Hand) -> String {
    let wrong = [
        "0 bars",
        "-2 bars",
        "9000000000000 bars",
        "1e300 beats",
        "bars",
        "4",
        "",
        "0.0001 beats",
        "NaN bars",
    ];
    text(
        hand,
        &[
            "1 bar",
            "2 bars",
            "4 bars",
            "16 bars",
            "3 beats",
            "0.5 beats",
        ],
        &wrong,
    )
}

fn notes(hand: &mut Hand) -> String {
    let count = hand.dice.whole(0, 5);
    let line = |_| {
        text(
            hand,
            &[
                "1|1 C2 .5",
                "1|2.5 Eb2 .25 v90",
                "2|1 A1 1 v127",
                "3|4 G#3 2",
                "1|1.333 C5 .5",
                "4|1 C4 1 v1",
            ],
            &[
                "1|1 C2",
                "1|1 C2 0",
                "1|1 C2 -1",
                "1|1 C99 1",
                "1|1 H2 1",
                "9000000|1 C2 1",
                "1|1 C2 1e300",
                "1|1 C2 1 v900",
                "0|1 C2 1",
                "é",
                "1|1-2|1/4 C2 1",
                "\u{0}",
                "2|9 C2 1",
            ],
        )
    };
    let mut lines: Vec<String> = (0..count).map(line).collect();
    if hand.is_careful {
        // One note twice is a mistake.
        lines.sort();
        lines.dedup();
    }
    lines.join("\n")
}

/// Something in the song, by its name or its id, or something that isn't there.
fn thing(hand: &mut Hand, records: &Records, kinds: &[Kind]) -> String {
    if !hand.is_careful && hand.dice.one_in(12) {
        return text(
            hand,
            &["bass/nothing", "n99999", "c1", "bass@77"],
            &["", "/", "@", "bass@", "a/b/c/d", ".", "é.é"],
        );
    }
    let all = records.iter().map(|(id, _)| id);
    let id = hand.dice.pick(all.filter(|id| kinds.contains(&id.kind())));
    let id = id.unwrap_or(Id::SONG);
    if hand.dice.one_in(3) {
        return id.to_string();
    }
    Names::new(records).name(id)
}

fn setting(hand: &mut Hand, records: &Records) -> (String, Value) {
    use Kind::{Clip, Node, Section, Signature, Tempo, Track};
    let one = match hand.is_careful {
        true => hand.dice.pick([1, 2, 7, 8, 8, 8]).unwrap(),
        false => hand.dice.whole(1, 12),
    };
    let level = |hand: &mut Hand| {
        text(
            hand,
            &["-6 dB", "-3", "0 dB"],
            &["99 dB", "1e999", "", "loud"],
        )
    };
    match one {
        1 => (
            "song.signature".into(),
            text(
                hand,
                &["7/8", "3/4", "4/4"],
                &["4/3", "0/4", "4/0", "-1/4", "/", "4", "99999999999/4"],
            )
            .into(),
        ),
        2 => (
            "song.tempo".into(),
            text(hand, &["120", "90.5", "174"], &["0", "-5", "1e30", "fast"]).into(),
        ),
        3 | 4 => {
            let what = thing(hand, records, &[Tempo, Signature, Section]);
            (what + ".at", place(hand).into())
        }
        5 => {
            let what = thing(hand, records, &[Signature, Clip]);
            (
                what + ".signature",
                text(hand, &["7/8", "5/4"], &["4/3", "0/4", ""]).into(),
            )
        }
        6 => (thing(hand, records, &[Clip]) + ".at", place(hand).into()),
        7 => {
            let part = hand.dice.pick([".for", ".loop", ".from"]).unwrap();
            (thing(hand, records, &[Clip]) + part, length(hand).into())
        }
        8 => (
            thing(hand, records, &[Track]) + ".level",
            level(hand).into(),
        ),
        9 => {
            let part = hand
                .dice
                .pick([
                    ".cutoff", ".kind", ".release", ".value", ".level", ".rows", ".nothing",
                ])
                .unwrap();
            (thing(hand, records, &[Node]) + part, level(hand).into())
        }
        10 => {
            let name = text(
                hand,
                &["Deep", "Answer", "Bass"],
                &["", "a/b", "song", "n12", "a\nb"],
            );
            (
                thing(hand, records, &[Track, Node, Clip, Section]) + ".name",
                name.into(),
            )
        }
        11 => {
            let odd = [
                json!(null),
                json!(true),
                json!([]),
                json!({}),
                json!(1e308),
                json!(-3),
                json!(u64::MAX),
                json!([{"name": 1}]),
            ];
            let part = hand
                .dice
                .pick([
                    ".level",
                    ".at",
                    ".for",
                    ".signature",
                    ".name",
                    ".on",
                    ".cutoff",
                    ".rows",
                ])
                .unwrap();
            (
                thing(hand, records, &[Track, Node, Clip, Tempo]) + part,
                hand.dice.pick(odd).unwrap(),
            )
        }
        _ => (
            thing(hand, records, &[Track, Node, Clip]),
            level(hand).into(),
        ),
    }
}

/// Cuts a sample, or plays one of its slices.
fn slicing(hand: &mut Hand, records: &Records) -> Value {
    let sample = thing(hand, records, &[Kind::Sample]);
    let samplers = records.of(Kind::Node).filter(|(_, node)| {
        let is = node.get("is").and_then(|is| is.text());
        is == Some("sampler")
    });
    let sampler = hand.dice.pick(samplers.map(|(id, _)| id));
    if let Some(sampler) = sampler.filter(|_| hand.dice.one_in(2)) {
        let slice = format!("{sample}/{}", hand.dice.whole(1, 9));
        return json!({"set": {format!("{sampler}.recording"): slice}});
    }
    let right = [
        json!("4 equal"),
        json!("8 equal"),
        json!([0, 0.25, 0.5]),
        json!([0.333]),
        json!([]),
    ];
    let wrong = [
        json!("0 equal"),
        json!("-1 equal"),
        json!("99999999999999999999 equal"),
        json!("equal"),
        json!([1e308]),
        json!([-0.0, 1e-300]),
        json!([null]),
        json!({}),
    ];
    let is_wrong = !hand.is_careful && hand.dice.one_in(3);
    let to = match is_wrong {
        true => hand.dice.pick(wrong),
        false => hand.dice.pick(right),
    };
    json!({"set": {sample + ".slices": to.unwrap()}})
}

/// Makes a new clip one in the grid, or now and then something in between.
fn in_the_grid(hand: &mut Hand, records: &Records, step: &mut Value) {
    step["row"] = match hand.dice.one_in(3) {
        true => thing(hand, records, &[Kind::Row]).into(),
        false => true.into(),
    };
    if hand.dice.one_in(3) {
        let signature = text(hand, &["7/8", "3/4", "4/4"], &["7/5", "0/4", "/", ""]);
        step["signature"] = signature.into();
    }
    if hand.is_careful || !hand.dice.one_in(6) {
        let step = step.as_object_mut().expect("it's one");
        step.remove("at");
        step.remove("for");
    }
}

/// A clip, some bars or a track again, or bars cleared. Now and then with a field that it has no use for.
fn copying(hand: &mut Hand, records: &Records) -> Value {
    let bars = text(hand, &["1", "1-2", "3-8"], &["0", "2-1", "x", ""]);
    let tracks = match hand.dice.one_in(3) {
        true => json!(true),
        false => json!([thing(hand, records, &[Kind::Track])]),
    };
    let mut step = match hand.dice.whole(1, 4) {
        1 => json!({"copy": thing(hand, records, &[Kind::Clip]), "at": place(hand)}),
        2 => json!({"copy": tracks, "bars": bars, "at": place(hand)}),
        3 => json!({"copy": thing(hand, records, &[Kind::Track])}),
        _ => return json!({"clear": tracks, "bars": bars}),
    };
    if step.get("at").is_some() && hand.dice.one_in(2) {
        step["over"] = json!(true);
    }
    if step.get("bars").is_none() && hand.dice.one_in(8) {
        step["row"] = json!(true);
    }
    step
}

fn step(hand: &mut Hand, records: &Records) -> Value {
    if hand.dice.one_in(20) {
        return json!({"add": "row"});
    }
    if hand.dice.one_in(10) {
        return copying(hand, records);
    }
    if hand.dice.one_in(10) {
        return slicing(hand, records);
    }
    let all = [Kind::Clip, Kind::Track, Kind::Node, Kind::Note, Kind::Row];
    let one = hand.dice.whole(1, if hand.is_careful { 8 } else { 12 });
    match one {
        1..=6 => {
            let count = hand.dice.whole(1, 2);
            let values: Map<String, Value> = (0..count).map(|_| setting(hand, records)).collect();
            json!({"set": values})
        }
        7 | 8 => {
            let how = hand.dice.pick(["are", "also", "without"]).unwrap();
            let mut step = json!({"notes": thing(hand, records, &all[..1]), how: notes(hand)});
            if hand.dice.one_in(3) {
                step["bars"] = text(
                    hand,
                    &["1", "1-2", "3-4"],
                    &["0", "2-1", "-", "1-99999999999", ""],
                )
                .into();
            }
            step
        }
        9 | 10 => {
            let mut step = json!({"add": "clip", "to": thing(hand, records, &all[1..2]), "at": place(hand), "notes": notes(hand)});
            for part in ["loop", "for"] {
                if !hand.dice.one_in(4) {
                    step[part] = length(hand).into();
                }
            }
            if hand.dice.one_in(3) {
                in_the_grid(hand, records, &mut step);
            }
            step
        }
        11 => json!({"remove": thing(hand, records, &all)}),
        _ => hand
            .dice
            .pick([
                json!({}),
                json!({"set": {}}),
                json!({"set": 1}),
                json!({"add": 1}),
                json!({"notes": null}),
                json!({"connect": "a"}),
                json!({"remove": ["a"]}),
            ])
            .unwrap(),
    }
}

/// A note tool on a clip, sometimes one that's made just before it.
fn shaping(hand: &mut Hand, records: &Records) -> Vec<Value> {
    let mut steps = vec![];
    let clip = if hand.dice.one_in(4) {
        let tracks = records.of(Kind::Track).map(|(id, _)| id);
        let track = hand.dice.pick(tracks.filter(|id| *id != Id::MAIN));
        let track = Names::new(records).name(track.unwrap_or(Id::MAIN));
        let name = format!("Shaped {}", hand.dice.whole(1, 400));
        steps.push(
            json!({"add": "clip", "to": track, "name": name, "at": place(hand),
            "for": length(hand), "notes": notes(hand), "over": true}),
        );
        format!("{track}/{name}")
    } else {
        thing(hand, records, &[Kind::Clip])
    };
    let tool = hand.dice.pick(stage::note_tools()).unwrap();
    let called = text(hand, &[&tool.called()], &["", "strum"]);
    let mut step = json!({"shape": clip, "with": called});
    if hand.dice.one_in(3) {
        let wrong = ["0", "3-1", "", "x", "99999999999"];
        step["bars"] = text(hand, &["1", "2-3", "1-8"], &wrong).into();
    }
    for setting in &tool.settings {
        if hand.dice.one_in(2) {
            continue;
        }
        let value = set_to(hand, setting.holds);
        if tool.amount == Some(setting.id) && hand.dice.one_in(2) {
            step["amount"] = value;
        } else {
            step["set"][setting.id] = value;
        }
    }
    steps.push(step);
    steps
}

/// What a setting of a note tool can hold, or now and then what none should be sent.
fn set_to(hand: &mut Hand, holds: Hold) -> Value {
    if !hand.is_careful && hand.dice.one_in(3) {
        let wrong = [
            json!(null),
            json!(""),
            json!("loud"),
            json!("1/12"),
            json!(-1),
            json!(9_999_999_999_i64),
            json!(1e300),
            json!([1]),
        ];
        return hand.dice.pick(wrong).unwrap();
    }
    match holds {
        Hold::Whole { low, high } => hand.dice.whole(low, high).into(),
        Hold::Number { low, high } => hand.dice.pick([low, high]).unwrap().into(),
        Hold::Choice(all) => (*hand.dice.pick(all).unwrap()).into(),
        _ => hand.dice.one_in(2).into(),
    }
}

/// New tracks and nodes, how they're connected, and taking them away. A new track and what sounds on it are one edit.
fn building(hand: &mut Hand, records: &Records) -> Vec<Value> {
    use Kind::{Node, Track};
    let nodes = |kind: &str| -> Vec<Id> {
        let all = records.of(Node);
        let all = all.filter(|(_, node)| node.get("is").and_then(song::Value::text) == Some(kind));
        all.map(|(id, _)| id).collect()
    };
    let number = hand.dice.whole(1, 400);
    if hand.dice.one_in(8) {
        return shaping(hand, records);
    }
    if hand.dice.one_in(8) {
        let clip = records.of(Kind::Clip).map(|(id, _)| id);
        let clip = hand.dice.pick(clip);
        // Mostly something that can have one, and then often on the clip's own track.
        let own = nodes("level")
            .into_iter()
            .chain(nodes("macro"))
            .chain(nodes("filter"));
        let node = hand.dice.pick(own).map_or("n1".into(), |id| id.to_string());
        let info = node
            .parse()
            .ok()
            .and_then(|id| crate::about::info(records, id));
        let can = info
            .into_iter()
            .flat_map(|info| &info.settings)
            .map(|setting| setting.id);
        let part = hand.dice.pick(can).unwrap_or("kind");
        let points = (0..hand.dice.whole(0, 5)).map(|_| {
            let (at, value) = (
                place(hand),
                hand.dice
                    .pick(["30 %", "0", "200 Hz", "-6 dB", "on"])
                    .unwrap(),
            );
            let then = text(hand, &["", "line", "hold"], &["on", "hold hold"]);
            format!("{at} {value} {then}")
        });
        let points: Vec<String> = points.collect();
        let mut step = json!({"curve": format!("{node}.{part}"), "are": points.join("\n")});
        if let Some(clip) = clip.filter(|_| hand.dice.one_in(2)) {
            step["in"] = clip.to_string().into();
        }
        return vec![step];
    }
    if hand.dice.one_in(8) {
        let kinds: &[Kind] = if hand.dice.one_in(3) {
            &[Track]
        } else {
            &[Node]
        };
        let is = text(
            hand,
            &[
                "filter",
                "compressor",
                "saw",
                "sampler",
                "envelope",
                "notes",
            ],
            &["", "level", "macro", "feed"],
        );
        let mut step = json!({"swap": thing(hand, records, kinds), "is": is});
        if step["is"] == "notes" {
            step["inside"] = json!([{"is": "saw"}]);
        }
        return vec![step];
    }
    if hand.dice.one_in(12) {
        let name = text(hand, &["Bite", "Energy"], &["", "main", "Bass", "a.b"]);
        let mut steps = vec![json!({"add": "macro", "name": format!("{name} {number}")})];
        if let Some(filter) = hand.dice.pick(nodes("filter")) {
            let knob = format!("{name} {number}");
            steps.push(json!({"connect": knob, "to": format!("{filter}.cutoff"), "by": "+9 st"}));
            if number % 2 == 0 {
                steps.push(json!({"connect": knob, "to": "song.tempo", "by": "-20 bpm"}));
            }
            steps.push(json!({"set": {knob: "40 %"}}));
        }
        return steps;
    }
    match hand.dice.whole(1, 10) {
        1 => {
            let name = text(
                hand,
                &["Lead", "Kit", "Dub"],
                &["", "main", "a/b", "Bass", "é"],
            );
            let name = format!("{name} {number}");
            let mut steps = vec![
                json!({"add": "track", "name": name}),
                json!({"add": "node", "is": "notes", "to": name.to_lowercase(), "inside": [{"is": "saw"}, {"is": "filter"}]}),
            ];
            if hand.dice.one_in(3) {
                steps.push(json!({"connect": thing(hand, records, &[Track]), "to": name.to_lowercase(), "by": "-9 dB"}));
            }
            if !hand.is_careful && hand.dice.one_in(3) {
                // Then nothing may come out of it.
                steps.remove(1);
            }
            steps
        }
        2..=5 => {
            let is = text(
                hand,
                &["filter", "compressor", "saw", "notes", "sampler"],
                &[
                    "feed", "macro", "in", "out", "level", "mute", "", "piano", "track",
                ],
            );
            let to = match hand.dice.pick(nodes("notes")) {
                Some(voice) if hand.dice.one_in(3) => voice.to_string(),
                _ => thing(hand, records, &[Track]),
            };
            let mut step = json!({"add": "node", "is": is, "to": to});
            if hand.dice.one_in(2) {
                step["name"] = format!("Part {number}").into();
            }
            if hand.dice.one_in(3) {
                step["after"] = match hand.dice.pick(["in", "level", ""]).unwrap() {
                    "" => thing(hand, records, &[Node]),
                    own => own.into(),
                }
                .into();
            }
            if hand.dice.one_in(3) {
                let setting = hand
                    .dice
                    .pick(["cutoff", "tune", "amount", "release", "on"])
                    .unwrap();
                step["set"] = json!({setting: 30});
            }
            if is == "notes" || hand.dice.one_in(8) {
                step["inside"] = hand
                    .dice
                    .pick([
                        json!([{"is": "saw"}]),
                        json!([{"is": "saw"}, {"is": "saw", "name": "Low"}, {"is": "filter"}]),
                        json!([{"is": "filter"}, {"is": "sampler"}]),
                        json!([{"is": "notes"}]),
                        json!([]),
                        json!({}),
                    ])
                    .unwrap();
            }
            vec![step]
        }
        6 | 7 => {
            let macros = nodes("macro");
            let filters = nodes("filter");
            let compressors = nodes("compressor");
            let (from, to, by) = match hand.dice.whole(1, 5) {
                1 | 2 => {
                    let track = |hand: &mut Hand| thing(hand, records, &[Track]);
                    (track(hand), track(hand), "-12 dB")
                }
                3 if !macros.is_empty() && !filters.is_empty() => {
                    let from = hand.dice.pick(macros).unwrap().to_string();
                    let to = hand.dice.pick(filters).unwrap();
                    (from, format!("{to}.cutoff"), "+9 st")
                }
                4 if !compressors.is_empty() => {
                    let to = hand.dice.pick(compressors).unwrap();
                    (
                        thing(hand, records, &[Track, Node]),
                        format!("{to}.trigger"),
                        "",
                    )
                }
                _ => {
                    let node = |hand: &mut Hand| thing(hand, records, &[Node]);
                    (node(hand), node(hand), "")
                }
            };
            let mut step = json!({"connect": from, "to": to});
            if !by.is_empty() && !hand.dice.one_in(4) {
                step["by"] = text(hand, &[by], &["", "loud", "1e999", "x2", "+20 %", "-0"]).into();
            }
            if hand.dice.one_in(5) {
                step["tap"] = text(hand, &["before", "after"], &["raw", "", "in"]).into();
            }
            vec![step]
        }
        8 | 9 => {
            // Mostly two that are connected, or it would nearly always be refused.
            let cable = hand
                .dice
                .pick(records.of(Kind::Cable))
                .map(|(_, cable)| cable);
            let end = |field| cable?.get(field)?.id();
            let (from, to) = match (end("from"), end("to")) {
                (Some(from), Some(to)) if !hand.dice.one_in(4) => {
                    (from.to_string(), to.to_string())
                }
                _ => (
                    thing(hand, records, &[Track, Node]),
                    thing(hand, records, &[Track, Node]),
                ),
            };
            vec![json!({"disconnect": from, "from": to})]
        }
        _ => {
            let kinds: &[Kind] = if hand.dice.one_in(4) {
                &[Track]
            } else {
                &[Node]
            };
            vec![json!({"remove": thing(hand, records, kinds)})]
        }
    }
}

/// How many edits of several steps went in, and how many were refused.
fn try_all(seed: u64, calls: usize, in_private: bool) -> (usize, usize) {
    // Dice of its own, so that the songs without it stay what they were.
    let mut own = Dice::new(!seed);
    let newest = |dawai: &Pretend| {
        let song = dawai.stage().song();
        song.since(0).next_back().map(|change| change.number)
    };
    let mut dice = Dice::new(seed);
    let mut dawai = Pretend {
        song: small(),
        seen: HashMap::new(),
        tries: HashMap::new(),
    };
    let sample = [
        ("name", "break".into()),
        ("file", "a.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 48_001i64.into()),
        ("channels", 2i64.into()),
    ];
    dawai.song.made.make(Kind::Sample, sample);
    let bass = dawai.song.bass;
    dawai.song.made.node(bass, "sampler", "Hit");
    for name in AGENTS {
        dawai.call(name, "look", &json!({})).unwrap();
    }
    if dice.one_in(2) {
        dawai.song.made.stage.play();
    }
    let (mut went, mut refused) = (0, 0);
    for n in 0..calls {
        let before = dawai.stage().song().records().clone();
        let name = dice.pick(AGENTS).unwrap();
        let (tool, fields) = match dice.whole(1, 8) {
            1 if dice.one_in(2) => ("look", json!({})),
            1 => {
                // Whatever shape the edits have left it in.
                let all = before.iter().map(|(id, _)| id);
                let all =
                    all.filter(|id| [Kind::Track, Kind::Node, Kind::Clip].contains(&id.kind()));
                let id = dice.pick(all).unwrap_or(Id::SONG);
                ("look", json!({"at": [id.to_string()]}))
            }
            2 => ("undo", json!({})),
            3 => ("undo", json!({"change": dice.whole(-1, 60 + 2 * n as i64)})),
            _ => {
                let count = dice.whole(1, 5);
                let is_careful = dice.one_in(2);
                if is_careful {
                    // Or most would be refused because of what others did meanwhile.
                    dawai.call(name, "look", &json!({})).unwrap();
                }
                let mut hand = Hand { dice, is_careful };
                // Each is made for the song as it is now, so a later one can be wrong because of an earlier one.
                let mut steps: Vec<Value> = vec![];
                for _ in 0..count {
                    match hand.dice.one_in(3) {
                        true => steps.extend(building(&mut hand, &before)),
                        false => steps.push(step(&mut hand, &before)),
                    }
                }
                dice = hand.dice;
                ("edit", json!({"steps": steps}))
            }
        };
        let (tool, fields) = match in_private && !own.one_in(3) {
            true => privately(&mut own, tool, fields),
            false => (tool, fields),
        };
        let is_private = fields.get("try").is_some();
        let which = format!("seed {seed}, call {n}: {name}: {tool} {fields}");
        let was = newest(&dawai);
        // A fault here would take the song away from everyone.
        let said = catch_unwind(AssertUnwindSafe(|| dawai.call(name, tool, &fields)));
        let said = said.unwrap_or_else(|_| panic!("{which}"));
        let is_several = fields["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() > 1);
        match &said {
            Ok(_) => went += usize::from(is_several),
            Err(_) => {
                refused += usize::from(is_several);
                assert!(before == *dawai.stage().song().records(), "{which}");
            }
        }
        if tool == "edit" && said.is_ok() && newest(&dawai) != was && dice.one_in(4) {
            // However many steps it had, one undo takes back all of it.
            let undone = dawai.call(name, "undo", &json!({"change": newest(&dawai)}));
            assert!(undone.is_ok(), "{which}: {undone:?}");
            assert!(before == *dawai.stage().song().records(), "{which}");
        }
        if is_private {
            assert!(before == *dawai.stage().song().records(), "{which}");
            assert_eq!(newest(&dawai), was, "{which}");
        }
        let text = said.unwrap_or_else(|no| no);
        assert!(
            text.chars().count() < 8_000 && !text.is_empty(),
            "{which}\n{text}"
        );
        // Somebody else goes on working, and the song with it.
        if dice.one_in(6) {
            let steps = dawai
                .song
                .made
                .stage
                .make_steps(|song| song::random::allowed(song, &mut dice));
            let _ = dawai.song.made.stage.edit(steps, Ask::person(by("Robin")));
        }
    }
    (went, refused)
}

/// checks/deep/agents-random-songs asks for more. The last "this song" line of a failure says how to try that song alone.
fn try_songs(usual: u64, calls: usize, in_private: bool) {
    let (mut went, mut refused) = (0, 0);
    let first = from_outside("AGENTS_SEED", 0);
    let songs = from_outside("AGENTS_SONGS", usual);
    for seed in first..first + songs {
        println!("this song: AGENTS_SEED={seed} AGENTS_SONGS=1");
        let (some, others) = try_all(seed, calls, in_private);
        went += some;
        refused += others;
    }
    // Or it would only try one of the two.
    let all = went + refused;
    assert!(
        songs == 1 || went * 10 > all && refused * 5 > all,
        "{went} went in, and {refused} were refused"
    );
}

#[test]
fn whatever_agents_send_the_song_goes_on() {
    try_songs(6, 60, false);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn whatever_agents_send_the_song_goes_on_in_full() {
    try_songs(40, 120, false);
}

#[test]
fn whatever_agents_put_in_a_private_try_the_song_goes_on() {
    try_songs(6, 60, true);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn whatever_agents_put_in_a_private_try_the_song_goes_on_in_full() {
    try_songs(40, 120, true);
}
