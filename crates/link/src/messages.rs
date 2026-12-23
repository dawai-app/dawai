//! What dawai says, one function for each message. Records and changes are written by the song, which has the one writer
//! for them.
use crate::steps::{MadeUp, Wrong};
use crate::{Playback, VERSION};
use kit::describe::{self, Def, Gives, Input, Moves, Unit};
use serde_json::{Value as Json, json};
use song::saving::text::{put_change, put_record};
use song::{Change, Hold, Id, Nodes, Refusal, Song, Value, Why, name_of_setting};
use stage::{Refused, Waiting};
use time::Ticks;

/// Someone who works on the song. `id` is permanent, and is who a change is by.
#[derive(Clone, Debug, PartialEq)]
pub struct Someone {
    pub id: String,
    pub name: String,
    pub is_person: bool,
}

pub fn no(other_version: bool) -> Vec<u8> {
    let (wrong, fix) = if other_version {
        (
            "This window is from another version of dawai",
            "Quit dawai and open it again",
        )
    } else {
        (
            "That isn't the secret of the dawai that's running",
            "Look in running.json for the one it has now",
        )
    };
    text(&json!({"is": "no", "version": VERSION, "wrong": wrong, "fix": fix}))
}

/// `until`: the last request that got here, for a window that was connected before.
pub fn hello(run: &str, window: &str, you: &str, takes: &[&str], until: Option<u64>) -> Vec<u8> {
    let mut hello = json!({
        "is": "hello",
        "version": VERSION,
        "run": run,
        "window": window,
        "you": you,
        "takes": takes,
    });
    if let Some(until) = until {
        hello["back"] = json!({ "until": until });
    }
    text(&hello)
}

pub fn stopping() -> Vec<u8> {
    text(&json!({"is": "stopping"}))
}

pub fn fault(wrong: &str, fix: &str) -> Vec<u8> {
    text(&json!({"is": "fault", "wrong": wrong, "fix": fix}))
}

/// All of it but the answers, which are different for each window: see [`whole_ends`].
pub fn whole(number: u64, song: &Song, now: &Now) -> Vec<u8> {
    let records = song.records();
    let mut out = format!(r#"{{"is":"whole","number":{number},"song":["#).into_bytes();
    let mut between = "";
    for (id, record) in records.iter() {
        out.extend(between.as_bytes());
        put_record(&mut out, id, record);
        between = ",";
    }
    out.push(b']');
    for (name, what) in [
        ("people", &now.people),
        ("waiting", &now.waiting),
        ("playback", &now.playback),
        ("saving", &now.saving),
        ("next", &now.next),
    ] {
        out.extend(format!(",\"{name}\":").as_bytes());
        put(&mut out, what);
    }
    out.extend(b",\"answers\":[");
    out
}

pub fn whole_ends<'a>(answers: impl Iterator<Item = &'a Answer>) -> Vec<u8> {
    let answers: Vec<_> = answers.map(|answer| answer.by_itself.to_string()).collect();
    format!("{}]}}", answers.join(",")).into_bytes()
}

/// A change, without its end. `after` is the change before it.
pub fn change(after: u64, change: &Change) -> Vec<u8> {
    let mut out = br#"{"is":"change","change":"#.to_vec();
    put_change(&mut out, after, change);
    out
}

pub fn change_ends(answer: Option<&Answer>) -> Vec<u8> {
    let Some(answer) = answer else {
        return b"}".to_vec();
    };
    let mut own = json!({ "ask": answer.ask });
    if let Some(ids) = answer.by_itself.get("ids") {
        own["ids"] = ids.clone();
    }
    format!(",\"answer\":{own}}}").into_bytes()
}

/// What can be different after anything that's done. Each is sent whole when it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub people: Json,
    pub waiting: Json,
    pub playback: Json,
    pub saving: Json,
    pub next: Json,
}

impl Now {
    /// A message for each thing that's different from before.
    pub fn since(&self, before: &Now) -> Vec<Vec<u8>> {
        let all = [
            ("people", &self.people, &before.people),
            ("waiting", &self.waiting, &before.waiting),
            ("playback", &self.playback, &before.playback),
            ("saving", &self.saving, &before.saving),
            ("next", &self.next, &before.next),
        ];
        let new = all.into_iter().filter(|(_, now, before)| now != before);
        new.map(|(name, now, _)| text(&json!({"is": name, name: now})))
            .collect()
    }
}

pub fn people(all: &[Someone]) -> Json {
    let each = all
        .iter()
        .map(|one| json!({"id": one.id, "name": one.name, "person": one.is_person}));
    each.collect()
}

pub fn waiting(all: &[Waiting]) -> Json {
    let each = all.iter().map(|one| {
        let mut line = json!({
            "number": one.number,
            "who": one.who.id(),
            "title": one.title,
            "tracks": ids(&one.tracks),
            "cue": one.is_cue,
            "asked": one.asked.to_string(),
            "held": one.held,
            "needs": one.needs,
            "loading": one.loading.iter().map(|file| &**file).collect::<Vec<_>>(),
        });
        if let Some(at) = one.lands {
            line["lands"] = place(at.song, at.running);
        }
        line
    });
    each.collect()
}

pub fn playback(now: &Playback) -> Json {
    json!({
        "playing": now.is_playing,
        "turn": now.turn,
        "place": place(now.at, now.running),
        "unheard": now.unheard,
    })
}

/// Nothing saves the song yet (#60).
pub fn saving() -> Json {
    json!({"saving": "never"})
}

pub fn next((undo, redo): (Option<u64>, Option<u64>)) -> Json {
    let mut next = json!({});
    for (name, number) in [("undo", undo), ("redo", redo)] {
        if let Some(number) = number {
            next[name] = number.into();
        }
    }
    next
}

/// In quarter notes.
fn place(at: Ticks, running: Ticks) -> Json {
    json!({"at": at.quarters(), "running": running.quarters()})
}

fn ids(all: &[Id]) -> Json {
    all.iter().map(Id::to_string).collect()
}

/// What became of a request.
#[derive(Clone, Debug)]
pub struct Answer {
    pub ask: u64,
    /// The change it made, if it made one. The answer goes inside that.
    pub number: Option<u64>,
    /// The message, for when it doesn't.
    pub by_itself: Json,
}

impl Answer {
    pub fn done(ask: u64, number: Option<u64>, new: &MadeUp) -> Answer {
        let mut by_itself = json!({"is": "answer", "ask": ask});
        if let Some(number) = number {
            by_itself["number"] = number.into();
            if !new.is_empty() {
                let ids = new.iter().map(|(name, id)| (name.clone(), id.to_string()));
                by_itself["ids"] = ids.collect();
            }
        }
        Answer {
            ask,
            number,
            by_itself,
        }
    }

    fn no(ask: u64, by_itself: Json) -> Answer {
        Answer {
            ask,
            number: None,
            by_itself,
        }
    }

    pub fn refused(ask: u64, why: &Refused, new: &MadeUp) -> Answer {
        let refusal = match why {
            Refused::Song(refusal) => refusal_in_full(ask, refusal, new),
            Refused::Stage { wrong, fix } => plain(ask, wrong, Some(fix)),
        };
        Answer::no(ask, refusal)
    }

    pub fn wrong(ask: u64, Wrong { wrong, fix }: &Wrong) -> Answer {
        Answer::no(ask, plain(ask, wrong, Some(fix)))
    }

    /// For what only has one sentence to say.
    pub fn cannot(ask: u64, why: &str) -> Answer {
        Answer::no(ask, plain(ask, why, None))
    }

    pub fn text(&self) -> Vec<u8> {
        text(&self.by_itself)
    }
}

fn plain(ask: u64, wrong: &str, fix: Option<&str>) -> Json {
    let mut refused = json!({"is": "refused", "ask": ask, "wrong": sentence(wrong)});
    if let Some(fix) = fix {
        refused["fix"] = sentence(fix).into();
    }
    refused
}

/// Each stands by itself here, so it starts with a capital.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

fn refusal_in_full(ask: u64, refusal: &Refusal, new: &MadeUp) -> Json {
    // Something new was never there, so the window only knows its own name for it.
    let called = |id: Id| {
        let made_up = new.iter().find(|(_, new)| **new == id);
        made_up.map_or(id.to_string(), |(name, _)| name.clone())
    };
    let mut refused = plain(ask, &refusal.wrong, Some(&refusal.fix));
    refused["why"] = why(refusal.why).into();
    let mut put = |name: &str, value: Option<String>| {
        if let Some(value) = value {
            refused[name] = value.into();
        }
    };
    put("id", refusal.id.map(called));
    put("name", refusal.name.clone());
    put("field", refusal.field.clone());
    let causes = refusal.causes.iter().map(|cause| {
        let mut one = json!({});
        let who = cause.who.as_ref().map(|who| who.id().to_string());
        for (name, value) in [
            ("id", cause.id.map(called)),
            ("name", cause.name.clone()),
            ("field", cause.field.clone()),
            ("who", who),
        ] {
            if let Some(value) = value {
                one[name] = value.into();
            }
        }
        if let Some(number) = cause.change {
            one["number"] = number.into();
        }
        one
    });
    let causes: Vec<_> = causes.collect();
    if !causes.is_empty() {
        refused["causes"] = causes.into();
        refused["causes_in_all"] = refusal.causes_in_all.into();
    }
    refused
}

fn why(why: Why) -> &'static str {
    match why {
        Why::NotAllowed => "not_allowed",
        Why::NotThere => "not_there",
        Why::InTheWay => "in_the_way",
        Why::Loop => "loop",
        Why::InUse => "in_use",
        Why::ChangedSince => "changed_since",
        Why::GoneSince => "gone_since",
        Why::AddedToSince => "added_to_since",
        Why::AlreadyUndone => "already_undone",
    }
}

/// Every node the song can have, with its words from the node itself and its ranges as the song keeps them.
pub fn node_list(nodes: &Nodes) -> Vec<u8> {
    let all = nodes.all().iter().filter_map(|node| {
        let def = describe::find(node.id)?;
        Some(about_node(node, def))
    });
    text(&json!({"is": "nodes", "nodes": all.collect::<Json>()}))
}

fn about_node(node: &song::NodeInfo, def: &Def) -> Json {
    let mut about = json!({
        "id": def.id,
        "name": def.name,
        "about": def.about,
        "inputs": node.inputs,
        "notes": def.takes(Input::Notes),
        "gives": if def.gives == Gives::Sound { "sound" } else { "control" },
        "once": node.runs_once,
        "holds": node.holds_nodes,
        "settings": settings(&node.settings, def.settings, true),
    });
    for (list, def) in node.lists.iter().zip(&def.list) {
        about["list"] = json!({
            "id": list.id,
            "help": def.help,
            "each": settings(&list.values, def.each, false),
        });
    }
    about
}

/// Nothing automates what's in a list.
fn settings(all: &[song::Setting], defs: &[describe::Setting], automate: bool) -> Json {
    let each = all.iter().zip(defs).map(|(setting, def)| {
        let mut about = json!({
            "id": setting.id,
            "name": name_of_setting(setting.id),
            "help": def.help,
            "unit": unit(def.unit),
            "moves": moves(def.unit.moves()),
            "fast": setting.fast,
            "automates": automate && setting.can_be_automated(),
        });
        match setting.holds {
            Hold::Number { low, high } => {
                about["low"] = low.into();
                about["high"] = high.into();
            }
            Hold::Whole { low, high } => {
                about["low"] = low.into();
                about["high"] = high.into();
            }
            Hold::Choice(all) => about["choices"] = all.into(),
            _ => {}
        }
        let start = setting.start.as_ref().and_then(|start| match start {
            Value::Number(x) => Some(json!(x)),
            Value::Whole(n) => Some(json!(n)),
            Value::Text(text) => Some(json!(&**text)),
            Value::Switch(on) => Some(json!(on)),
            Value::Time(_) | Value::Id(_) => None,
        });
        if let Some(start) = start {
            about["start"] = start;
        }
        about
    });
    each.collect()
}

fn moves(moves: Moves) -> &'static str {
    match moves {
        Moves::BySemitones => "semitones",
        Moves::ByTimes => "times",
        Moves::Evenly => "evenly",
        Moves::Never => "never",
    }
}

fn unit(unit: Unit) -> &'static str {
    match unit {
        Unit::Hz => "hz",
        Unit::Semitones => "semitones",
        Unit::Db => "db",
        Unit::Level => "level",
        Unit::Percent => "percent",
        Unit::Ms => "ms",
        Unit::Beats => "beats",
        Unit::Ratio => "ratio",
        Unit::Count => "count",
        Unit::Pitch => "pitch",
        Unit::Choice => "choice",
        Unit::Switch => "switch",
        Unit::Sample => "sample",
        Unit::Text => "text",
    }
}

fn text(message: &Json) -> Vec<u8> {
    let mut out = vec![];
    put(&mut out, message);
    out
}

fn put(out: &mut Vec<u8>, json: &Json) {
    serde_json::to_writer(out, json).expect("memory takes everything");
}
