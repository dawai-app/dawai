//! How a test talks to a copy that's running: one JSON request a line, and one line back for each.
//!
//! ```json
//! {"do":"play"}
//! {"do":"pause"}
//! {"do":"silence"}
//! {"do":"go on","samples":48000}
//! {"do":"render","to":"/a/song.wav"}
//! {"do":"what's sounding"}
//! {"do":"has everything landed"}
//! {"do":"how are you"}
//! {"do":"keep what plays","seconds":20,"to":"/a/what plays.wav"}
//! ```
//!
//! The last one is only for `--muted`. It writes the sound just as the device would have been given it, with the level in it
//! and how that rises, from the next sample the song plays: so asked before Play, it has the song from there. After that
//! it has every sample the device asks for, also in a pause. While there's none open, nothing is asked for: when another
//! device takes over, and a minute after a pause. So after one of those, the time since `began` says no longer where in the
//! file something is. What nobody pressed Play for in the window is silent in it, as it would be in the room. It answers at
//! once. How it goes is in `kept` when it's asked how it is: `is` is `waiting`, `going on`, `done` or `failed`, and only a
//! file that's done is there.
//!
//! Each answer has `ok`. If that's false, `why` says why, and nothing has changed. There are no edits here: those come
//! from agents and the window.
use crate::recordings;
use crate::{Health, Is, Loudness, Off, OpenSong, Owner, WhatsKept};
use engine::Why;
use link::Saving;
use mac::State;
use serde_json::{Map, Value, json};
use stage::Stage;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// What whoever plays without being heard is told.
pub const MUTED: &str = "It's playing with the sound off. It's heard once a person presses \"Hear it\" in dawai's window";

#[derive(Debug, PartialEq)]
enum Request {
    Play,
    Pause,
    Silence,
    GoOn(u32),
    Render(PathBuf),
    Sounding,
    Landed,
    HowAreYou,
    Keep(u32, PathBuf),
}

/// Answers every line until there are no more. If the song is gone because of a fault, each answer says so, and nobody
/// waits for one that never comes.
pub fn answer_all(mut lines: impl BufRead, owner: &Owner, say: impl Fn(&str)) {
    let mut line = vec![];
    while lines.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let asked = String::from_utf8_lossy(&line).into_owned();
        line.clear();
        let answer = owner.ask(move |song| answer(song, &asked));
        say(&answer.unwrap_or_else(|why| refused(&why)));
    }
}

/// The answer to one line, without the end of the line.
pub fn answer(song: &mut OpenSong, line: &str) -> String {
    match read(line).and_then(|request| carry_out(song, request)) {
        Ok(mut answer) => {
            answer["ok"] = true.into();
            answer.to_string()
        }
        Err(why) => refused(&why),
    }
}

fn refused(why: &str) -> String {
    json!({ "ok": false, "why": why }).to_string()
}

fn read(line: &str) -> Result<Request, String> {
    let asked: Map<String, Value> = serde_json::from_str(line)
        .map_err(|e| format!("that isn't a request, which is one JSON object on a line: {e}"))?;
    let what = asked.get("do").and_then(Value::as_str);
    let what = what.ok_or("\"do\" has to say what to do, such as \"play\"")?;
    let whole = |name: &str| {
        let number = asked.get(name).and_then(Value::as_u64);
        let number = number.and_then(|n| u32::try_from(n).ok());
        number.ok_or(format!("\"{name}\" has to say how many, as a whole number"))
    };
    let to = || {
        let to = asked.get("to").and_then(Value::as_str);
        to.map(PathBuf::from)
            .ok_or("\"to\" has to say which file to make")
    };
    let (request, needs): (_, &[&str]) = match what {
        "play" => (Request::Play, &[]),
        "pause" => (Request::Pause, &[]),
        "silence" => (Request::Silence, &[]),
        "go on" => (Request::GoOn(whole("samples")?), &["samples"]),
        "render" => (Request::Render(to()?), &["to"]),
        "what's sounding" => (Request::Sounding, &[]),
        "has everything landed" => (Request::Landed, &[]),
        "how are you" => (Request::HowAreYou, &[]),
        "keep what plays" => (Request::Keep(whole("seconds")?, to()?), &["seconds", "to"]),
        _ => return Err(format!("it doesn't know how to do \"{what}\"")),
    };
    let known = |name: &str| name == "do" || needs.contains(&name);
    match asked.keys().find(|name| !known(name)) {
        Some(name) => Err(format!("\"{what}\" takes no \"{name}\"")),
        None => Ok(request),
    }
}

fn carry_out(song: &mut OpenSong, request: Request) -> Result<Value, String> {
    Ok(match request {
        Request::Play => {
            song.play()?;
            // Said here, so nobody thinks that dawai is broken.
            match song.moves_by_itself() {
                true if song.sounding().is_heard => json!({ "heard": true }),
                true => json!({ "heard": false, "say": MUTED }),
                false => json!({}),
            }
        }
        Request::Pause => {
            song.pause()?;
            json!({})
        }
        Request::Silence => {
            song.silence();
            json!({})
        }
        Request::GoOn(samples) => {
            let mut loudest = 0f32;
            let landed = song.go_on(samples as usize, |piece| {
                let all = piece.as_flattened().iter();
                loudest = all.fold(loudest, |most, x| most.max(x.abs()));
            })?;
            let edits: Vec<u64> = landed.into_iter().flat_map(|l| l.edits).collect();
            json!({ "landed": edits, "loudest": loudest })
        }
        Request::Render(to) => render(song, &to)?,
        Request::Sounding => {
            let now = song.sounding();
            let clips: Vec<_> = now.clips.iter().map(|id| about(song, *id)).collect();
            json!({
                "playing": now.is_playing,
                "heard": now.is_heard,
                "bar": now.place.bar,
                "beat": now.place.beat,
                "clips": clips,
            })
        }
        Request::Landed => json!({ "landed": song.has_everything_landed() }),
        Request::HowAreYou => {
            let Health {
                is_saved,
                saving,
                notes,
                off,
                recordings,
                refused,
                device,
                dropouts,
                overloads,
                longest_wait,
                memory_reserved,
                busy,
                late,
                sound,
                kept,
            } = song.how_are_you();
            json!({
                "saved": is_saved,
                "saving": match saving {
                    Saving::Never => "never".into(),
                    Saving::Yes => "yes".into(),
                    Saving::Failing(why) => why,
                },
                "notes": notes,
                "switched_off": switched_off(song, &off),
                "recordings": of_samples(song.stage().song().records(), &recordings),
                "cant_be_heard": refused,
                "device": match device {
                    None => "none is used".into(),
                    Some(State::Starting(_)) => "starting".into(),
                    Some(State::Playing(device)) => format!("running at {} Hz", device.rate),
                    Some(State::Resting(_)) => "closed until the next Play".into(),
                    Some(State::NoDevice) => "the Mac has none".into(),
                    Some(State::Failed(why)) => why,
                },
                "dropouts": or_not_known(dropouts),
                "overloads": or_not_known(overloads),
                "longest_wait": or_not_known(longest_wait),
                "memory_reserved": or_not_known(memory_reserved),
                "busy": or_not_known(busy.map(|busy| busy.map(|busy| how_busy(song, &busy)))),
                "late": {
                    "plans": late.plans,
                    "tempos": late.tempos,
                    "most_ms": late.most.as_secs_f64() * 1_000.0,
                },
                "sound": or_not_known(sound.map(loudness)),
                "kept": kept.map(whats_kept),
            })
        }
        Request::Keep(seconds, to) => {
            song.keep_what_plays(seconds, &to)?;
            json!({ "keeping": to.to_string_lossy() })
        }
    })
}

fn how_busy(song: &OpenSong, busy: &link::Busy) -> Value {
    let tracks = busy.tracks.iter().map(|id| about(song, *id));
    json!({ "how": busy.how.word(), "tracks": tracks.collect::<Vec<_>>() })
}

fn whats_kept(kept: WhatsKept) -> Value {
    let (is, why) = match kept.is {
        Is::Waiting => ("waiting", None),
        Is::GoingOn => ("going on", None),
        Is::Done => ("done", None),
        Is::Failed(why) => ("failed", Some(why)),
    };
    let mut said = json!({
        "file": kept.file.to_string_lossy(),
        "is": is,
        "rate": kept.rate,
        "samples": kept.samples,
    });
    if let Some(why) = why {
        said["why"] = why.into();
    }
    if let Some(first) = kept.first {
        // In milliseconds since 1970, as a page's own clock has it.
        let asked = first.asked.duration_since(UNIX_EPOCH).unwrap_or_default();
        said["began"] = (asked.as_secs_f64() * 1_000.0).into();
        said["sample"] = first.sample.into();
        said["bar"] = first.place.bar.into();
        said["beat"] = first.place.beat.into();
    }
    said
}

fn loudness(sound: Loudness) -> Value {
    let db = |x: Option<f32>| match x {
        Some(db) => json!((f64::from(db) * 100.0).round() / 100.0),
        None => "silent".into(),
    };
    json!({
        "level_db": db(Some(sound.level).filter(|db| db.is_finite())),
        "muted": sound.is_muted,
        "loudest_db": db(sound.song),
        "would_be_loudest_db": db(sound.would_be),
        "given_db": db(sound.given),
        "after_play_db": sound.after_play.into_iter().map(db).collect::<Vec<_>>(),
    })
}

/// Never 0 for what nobody could count.
fn or_not_known(count: Option<impl Into<Value>>) -> Value {
    count.map_or("not known".into(), Into::into)
}

/// Makes the file, unless it would be in one of the other app's folders or there's something there already. Says how it
/// went, for whoever reads the answer or the command's output. It doesn't wait for recordings, and says which it did without, and which
/// running players.
pub fn render(song: &mut OpenSong, to: &Path) -> Result<Value, String> {
    let to = song::folders::ours(to)?;
    let mut without = of_samples(song.stage().sound(), &song.without());
    without.extend(of_players(song.stage()));
    let rendered = song.to_render().write(&to)?;
    Ok(json!({
        "rendered": to.to_string_lossy(),
        "seconds": rendered.samples as f64 / f64::from(crate::RATE),
        "still_sounding": rendered.still_sounding,
        "switched_off": switched_off(song, &rendered.off),
        "without": without,
    }))
}

/// Never by its file, which is a long fingerprint.
fn of_samples(song: &song::Records, all: &[(song::Id, recordings::State)]) -> Vec<Value> {
    use recordings::State;
    let each = all.iter().map(|(id, state)| {
        let is = match state {
            State::Loading => "loading",
            State::Loaded => "loaded",
            State::Missing => "missing",
            State::CantBeRead(_) => "can't be read",
            State::DoesntFit(_) => "doesn't fit",
        };
        let name = song.name(*id);
        let says = format!("{} {state}", name.unwrap_or("A sample"));
        json!({ "id": id.to_string(), "name": name, "is": is, "says": says })
    });
    each.collect()
}

fn of_players(stage: &Stage) -> Vec<Value> {
    let song = stage.song().records();
    let all = stage.left_out_of_a_file(None, false);
    let each = all.iter().map(|one| {
        let name = song.name(one.player);
        let says = format!(
            "{} is a running player, and what it gives is only in the file where it was kept. Keep it, then render again",
            name.unwrap_or("Something")
        );
        json!({ "id": one.player.to_string(), "name": name, "is": "a running player", "says": says })
    });
    each.collect()
}

fn switched_off(song: &OpenSong, off: &[Off]) -> Vec<Value> {
    let each = off.iter().map(|off| {
        let mut node = about(song, off.node);
        let why = match off.why {
            Why::NotSound => "it gave something that isn't sound",
            Why::Stopped => "its code stopped with a mistake",
        };
        node["why"] = why.into();
        node
    });
    each.collect()
}

/// Its id, and its name in the copy that's sounding. It can have been removed since.
fn about(song: &OpenSong, id: song::Id) -> Value {
    json!({ "id": id.to_string(), "name": song.stage().sound().name(id) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Moves, test_song};
    use song::{By, Kind, Step, Who};
    use stage::{Ask, When};
    use std::cell::RefCell;

    #[test]
    fn going_on_says_which_edits_landed() {
        let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
        let note = open.stage().song().records().of(Kind::Note).next();
        let louder = vec![Step::set(note.unwrap().0, "vel", 3)];
        answer(&mut open, r#"{"do":"play"}"#);
        let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(2));
        let number = open.edit(louder, ask).unwrap().unwrap().number;
        for want in [json!([]), json!([number]), json!([])] {
            let went = answer(&mut open, r#"{"do":"go on","samples":100000}"#);
            let went: Value = serde_json::from_str(&went).unwrap();
            assert_eq!(went["landed"], want);
        }
    }

    #[test]
    fn after_a_fault_it_still_answers_every_line() {
        let song = test_song(1).unwrap();
        let owner = Owner::start(crate::windows(String::new(), &crate::You::nobody()), || {
            OpenSong::new(song, Moves::Steps)
        })
        .unwrap();
        let fault = owner.ask(|_| -> () { panic!("a fault, for a test") });
        assert!(fault.is_err());
        let said = RefCell::new(vec![]);
        let lines = "{\"do\":\"play\"}\nnonsense\n{\"do\":\"how are you\"}\n";
        answer_all(lines.as_bytes(), &owner, |line| {
            said.borrow_mut().push(line.to_string());
        });
        let gone = refused("the song can't be changed any more, because of a fault in dawai");
        assert_eq!(said.into_inner(), vec![gone; 3]);
    }

    #[test]
    fn it_knows_these_and_nothing_else() {
        for (line, request) in [
            (r#"{"do":"play"}"#, Request::Play),
            (r#"{"do":"pause"}"#, Request::Pause),
            (r#"{"do":"silence"}"#, Request::Silence),
            (r#" {"samples": 9, "do": "go on"} "#, Request::GoOn(9)),
            (
                r#"{"do":"render","to":"/a b.wav"}"#,
                Request::Render("/a b.wav".into()),
            ),
            (r#"{"do":"what's sounding"}"#, Request::Sounding),
            (r#"{"do":"has everything landed"}"#, Request::Landed),
            (r#"{"do":"how are you"}"#, Request::HowAreYou),
            (
                r#"{"do":"keep what plays","seconds":20,"to":"/a.wav"}"#,
                Request::Keep(20, "/a.wav".into()),
            ),
        ] {
            assert_eq!(read(line), Ok(request));
        }
        for (line, says) in [
            ("", "isn't a request"),
            ("play", "isn't a request"),
            ("[1]", "isn't a request"),
            (r#"{"do":"play"} {"do":"play"}"#, "isn't a request"),
            ("{}", "has to say what to do"),
            (r#"{"do":3}"#, "has to say what to do"),
            (r#"{"do":"Play"}"#, "doesn't know how to do \"Play\""),
            (r#"{"do":"play","at":3}"#, "\"play\" takes no \"at\""),
            (r#"{"do":"go on"}"#, "\"samples\" has to say how many"),
            (r#"{"do":"go on","samples":-1}"#, "\"samples\" has to say"),
            (r#"{"do":"go on","samples":1.5}"#, "\"samples\" has to say"),
            (r#"{"do":"go on","samples":4294967296}"#, "\"samples\" has"),
            (r#"{"do":"render"}"#, "\"to\" has to say which file"),
            (
                r#"{"do":"keep what plays","to":"/a.wav"}"#,
                "\"seconds\" has to say",
            ),
            (
                r#"{"do":"keep what plays","seconds":3}"#,
                "\"to\" has to say",
            ),
            (
                r#"{"do":"render","to":"/a.wav","seconds":3}"#,
                "takes no \"seconds\"",
            ),
        ] {
            let why = read(line).expect_err(line);
            assert!(why.contains(says), "{line}: {why}");
        }
    }
}
