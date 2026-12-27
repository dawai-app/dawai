//! What a person does to what tracks play, as a window asks for it: launch a clip or a row, start and stop players, stop tracks, give them back to the
//! song, solo them, ramp settings, stop a ramp, start again what failed, and give back settings that were taken from the song. It becomes the same acts as
//! an agent's cue.
use serde_json::Value as Json;
use song::{Id, Kind, LONGEST, NoteNames, Records, setting_in_a_sentence};
use stage::{Act, Long, When};

/// What a request asks for. `when`: only if it says a moment itself, or is a solo, stops a ramp, gives a setting back or starts something again, which lands now unless it says another.
pub struct Performs {
    pub title: String,
    pub acts: Vec<Act>,
    pub when: Option<When>,
}

const MOMENTS: [&str; 5] = ["now", "beat", "bar", "4 bars", "loop"];

fn one(named: Option<&Json>, kind: Kind, records: &Records) -> Result<Id, String> {
    let id = named.and_then(Json::as_str);
    let id = id.and_then(|id| id.parse::<Id>().ok());
    let is_there = |id: &Id| id.kind() == kind && records.get(*id).is_some();
    // The song's file calls a scene a row, and people don't.
    let name = if kind == Kind::Row {
        "scene"
    } else {
        kind.info().name
    };
    id.filter(is_there)
        .ok_or_else(|| format!("that {name} isn't in the song"))
}

/// The same for what only stops, solos or gives back something: that can also be about what's still heard while its removal waits.
fn one_heard<'a>(
    named: Option<&Json>,
    kind: Kind,
    [song, sound]: [&'a Records; 2],
) -> Result<(Id, &'a Records), String> {
    let in_song = one(named, kind, song).map(|id| (id, song));
    in_song.or_else(|_| one(named, kind, sound).map(|id| (id, sound)))
}

fn row_of(records: &Records, clip: Id) -> Option<Id> {
    records.value(clip, "row")?.id()
}

/// The player that `player` names, and what a title calls it: its name, and the track of the clip it plays.
fn a_player<'a>(
    field: impl Fn(&str) -> Option<&'a Json>,
    records: &Records,
) -> Result<(Id, String), String> {
    let player = one(field("player"), Kind::Player, records)?;
    let name = records.name(player).unwrap_or_default().to_string();
    let on = records.value(player, "on").and_then(|on| on.id());
    let track = on.filter(|on| on.kind() == Kind::Clip);
    let track = track.and_then(|clip| records.get(clip)?.owner());
    let track = track.and_then(|track| records.name(track));
    Ok(match track {
        Some(track) => (player, format!("{name} on {track}")),
        None => (player, name),
    })
}

/// The setting that `set` and `field` name, such as `set.cutoff` of a node that's in the song or still heard.
fn a_setting<'a, 'j>(
    field: impl Fn(&str) -> Option<&'j Json>,
    [song, sound]: [&'a Records; 2],
) -> Result<(Id, String, &'a Records), String> {
    let (node, of) = one_heard(field("set"), Kind::Node, [song, sound])?;
    let setting = field("field").and_then(Json::as_str);
    let setting = setting.and_then(|field| field.strip_prefix("set."));
    let setting = setting.ok_or("it doesn't say which setting")?;
    Ok((node, setting.to_string(), of))
}

/// A setting as a ramp's title has it: a macro's name, or "Bass cutoff".
fn called(records: &Records, node: Id, setting: &str) -> String {
    let name = |id: Id| records.name(id).unwrap_or_default().to_string();
    let is = records.value(node, "is");
    if is.as_ref().and_then(|is| is.text()) == Some("macro") {
        return name(node);
    }
    let setting = setting_called(records, node, setting);
    match records.track_of(node) {
        Some(Id::MAIN) => format!("Master {setting}"),
        Some(track) => format!("{} {setting}", name(track)),
        None => setting,
    }
}

/// A node's setting inside a sentence: `cutoff`, `pre-delay`. By its id if the node is gone.
pub(crate) fn setting_called(records: &Records, node: Id, setting: &str) -> String {
    let is = records.value(node, "is");
    let info = is.and_then(|is| records.nodes().get(is.text()?));
    let of = info.and_then(|info| info.setting(setting));
    of.map_or_else(|| setting.replace('_', " "), setting_in_a_sentence)
}

/// A ramp's title, with where it goes written as its knob writes it.
fn ramp_title(records: &Records, node: Id, setting: &str, to: f64, bars: u32) -> String {
    let is = records.value(node, "is");
    let info = is.and_then(|is| records.nodes().get(is.text()?));
    let of = info.and_then(|info| info.setting(setting));
    let key = records.value(Id::SONG, "key");
    let notes = NoteNames::of(key.as_ref().and_then(|key| key.text()));
    let to = of.map_or_else(|| to.to_string(), |of| of.write(to, notes));
    let s = if bars == 1 { "" } else { "s" };
    let name = called(records, node, setting);
    format!("Fade {name} to {to} over {bars} bar{s}")
}

/// What `launch`, `start`, `stop`, `back`, `solo`, `unsolo`, `ramp`, `stop_ramp`, `give_back` or `restart` is to do, or why it can't be read. `sound` is the song as it's heard
/// now.
pub fn read<'a>(
    what: &str,
    field: impl Fn(&str) -> Option<&'a Json>,
    records: &Records,
    sound: &Records,
) -> Result<Performs, String> {
    let when = match field("when") {
        None => None,
        Some(Json::String(when)) if MOMENTS.contains(&when.as_str()) => when.parse().ok(),
        Some(_) => return Err("it doesn't say a moment that there is".into()),
    };
    let name = |id: Id| records.name(id).unwrap_or_default().to_string();
    let a_track = || {
        let (track, of) = one_heard(field("track"), Kind::Track, [records, sound])?;
        Ok::<_, String>((track, of.name(track).unwrap_or_default().to_string()))
    };
    let all = field("all") == Some(&Json::Bool(true));
    let (title, acts) = match what {
        "launch" if field("clip").is_some() => {
            let clip = one(field("clip"), Kind::Clip, records)?;
            if row_of(records, clip).is_none() {
                return Err("only a clip in the grid can be launched".into());
            }
            let track = records.get(clip).and_then(|clip| clip.owner());
            let title = match track {
                Some(track) => format!("Launch “{}” on {}", name(clip), name(track)),
                None => format!("Launch “{}”", name(clip)),
            };
            (title, vec![Act::Launch { clip }])
        }
        "launch" => {
            let row = one(field("row"), Kind::Row, records)?;
            let clips = records.of(Kind::Clip).map(|(clip, _)| clip);
            let clips = clips.filter(|clip| row_of(records, *clip) == Some(row));
            let acts: Vec<Act> = clips.map(|clip| Act::Launch { clip }).collect();
            if acts.is_empty() {
                return Err("that scene has no clips".into());
            }
            // One that still has the name it was given, "Scene 2" or an older "Row 2", reads as "scene 2".
            let given = name(row);
            let number = given
                .strip_prefix("Scene ")
                .or_else(|| given.strip_prefix("Row "))
                // A scene called "Scene change" has a name of its own.
                .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
            let title = match number {
                Some(number) => format!("Launch scene {number}"),
                None => format!("Launch scene “{given}”"),
            };
            (title, acts)
        }
        "start" => {
            let (player, title) = a_player(&field, records)?;
            (format!("Start {title}"), vec![Act::StartPlayer { player }])
        }
        "stop" if field("player").is_some() => {
            // One that's still heard while its removal waits can be stopped too.
            let (player, title) = a_player(&field, records).or_else(|_| a_player(&field, sound))?;
            (format!("Stop {title}"), vec![Act::EndPlayer { player }])
        }
        "stop" if all => {
            let still_heard = sound.of(Kind::Track).map(|(track, _)| track);
            let still_heard = still_heard.filter(|track| records.get(*track).is_none());
            let tracks = records.of(Kind::Track).map(|(track, _)| track);
            let tracks = tracks.chain(still_heard);
            let tracks = tracks.filter(|track| *track != Id::MAIN);
            let acts = tracks.map(|track| Act::Silence { track }).collect();
            ("Stop all".into(), acts)
        }
        "stop" => {
            let (track, name) = a_track()?;
            (format!("Stop {name}"), vec![Act::Silence { track }])
        }
        "back" if all => {
            let title = "Back to Song".into();
            (title, vec![Act::Back { track: None }])
        }
        "back" => {
            let (track, name) = a_track()?;
            let title = format!("{name} back to Song");
            (title, vec![Act::Back { track: Some(track) }])
        }
        "solo" => {
            let (track, name) = a_track()?;
            (format!("Solo {name}"), vec![Act::Solo { track }])
        }
        "unsolo" if all => {
            let title = "Clear solo".into();
            (title, vec![Act::Unsolo { track: None }])
        }
        "unsolo" => {
            let (track, name) = a_track()?;
            let title = format!("Unsolo {name}");
            (title, vec![Act::Unsolo { track: Some(track) }])
        }
        // "Re-enable automation", for everything: what agents have as `automation_on: true`.
        "give_back" if all => {
            let title = "Re-enable automation".into();
            (title, vec![Act::AutomationOn { track: None }])
        }
        // Whether it can go there is the stage's to say, as for an agent's.
        "ramp" => {
            let (node, setting, of) = a_setting(&field, [records, sound])?;
            let to = field("to").and_then(Json::as_f64);
            let to = to.ok_or("it doesn't say where to go")?;
            let bars = field("bars").and_then(Json::as_u64);
            let bars = bars.and_then(|bars| u32::try_from(bars).ok());
            let bars = bars.filter(|bars| *bars > 0);
            let bars = bars.ok_or("it doesn't say over how many whole bars")?;
            // Agents can't say a longer one either.
            if i64::from(bars) > LONGEST / (4 * time::TICKS_PER_QUARTER) {
                return Err("that's longer than a song can be".into());
            }
            let title = ramp_title(of, node, &setting, to, bars);
            let over = Long::Bars(bars);
            let act = Act::Ramp {
                node,
                setting,
                to,
                over,
            };
            (title, vec![act])
        }
        "stop_ramp" if field("tempo") == Some(&Json::Bool(true)) => {
            let title = "Stop the tempo's fade".into();
            (title, vec![Act::EndTempoRamp])
        }
        "stop_ramp" => {
            let (node, setting, of) = a_setting(&field, [records, sound])?;
            let title = format!("Stop the fade on {}", called(of, node, &setting));
            (title, vec![Act::EndRamp { node, setting }])
        }
        "give_back" => {
            let (node, setting, _) = a_setting(&field, [records, sound])?;
            let title = "Turn a setting back on".into();
            (title, vec![Act::GiveBack { node, setting }])
        }
        // One that failed, or all that did on a track. Whether it still has to be is for whoever plays the song.
        "restart" => {
            let heard = [records, sound];
            let node = one_heard(field("node"), Kind::Node, heard);
            let (node, of) = node.or_else(|_| one_heard(field("node"), Kind::Track, heard))?;
            let title = format!("Restart {}", of.name(node).unwrap_or_default());
            (title, vec![Act::Restart { node }])
        }
        _ => return Err("it doesn't say what to do".into()),
    };
    // It's how a person listens, or has their hand on the song, so like their edits it's heard at once.
    // A player stops at once, as in "Stop agents".
    let now = matches!(
        what,
        "solo" | "unsolo" | "give_back" | "stop_ramp" | "restart"
    ) || (what == "stop" && field("player").is_some());
    let when = when.or_else(|| now.then_some(When::Now));
    Ok(Performs { title, acts, when })
}
