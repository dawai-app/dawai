//! What dawai says, one function for each message. Records and changes are written by the song, which has the one writer
//! for them.
use crate::edits::Told;
use crate::files::NotTaken;
use crate::picks::{CantPick, PickFor};
use crate::racks;
use crate::songs::SongsWent;
use crate::sounds::{self, SOUNDS, Sort, Sound};
use crate::steps::{MadeUp, Wrong};
use crate::{
    Address, Busy, Failed, NotHeard, NotHere, Playback, Reading, Saving, Silent, VERSION, Volume,
    Waveform,
};
use kit::describe::{self, Def, Gives, Input, Moves, Unit};
use serde_json::{Map, Value as Json, json};
use song::saving::text::{put_change, put_record};
use song::saving::{Beside, Did, Note, Sound as Ready, Trouble};
use song::{
    Change, Fact, Hold, Id, Kind, Nodes, Records, Refusal, Song, Value, Who, Why, name_of_setting,
};
use stage::{
    Act, ComesBack, Ended, Found, InAFile, IsSet, Item, Keep, LeftOut, LoopPlays, Looping, Loops,
    Mover, Moving, NextBar, NoteTool, OnTrack, PlayerIs, PlayersSetting, Recording, RecordingOver,
    Refused, SettingTaken, StoppedAgents, Taker, TempoBy, TempoTaken, ToolSetting, TrackGiven,
    TrackPlays, TurnedOn, Waiting, Waits, note_tools,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use time::Ticks;

/// Someone who works on the song. `id` is permanent, and is who a change is by.
#[derive(Clone, Debug, PartialEq)]
pub struct Someone {
    pub id: String,
    pub name: String,
    pub is_person: bool,
    /// Nothing for a person, for an agent from an earlier time, and for one that has long been quiet.
    pub is: Option<Is>,
    /// It has called since dawai started, but not since the person made a new key. So it can't until it's connected again.
    pub has_old_key: bool,
}

/// What an agent is doing, as far as dawai can know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    /// A call of its runs.
    Working,
    /// It called in the last ten minutes, or has something waiting or running.
    Here,
    /// Neither, for less than an hour.
    Quiet,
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

/// Instead of a file that a window wanted to bring.
pub fn no_file(no: &NotTaken) -> Vec<u8> {
    let NotTaken { why, wrong, fix } = no;
    text(&json!({"is": "no", "version": VERSION, "why": why.word(), "wrong": wrong, "fix": fix}))
}

/// The number a picked folder or song has from now on, and what it's called.
pub fn picked(what: PickFor, number: u64, name: &str) -> Vec<u8> {
    let of = match what {
        PickFor::Song => "song",
        PickFor::Browse | PickFor::Exports | PickFor::SaveIn => "folder",
    };
    text(&json!({"is": "picked", of: number, "name": name}))
}

/// Instead of that.
pub fn not_picked(why: CantPick) -> Vec<u8> {
    let (wrong, fix) = why.says();
    text(&json!({"is": "no", "version": VERSION, "why": why.word(), "wrong": wrong, "fix": fix}))
}

/// The first piece of a file can come. `bytes`: how long it is, if dawai reads it itself.
pub fn ready(bytes: Option<u64>) -> Vec<u8> {
    let mut ready = json!({"is": "ready"});
    if let Some(bytes) = bytes {
        ready["bytes"] = bytes.into();
    }
    text(&ready)
}

/// How much of a file dawai has.
pub fn took(bytes: u64) -> Vec<u8> {
    text(&json!({"is": "took", "bytes": bytes}))
}

/// A file is in, and `add_sample` can use it. `same`: the sample that has it already.
pub fn read(file: &str, name: &str, same: Option<Id>) -> Vec<u8> {
    let mut read = json!({"is": "read", "file": file, "name": name});
    if let Some(same) = same {
        read["same"] = same.to_string().into();
    }
    text(&read)
}

/// The same of a saved rack.
pub fn read_rack(saved: u64, name: &str) -> Vec<u8> {
    text(&json!({"is": "read", "saved": saved, "name": name}))
}

/// The shape of a sound that a window tried. `note`: that window's own number for the press.
pub fn waveform(note: u64, waveform: &Waveform) -> Vec<u8> {
    let round = |x: f64, by: f64| (x * by).round() / by;
    let parts = waveform.parts.iter();
    let parts: Vec<f64> = parts.map(|part| round((*part).into(), 100.0)).collect();
    let seconds = round(waveform.seconds, 1_000.0);
    text(&json!({"is": "waveform", "note": note, "seconds": seconds, "parts": parts}))
}

/// How it came that this song is open.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opened<'a> {
    /// The name of whoever opened it in place of the one before. The person at this Mac is "You".
    pub by: Option<&'a str>,
    /// The one before, as the list of songs has it.
    pub before: Option<&'a str>,
    /// The number of this one.
    pub song: Option<u64>,
    /// What was wrong with it. A window is told here of what only a sentence can say, and of the rest by [`troubles`].
    pub notes: &'a [Note],
    /// If it was to be opened at one of its versions.
    pub at_version: Option<AtVersion>,
}

/// How it went to open a song at this version of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtVersion {
    Opened {
        version: u64,
        /// The one to undo. Nothing if the song was the same as that version already.
        change: Option<u64>,
        /// The version that the work until then became, if it was in none.
        made: Option<u64>,
    },
    /// The song is as it was last. `why`: one of the words in messages.ts.
    Cant { version: u64, why: &'static str },
}

impl AtVersion {
    fn told(self) -> Json {
        match self {
            AtVersion::Opened {
                version,
                change,
                made,
            } => {
                let mut told = json!({"version": version});
                if let Some(change) = change {
                    told["change"] = change.into();
                }
                if let Some(made) = made {
                    told["made_version"] = made.into();
                }
                told
            }
            AtVersion::Cant { version, why } => json!({"version": version, "why": why}),
        }
    }
}

/// `until`: the last request that got here, for a window that was connected before.
/// `run` is new for each song that's opened, and `started` for each time dawai starts.
pub fn hello(
    (run, started, opened): (&str, &str, Opened),
    window: &str,
    you: &str,
    takes: &[&str],
    until: Option<u64>,
) -> Vec<u8> {
    let mut hello = json!({
        "is": "hello",
        "version": VERSION,
        "run": run,
        "started": started,
        "window": window,
        "you": you,
        "takes": takes,
    });
    if let Some(song) = opened.song {
        hello["song"] = song.into();
    }
    if let Some(name) = opened.by {
        hello["opened_by"] = name.into();
    }
    if let Some(name) = opened.before {
        hello["before"] = name.into();
    }
    let only_said = opened
        .notes
        .iter()
        .filter(|one| one.trouble == Trouble::Other);
    let only_said: Vec<&str> = only_said.map(|one| one.says.as_str()).collect();
    if !only_said.is_empty() {
        hello["notes"] = only_said.into();
    }
    if let Some(at) = opened.at_version {
        hello["at_version"] = at.told();
    }
    if let Some(until) = until {
        hello["back"] = json!({ "until": until });
    }
    text(&hello)
}

pub fn stopping() -> Vec<u8> {
    text(&json!({"is": "stopping"}))
}

/// What windows are told once the song's thread has stopped because of a fault. `wrong` and `fix` are for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub wrong: &'static str,
    pub fix: &'static str,
    /// The sound has been silenced since. Until then it may go on.
    pub quiet: bool,
}

pub fn fault(now: &Fault) -> Vec<u8> {
    let (wrong, fix) = (sentence(now.wrong), sentence(now.fix));
    let mut fault = json!({"is": "fault", "wrong": wrong, "fix": fix});
    if now.quiet {
        fault["quiet"] = true.into();
    }
    text(&fault)
}

/// What Volume is at when nothing is to be heard.
pub const OFF: &str = "off";

/// A window keeps so many lines of what happened.
pub const MOST_LINES: usize = 200;

/// What was done before takes no more than this, so that a window needn't wait for it.
pub const MOST_BYTES: usize = 1_000_000;

/// The names of the tracks in some lines that are gone from the song. It has to be shown every change, the newest first, so that a
/// track's removal is passed before anything older about it.
pub struct GoneTracks<'a> {
    song: &'a Song,
    removed: HashMap<Id, Arc<str>>,
    /// Those in the lines so far.
    pub named: Map<String, Json>,
}

impl<'a> GoneTracks<'a> {
    pub fn of(song: &'a Song) -> GoneTracks<'a> {
        GoneTracks {
            song,
            removed: HashMap::new(),
            named: Map::new(),
        }
    }

    pub fn passes(&mut self, change: &Change) {
        for fact in &change.facts {
            let Fact::Gone(id, record) = fact else {
                continue;
            };
            if id.kind() == Kind::Track
                && self.song.records().get(*id).is_none()
                && let Some(Value::Text(name)) = record.get("name")
            {
                self.removed.entry(*id).or_insert_with(|| name.clone());
            }
        }
    }

    /// Those of these tracks that aren't named yet, and how many bytes they take.
    pub fn new_in(&self, tracks: &[Id]) -> (Vec<(String, Json)>, usize) {
        let names = tracks.iter().filter_map(|id| {
            let name = self.removed.get(id)?;
            Some((id.to_string(), Json::from(&**name)))
        });
        let names = names.filter(|(id, _)| !self.named.contains_key(id));
        let names: Vec<_> = names.collect();
        // As `"t12":"Dust",` has it.
        let bytes = names
            .iter()
            .map(|(id, name)| id.len() + name.to_string().len() + 4);
        let bytes = bytes.sum();
        (names, bytes)
    }
}

/// The first change of its group, if it's in one.
pub fn group(change: &Change) -> Option<u64> {
    change.group.as_ref().map(|group| group.first)
}

/// Who a line is by. In a song from before the person had an id of their own, they have another.
pub fn whose<'a>(change: &'a Change, you: &'a Who) -> &'a Who {
    match change.by.who.counts_as(you) {
        true => you,
        false => &change.by.who,
    }
}

/// A change as a list shows it, and not what it did.
pub fn line(change: &Change, undoes: &[u64], song: &Song, you: &Who, tracks: &[Id]) -> Json {
    let by = &change.by;
    let mut line = json!({
        "edit": change.number,
        "who": whose(change, you).id(),
        "date": by.date,
        "bar": by.bar,
        "title": change.title,
        "lines": change.lines,
        "undoes": undoes,
    });
    if let Some(title) = &by.title {
        line["called"] = title.as_str().into();
    }
    if let Some(first) = group(change) {
        line["group"] = json!({ "first": first });
    }
    let mut said = json!({ "change": line, "tracks": ids(tracks) });
    if let Some(together) = song.group_in_words_then(change) {
        said["together"] = together.into();
    }
    said
}

/// The newest changes up to this one, oldest first, so that a window can list them as if it had been there: only what its list
/// shows, with `tracks_of` each, and not what it did. An undo is no line of its own. Of a group there's only the last change,
/// also in what an undo undoes. Beside them: the names of the tracks in those lists that are gone from the song, and the oldest
/// of these changes if there are older ones that were left out.
fn happened(
    until: u64,
    song: &Song,
    you: &Who,
    tracks_of: impl Fn(&Change) -> Vec<Id>,
) -> (Vec<String>, Map<String, Json>, Option<u64>) {
    let (mut all, mut lines, mut bytes) = (vec![], 0, 0);
    let mut names = GoneTracks::of(song);
    let mut newer = HashSet::new();
    let (mut oldest, mut left_out) = (0, false);
    let changes = song.since(0).rev().skip_while(|c| c.number > until);
    for change in changes {
        names.passes(change);
        if group(change).is_some_and(|first| !newer.insert(first)) {
            continue;
        }
        let mut seen = HashSet::new();
        let mut undoes = change.undoes.clone();
        undoes.sort_by(|a, b| b.cmp(a));
        undoes.retain(|n| {
            let first = song.change(*n).and_then(group);
            first.is_none_or(|first| !newer.contains(&first) && seen.insert(first))
        });
        if undoes.is_empty() && !change.undoes.is_empty() {
            continue; // it cancelled a step, and the group went on after that
        }
        let tracks = tracks_of(change);
        let said = line(change, &undoes, song, you, &tracks).to_string();
        let (new, long) = names.new_in(&tracks);
        lines += usize::from(change.undoes.is_empty());
        bytes += said.len() + 1 + long;
        if lines > MOST_LINES || bytes > MOST_BYTES {
            left_out = true;
            break;
        }
        oldest = change.number;
        names.named.extend(new);
        all.push(said);
    }
    all.reverse();
    (all, names.named, left_out.then_some(oldest))
}

/// All of it but the answers, which are different for each window: see [`whole_ends`]. `you` is the person at this Mac.
/// `tracks_of`: what a change is about.
pub fn whole(
    number: u64,
    song: &Song,
    now: &Now,
    you: &Who,
    tracks_of: impl Fn(&Change) -> Vec<Id>,
) -> Vec<u8> {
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
        ("plays", &now.plays),
        ("loop", &now.loops),
        ("play_marker", &now.play_marker),
        ("solo", &now.solo),
        ("bars", &now.bars),
        ("playback", &now.playback),
        ("saving", &now.saving),
        ("troubles", &now.troubles),
        ("busy", &now.busy),
        ("volume", &now.volume),
        ("next", &now.next),
        ("moved", &now.moved),
        ("taken", &now.taken),
        ("recording", &now.recording),
        ("tempo_taken", &now.tempo_taken),
        ("turned_on", &now.turned_on),
        ("given", &now.given),
        ("players", &now.players),
        ("keeps", &now.keeps),
        ("exports", &now.exports),
        ("not_loaded", &now.not_loaded),
        ("failed", &now.failed),
        ("measuring", &now.measuring),
        ("louder", &now.louder),
        ("racks", &*now.racks),
        ("your_name", &now.your_name),
        ("song_in", &now.song_in),
        ("song_number", &now.song_number),
    ] {
        out.extend(format!(",\"{name}\":").as_bytes());
        put(&mut out, what);
    }
    let (happened, gone, oldest) = happened(number, song, you, tracks_of);
    let happened = happened.join(",");
    out.extend(format!(",\"happened\":[{happened}],\"gone\":").as_bytes());
    put(&mut out, &gone.into());
    // An older one would have no place in the window's list, and pile up at its end.
    let beside = now.beside.as_array().into_iter().flatten();
    let beside = beside.filter(|line| line["after"].as_u64() >= oldest);
    out.extend(b",\"beside\":");
    put(&mut out, &beside.cloned().collect());
    out.extend(b",\"answers\":[");
    out
}

pub fn whole_ends<'a>(answers: impl Iterator<Item = &'a Answer>) -> Vec<u8> {
    let answers: Vec<_> = answers.map(|answer| answer.by_itself.to_string()).collect();
    format!("{}]}}", answers.join(",")).into_bytes()
}

/// A change, without its end. `after` is the change before it. `tracks`: what it's about. They're beside the change, because
/// what's in it is what the song's file has.
pub fn change(after: u64, change: &Change, tracks: &[Id], together: Option<String>) -> Vec<u8> {
    let mut out = br#"{"is":"change","change":"#.to_vec();
    put_change(&mut out, after, change);
    out.extend(b",\"tracks\":");
    put(&mut out, &ids(tracks));
    if let Some(together) = together {
        out.extend(b",\"together\":");
        put(&mut out, &together.into());
    }
    out
}

pub fn change_ends(answer: Option<&Answer>) -> Vec<u8> {
    let Some(answer) = answer else {
        return b"}".to_vec();
    };
    let mut own = json!({ "ask": answer.ask });
    for field in ["ids", "outcome", "keep", "stopped", "recorded"] {
        if let Some(holds) = answer.by_itself.get(field) {
            own[field] = holds.clone();
        }
    }
    format!(",\"answer\":{own}}}").into_bytes()
}

/// What can be different after anything that's done. Each is sent whole when it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub people: Json,
    pub waiting: Json,
    pub plays: Json,
    pub loops: Json,
    pub play_marker: Json,
    pub solo: Json,
    pub bars: Json,
    pub playback: Json,
    pub saving: Json,
    pub troubles: Json,
    pub busy: Json,
    pub volume: Json,
    pub next: Json,
    pub moved: Json,
    pub taken: Json,
    pub recording: Json,
    pub tempo_taken: Json,
    pub turned_on: Json,
    /// The lines for History that are no change to the song. There can be 200, and this is copied each time anything is looked at.
    pub beside: Arc<Json>,
    pub given: Json,
    pub players: Json,
    pub keeps: Json,
    pub exports: Json,
    pub not_loaded: Json,
    pub failed: Json,
    pub measuring: Json,
    pub louder: Json,
    /// There can be a thousand, and this is copied each time anything is looked at.
    pub racks: Arc<Json>,
    /// The whole message with the song's versions, and nothing until they're known. It isn't in the whole song: it comes after that.
    pub versions: Arc<Json>,
    /// The name that goes with the songs of the person at this Mac.
    pub your_name: Json,
    /// What the folder is called that the open song is in.
    pub song_in: Json,
    /// Its number, which is another one after a "Save as".
    pub song_number: Json,
}

impl Now {
    /// The settings that something else sets than the song. It isn't one of the others, because it comes after the changes that go
    /// with it.
    pub fn moved_since(&self, before: &Now) -> Option<Vec<u8>> {
        let is_new = self.moved != before.moved;
        is_new.then(|| text(&json!({"is": "moved", "moved": self.moved})))
    }

    /// What can be given back, if that's news. It comes after the changes too.
    pub fn taken_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.taken != before.taken;
        new.then(|| text(&json!({"is": "taken", "taken": self.taken})))
    }

    /// What's being recorded, if that's news. After the changes too, so a window knows the clip.
    pub fn recording_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.recording != before.recording;
        new.then(|| text(&json!({"is": "recording", "recording": self.recording})))
    }

    /// What has the tempo, if that's news. After the changes too.
    pub fn tempo_taken_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.tempo_taken != before.tempo_taken;
        new.then(|| text(&json!({"is": "tempo_taken", "tempo_taken": self.tempo_taken})))
    }

    /// The times that automation was turned back on since, and no older ones. Each says after which change that was, so it comes
    /// after those.
    pub fn turned_on_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = new_lines(&self.turned_on, &before.turned_on);
        (!new.is_empty()).then(|| text(&json!({"is": "turned_on", "turned_on": new})))
    }

    /// The same for the lines that are no change to the song.
    pub fn beside_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = new_lines(&self.beside, &before.beside);
        (!new.is_empty()).then(|| text(&json!({"is": "beside", "beside": new})))
    }

    /// Which players give tracks their notes, if that's news. It comes after the changes, so a window knows a player before it's
    /// named here.
    pub fn given_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.given != before.given;
        new.then(|| text(&json!({"is": "given", "given": self.given})))
    }

    /// The box and setting on Master that make it louder, if that's news. After the changes, so a window knows the box.
    pub fn louder_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.louder != before.louder;
        new.then(|| text(&json!({"is": "louder", "louder": self.louder})))
    }

    /// Which samples can't be heard, if that's news. It comes after the changes, so a window knows the sample.
    pub fn not_loaded_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.not_loaded != before.not_loaded;
        new.then(|| text(&json!({"is": "not_loaded", "not_loaded": self.not_loaded})))
    }

    /// Which nodes failed and are off, if that's news. After the changes too, so a window knows the node.
    pub fn failed_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.failed != before.failed;
        new.then(|| text(&json!({"is": "failed", "failed": self.failed})))
    }

    /// How every player is, if that's news. After the changes too, so a window knows a player before it's named here.
    pub fn players_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.players != before.players;
        new.then(|| text(&json!({"is": "players", "players": self.players})))
    }

    /// Which keeps can still be changed, if that's news. It comes after the changes, so a window knows the line.
    pub fn keeps_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.keeps != before.keeps;
        new.then(|| text(&json!({"is": "keeps", "keeps": self.keeps})))
    }

    /// A message for each thing that's different from before, but for what comes after the changes.
    pub fn since(&self, before: &Now) -> Vec<Vec<u8>> {
        let all = [
            ("people", &self.people, &before.people),
            ("waiting", &self.waiting, &before.waiting),
            ("plays", &self.plays, &before.plays),
            ("loop", &self.loops, &before.loops),
            ("play_marker", &self.play_marker, &before.play_marker),
            ("bars", &self.bars, &before.bars),
            ("playback", &self.playback, &before.playback),
            ("saving", &self.saving, &before.saving),
            ("troubles", &self.troubles, &before.troubles),
            ("busy", &self.busy, &before.busy),
            ("volume", &self.volume, &before.volume),
            ("next", &self.next, &before.next),
            ("exports", &self.exports, &before.exports),
            ("measuring", &self.measuring, &before.measuring),
            ("racks", &*self.racks, &*before.racks),
            ("your_name", &self.your_name, &before.your_name),
            ("song_in", &self.song_in, &before.song_in),
            ("song_number", &self.song_number, &before.song_number),
        ];
        let new = all.into_iter().filter(|(_, now, before)| now != before);
        new.map(|(name, now, _)| text(&json!({"is": name, name: now})))
            .collect()
    }

    /// The song's versions, if they're known.
    pub fn of_versions(&self) -> Option<Vec<u8>> {
        (!self.versions.is_null()).then(|| text(&self.versions))
    }

    /// Who's soloed, if that's news. Like `moved_since`, it comes after the changes that go with it.
    pub fn solo_since(&self, before: &Now) -> Option<Vec<u8>> {
        let new = self.solo != before.solo;
        new.then(|| text(&json!({"is": "solo", "solo": self.solo})))
    }
}

/// How far the recordings of a "Save as" are copied.
pub fn saving_as(done: f64) -> Vec<u8> {
    text(&json!({"is": "saving_as", "done": done}))
}

/// Where Play begins.
pub fn play_marker(at: Ticks) -> Json {
    json!({ "at": at.quarters() })
}

/// Which box on Master makes it louder, such as its limiter, and by which setting: what
/// [`Records::final_mix_louder`](song::Records::final_mix_louder) gives.
pub fn louder(found: Option<(Id, &str)>) -> Json {
    match found {
        Some((node, setting)) => {
            json!({"set": node.to_string(), "field": format!("set.{setting}")})
        }
        None => Json::Null,
    }
}

/// The samples whose recording can't be heard now. What's needed and used is in bytes.
pub fn not_loaded(all: &[(Id, NotHere)]) -> Json {
    let each = all.iter().map(|(sample, why)| {
        let mut said = json!({ "sample": sample.to_string() });
        said["how"] = match why {
            NotHere::Loading => LOADING,
            NotHere::Missing => "missing",
            NotHere::CantBeRead(_) => "cant_be_read",
            NotHere::DoesntFit { .. } => "doesnt_fit",
        }
        .into();
        match why {
            NotHere::Loading | NotHere::Missing => {}
            NotHere::CantBeRead(why) => said["why"] = why.as_str().into(),
            NotHere::DoesntFit { needs, used, limit } => {
                for (name, bytes) in [("needs", needs), ("used", used), ("limit", limit)] {
                    said[name] = (*bytes).into();
                }
            }
        }
        said
    });
    each.collect()
}

const LOADING: &str = "loading";

/// Whether all that's different is that some of those that were loading aren't any more.
pub fn only_loaded_on(before: &Json, now: &Json) -> bool {
    let all = |list: &Json| list.as_array().cloned().unwrap_or_default();
    let before = all(before);
    let before: HashMap<&str, &Json> = { before.iter() }
        .filter_map(|one| Some((one["sample"].as_str()?, one)))
        .collect();
    all(now).iter().all(|one| {
        let was = one["sample"].as_str().and_then(|id| before.get(id));
        was.is_some_and(|was| *was == one || was["how"] == LOADING)
    })
}

/// Each change that was a keep and can still be changed, how many bars it kept, and whether they were asked for as the newest.
pub fn keeps<'a>(all: impl Iterator<Item = (u64, &'a Keep)>) -> Json {
    let each = all.map(|(number, keep)| {
        let mut said = json!({"number": number, "bars": keep.bars});
        if keep.is_newest {
            said["newest"] = true.into();
        }
        said
    });
    each.collect()
}

pub fn people(all: &[Someone]) -> Json {
    let each = all.iter().map(|one| {
        let mut line = json!({"id": one.id, "name": one.name, "person": one.is_person});
        if let Some(is) = one.is {
            let is = match is {
                Is::Working => "working",
                Is::Here => "here",
                Is::Quiet => "quiet",
            };
            line["is"] = is.into();
        }
        if one.has_old_key {
            line["old_key"] = true.into();
        }
        line
    });
    each.collect()
}

/// The loop there is, and the one that's waiting to start. `band` gives the whole bars of that.
pub fn loops(
    now: Option<&Looping>,
    waiting: &[Waiting],
    band: impl Fn(Loops) -> Option<(Ticks, Ticks)>,
) -> Json {
    let mut said = json!({});
    if let Some(now) = now {
        said["now"] = json!({
            "from": now.from.quarters(),
            "to": now.to.quarters(),
            "on": now.is_on,
            "by": now.by.id(),
        });
        if let Some(by) = &now.switched_by {
            said["now"]["switched_by"] = by.id().into();
        }
    }
    let next = waiting.iter().find_map(|one| {
        let loops = one.acts.iter().find_map(|act| match act {
            Act::Loop(loops) if loops.starts() => Some(*loops),
            _ => None,
        });
        Some((one, band(loops?)?))
    });
    if let Some((one, (from, to))) = next {
        said["waiting"] = json!({
            "number": one.number,
            "from": from.quarters(),
            "to": to.quarters(),
            "who": one.who.id(),
        });
        if let Some(at) = one.lands {
            said["waiting"]["lands"] = place(at.song, at.running);
        }
    }
    said
}

/// The tracks that are soloed, each with who did it, and those that nothing is heard of because of it. Both are empty if
/// nothing is soloed.
pub fn solo(soloed: &[(Id, Who)], unheard: &[Id]) -> Json {
    let tracks = soloed.iter();
    let tracks = tracks.map(|(track, by)| json!({"track": track.to_string(), "by": by.id()}));
    let unheard = unheard.iter().map(|track| track.to_string());
    json!({"tracks": tracks.collect::<Vec<_>>(), "unheard": unheard.collect::<Vec<_>>()})
}

/// The next bars as they'll be heard.
pub fn bars(all: &[NextBar]) -> Json {
    let each = all.iter().map(|one| {
        let mut bar = json!({
            "bar": one.bar,
            "long": one.long.quarters(),
            "running": one.running.quarters(),
        });
        for (name, is) in [("goes", one.goes), ("waits", one.waits)] {
            if is {
                bar[name] = true.into();
            }
        }
        bar
    });
    each.collect()
}

/// `goes_round`: the song goes round some bars, or comes to them, so what's for a bar after them never comes until that's over.
pub fn waiting(all: &[Waiting], goes_round: bool) -> Json {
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
        } else if one.ends_first.is_some() {
            line["after_the_end"] = true.into();
        } else if goes_round && !one.held {
            line["not_while_looping"] = true.into();
        }
        if let Some(ends) = one.ramp_ends {
            line["ramp_ends"] = ends.quarters().into();
        }
        if !one.worked_out {
            line["worked_out"] = false.into();
        }
        if let Some(undo) = &one.undone_by {
            line["undone_by"] = json!({"number": undo.number, "who": undo.who.id()});
        }
        if !one.makes.is_empty() {
            line["makes"] = ids(&one.makes);
        }
        if one.is_cue {
            let does = one.acts.iter().filter_map(|act| match act {
                Act::Launch { clip } => Some(json!({"launch": clip.to_string()})),
                Act::Silence { track } => Some(json!({"stop": track.to_string()})),
                Act::Back { track: Some(track) } => Some(json!({"back": track.to_string()})),
                Act::Back { track: None } => Some(json!({"back": "all"})),
                _ => None,
            });
            let does: Vec<Json> = does.collect();
            if !does.is_empty() {
                line["does"] = does.into();
            }
        }
        line
    });
    each.collect()
}

/// What each track plays in place of its timeline. One that follows it isn't in the list.
pub fn plays(all: &[TrackPlays]) -> Json {
    let each = all.iter().filter_map(|one| {
        let at = one.told_at?.quarters();
        let track = one.track.to_string();
        Some(match &one.plays {
            OnTrack::Timeline => return None,
            OnTrack::Nothing { by } => {
                json!({"track": track, "by": by.id(), "at": at, "nothing": true})
            }
            OnTrack::Clip { clip, since, by } => {
                let mut line = json!({
                    "track": track,
                    "by": by.id(),
                    "at": at,
                    "clip": clip.to_string(),
                    "since": since.quarters(),
                });
                if one.is_gone {
                    line["gone"] = true.into();
                }
                line
            }
        })
    });
    each.collect()
}

/// The tracks that a player gives their notes, on the clip they play or on the song. `late`: what's written plays, because the
/// player's loop isn't ready.
pub fn given(all: &[TrackGiven]) -> Json {
    let each = all.iter().map(|one| {
        let mut said = json!({"track": one.track.to_string(), "player": one.player.to_string()});
        if one.is_late {
            said["late"] = true.into();
        }
        said
    });
    each.collect()
}

/// What of a player isn't heard: each track with the player that's heard there instead, and each setting it gives a value for with
/// how it is there.
pub type Unheard = (Id, Vec<(Id, Id)>, Vec<(Id, String, PlayersSetting)>);

/// How each player that's being heard is. `waiting`: its start is in the list of what's waiting. `by`: who started it, and nobody
/// if it's stopped. `late`: what it gives was asked for in time and isn't ready, so what's written plays. `why`: what its row says
/// of how it stopped, with `failed` if its code is at fault. One that's gone from the song while its removal waits has its `name`
/// and `track`. `left_out`: those that a file misses, all of them or only one of the bars its clip is in. `not_heard`: the tracks
/// and settings that another player is heard on `instead`. `not_moving`: the settings somebody gave back from it, or that a hand or
/// a ramp has (`held`), and whose that was. `took_back`: who stopped a setting's own player by giving its setting back.
pub fn players(
    all: &[(Id, PlayerIs)],
    unheard: &[Unheard],
    waiting: &[Waiting],
    left_out: &[LeftOut],
    [song, sound]: [&Records; 2],
) -> Json {
    let each = all.iter().map(|(player, is)| {
        let start = Act::StartPlayer { player: *player };
        let line = waiting.iter().find(|one| one.acts.contains(&start));
        let (state, by) = match is {
            PlayerIs::Running { by, .. } => ("running", Some(by)),
            _ if line.is_some() => ("waiting", line.map(|one| &one.who)),
            PlayerIs::Starting { by } => ("starting", Some(by)),
            PlayerIs::NotStarted | PlayerIs::Ended { .. } => ("stopped", None),
        };
        let mut said = json!({"player": player.to_string(), "state": state});
        if let Some(by) = by {
            said["by"] = by.id().into();
        }
        match is {
            PlayerIs::Running {
                in_loop: Some(one), ..
            } if matches!(one.plays, LoopPlays::Written | LoopPlays::WrittenBehind) => {
                said["late"] = true.into();
            }
            PlayerIs::Ended { how, .. } if state == "stopped" => {
                if let Some(why) = why_it_stopped(how) {
                    said["why"] = why.into();
                }
                if matches!(how, Ended::Failed { .. }) {
                    said["failed"] = true.into();
                }
                if let Ended::TookBack(who) = how {
                    said["took_back"] = who.id().into();
                }
            }
            _ => {}
        }
        if song.get(*player).is_none() {
            let name = |id: Id| sound.name(id).map(str::to_string);
            said["name"] = name(*player).unwrap_or_default().into();
            let on = sound.value(*player, "on").and_then(|on| on.id());
            let track = on.and_then(|on| sound.get(on)?.owner());
            if let Some(track) = track.and_then(name) {
                said["track"] = track.into();
            }
        }
        if let Some((_, tracks, settings)) = unheard.iter().find(|(id, ..)| id == player) {
            let set = |node: Id, setting: &str| json!({"set": node.to_string(), "field": format!("set.{setting}")});
            let mut not_heard: Vec<Json> = tracks
                .iter()
                .map(|(track, other)| json!({"track": track.to_string(), "instead": other.to_string()}))
                .collect();
            let mut not_moving = vec![];
            for (node, setting, is) in settings {
                let mut one = set(*node, setting);
                match is {
                    PlayersSetting::Other(other) => {
                        one["instead"] = other.to_string().into();
                        not_heard.push(one);
                    }
                    PlayersSetting::GivenBack { by } => {
                        one["by"] = by.id().into();
                        not_moving.push(one);
                    }
                    PlayersSetting::Held { by } => {
                        one["by"] = by.id().into();
                        one["held"] = true.into();
                        not_moving.push(one);
                    }
                    PlayersSetting::Heard | PlayersSetting::IsGone => {}
                }
            }
            if !not_heard.is_empty() {
                said["not_heard"] = not_heard.into();
            }
            if !not_moving.is_empty() {
                said["not_moving"] = not_moving.into();
            }
        }
        if let Some(one) = left_out.iter().find(|one| one.player == *player) {
            said["left_out"] = match one.between {
                Some((from, to)) => json!({"from": from.quarters(), "to": to.quarters()}),
                None => true.into(),
            };
        }
        said
    });
    each.collect()
}

/// What a stopped player's row says. Nothing if someone stopped it, or another took over.
fn why_it_stopped(how: &Ended) -> Option<String> {
    let sentence = |why: &str| format!("{}.", why.trim_end_matches('.'));
    Some(match how {
        // The person's own start says why it didn't. An agent is told, and its row only says "Stopped".
        Ended::DidntStart { busy, by, .. } if by.is_person() && *busy => {
            "Didn’t start: it took too long. The Mac may be busy.".into()
        }
        Ended::DidntStart { why, by, .. } if by.is_person() => {
            format!("Didn’t start: {}", sentence(why))
        }
        Ended::OutOfTime => {
            "Stopped: it ran out of time three loops in a row. The Mac may be busy.".into()
        }
        Ended::Late => "Stopped: it was late three loops in a row.".into(),
        Ended::Failed { why, .. } => format!("Failed: {}", sentence(why)),
        Ended::By(_) | Ended::TookBack(_) | Ended::TookOver(_) | Ended::DidntStart { .. } => {
            return None;
        }
    })
}

/// The settings that hands hold. Also those of a node that's gone from the song while its removal waits: a window that
/// still shows it draws the knob there.
pub fn moved(all: &[SettingTaken]) -> Json {
    let shown =
        (all.iter()).filter(|one| one.is_in_the_songs_unit || one.is_in_the_unit_it_went_with);
    let each = shown.filter_map(|one| {
        let (Taker::Hand { .. }, IsSet::Still(value)) = (&one.line.by, &one.is) else {
            return None;
        };
        let now = match value {
            Value::Number(x) => json!(x),
            Value::Whole(n) => json!(n),
            Value::Switch(on) => json!(on),
            Value::Text(text) => json!(&**text),
            Value::Time(_) | Value::Id(_) => return None, // no setting that can be moved holds these
        };
        Some(json!({
            "set": one.node.to_string(),
            "field": format!("set.{}", one.setting),
            "now": now,
            "by": one.line.who.id(),
            "does": "hand",
            "on": one.is_moving,
            "back": if one.has_curve { "curve" } else { "song" },
        }))
    });
    each.collect()
}

/// The settings that a hand, a ramp or a player has taken from the song and that have a way back: to their automation, or
/// without any to what the song holds. A hand's turn of one without automation is in the song, so it has none, unless somebody has
/// set another number since. `coming`: those that go back to their automation by themselves.
pub fn taken(all: &[SettingTaken], coming: &[ComesBack]) -> Json {
    let shown = all.iter().filter(|one| one.is_in_the_songs_unit);
    let each = shown.filter_map(|one| {
        let mut said = json!({
            "set": one.node.to_string(),
            "field": format!("set.{}", one.setting),
            "by": one.line.who.id(),
            "back": if one.has_curve { "curve" } else { "song" },
        });
        if let Some(in_a_file) = one.in_a_file {
            said["file"] = match in_a_file {
                InAFile::Curve => "curve",
                InAFile::Stored => "song",
            }
            .into();
        }
        let mut coming = coming.iter();
        if let Some(it) = coming.find(|it| (it.node, &it.setting) == (one.node, &one.setting)) {
            said["comes_back"] = match it.at {
                Some(at) => json!({"at": at.song.quarters()}),
                None => json!({}),
            };
        }
        match &one.line.by {
            Taker::Hand { on, .. } => {
                if !one.has_curve && one.in_a_file.is_none() {
                    return None;
                }
                said["does"] = "hand".into();
                said["on"] = on.is_some().into();
            }
            // By when it's there, a window can tell for itself whether it still runs.
            Taker::Ramp { to, .. } => {
                said["does"] = "ramp".into();
                said["ends"] = to.0.quarters().into();
            }
            Taker::Player { player } => {
                said["does"] = "player".into();
                said["player"] = player.to_string().into();
            }
            // Without the player, it's where one left it.
            Taker::Left { .. } => said["does"] = "player".into(),
        }
        Some(said)
    });
    each.collect()
}

/// Whether knob moves are recorded, whose they are, and which settings are written now. Nothing while it's off.
pub fn recording(now: Option<&Recording>) -> Json {
    let Some(now) = now else {
        return Json::Null;
    };
    let writing = now.writing.iter().map(|one| {
        let mut said = json!({
            "set": one.node.to_string(),
            "field": format!("set.{}", one.setting),
            "from": one.from.quarters(),
            "on": one.is_held,
        });
        if let Some(clip) = one.clip {
            said["in"] = clip.to_string().into();
        }
        said
    });
    json!({"by": now.who.id(), "writing": writing.collect::<Vec<_>>()})
}

/// Those with a higher `id` than any there was.
fn new_lines(now: &Json, before: &Json) -> Vec<Json> {
    let all = |lines: &Json| lines.as_array().cloned().unwrap_or_default();
    let id = |one: &Json| one["id"].as_u64();
    let last = all(before).last().and_then(id);
    all(now).into_iter().filter(|one| id(one) > last).collect()
}

/// The lines for History that are no change to the song.
pub fn beside(all: &Beside) -> Json {
    let each = all.lines().filter_map(|(id, line)| {
        let rack = match &line.did {
            Did::SavedRack(rack) => rack,
            // The change that did it has a line already.
            Did::OpenedVersion { .. } => return None,
        };
        let mut said = json!({
            "id": id,
            "by": line.who.id(),
            "after": line.after,
            "date": line.date,
            "saved_rack": rack,
        });
        if let Some(name) = &line.name {
            said["name"] = name.as_str().into();
        }
        Some(said)
    });
    each.collect()
}

/// So many things that one time of turning automation back on ended are named, and as many that it left alone.
const NAMED: usize = 20;

/// Each time automation was turned back on, and what that ended or left alone.
pub fn turned_on<'a>(all: impl Iterator<Item = &'a TurnedOn>) -> Json {
    let of = |node: Id, setting: &str, by: &Who| json!({"set": node.to_string(), "field": format!("set.{setting}"), "by": by.id()});
    let each = all.map(|one| {
        let ended = one.ended.iter().take(NAMED).map(|ended| {
            let mut said = of(ended.node, &ended.setting, &ended.who);
            said["was"] = if ended.is_player { "player" } else { "ramp" }.into();
            said
        });
        let left = one.left.iter().take(NAMED);
        let left = left.map(|((node, setting), by)| of(*node, setting, by));
        let mut said = json!({
            "id": one.id,
            "by": one.who.id(),
            "after": one.after,
            "ended": ended.collect::<Json>(),
            "left": left.collect::<Json>(),
        });
        if let Some(track) = one.track {
            said["track"] = track.to_string().into();
        }
        let more = one.ended.iter().skip(NAMED);
        let players = more.clone().filter(|ended| ended.is_player).count();
        if more.len() > 0 {
            said["more_ended"] = json!({"ramps": more.len() - players, "players": players});
        }
        if one.left.len() > NAMED {
            said["more_left"] = (one.left.len() - NAMED).into();
        }
        said
    });
    each.collect()
}

/// What has moved the tempo away from the song's own, and `null` while nothing has. What's heard is with the place.
pub fn tempo_taken(taken: Option<&TempoTaken>) -> Json {
    let Some(taken) = taken else {
        return Json::Null;
    };
    let short = |bpm: f64| (bpm * 100.0).round() / 100.0;
    let by = taken.who.id();
    match taken.by {
        // Where a hand has it is what's heard, which the place says. So a drag doesn't send this at every step.
        TempoBy::Hand { on, .. } => json!({"by": by, "does": "hand", "on": on}),
        TempoBy::Ramp { to: (ends, to), .. } => {
            json!({"by": by, "does": "ramp", "to": short(to), "ends": ends.quarters()})
        }
        TempoBy::Macro { node, .. } => {
            json!({"by": by, "does": "macro", "node": node.to_string()})
        }
    }
}

pub fn playback(now: &Playback) -> Json {
    let mut said = json!({
        "playing": now.is_playing,
        "turn": now.turn,
        "place": where_it_is(now),
        "unheard": now.unheard,
        "heard": now.is_heard,
    });
    if now.is_playing {
        if let Some(by) = &now.by {
            said["by"] = by.id().into();
        }
    } else if let Some(who) = &now.stopped_by {
        said["stopped_by"] = who.id().into();
    } else if now.has_ended {
        said["stopped"] = "ended".into();
    }
    said
}

pub fn saving(now: &Saving) -> Json {
    match now {
        Saving::Never => json!({"saving": "never"}),
        Saving::Yes => json!({"saving": "yes"}),
        Saving::Failing(why) => json!({"saving": "failing", "why": why}),
    }
}

/// What's wrong with a song that's open all the same. What a window has no words of its own for isn't here.
pub fn troubles(all: &[Trouble]) -> Json {
    let each = all.iter().filter_map(|trouble| {
        Some(match trouble {
            Trouble::EndLost { after: None } => json!({"what": "end_lost"}),
            Trouble::EndLost { after: Some(at) } => json!({"what": "end_lost", "after": at}),
            Trouble::HistoryLost => json!({"what": "history_lost"}),
            Trouble::OldestLost => json!({"what": "oldest_lost"}),
            Trouble::CantTellWhoHasIt => json!({"what": "cant_tell_who_has_it"}),
            Trouble::NearlyFull => json!({"what": "nearly_full"}),
            Trouble::NotRemembered => json!({"what": "not_remembered"}),
            Trouble::Passing | Trouble::Other => return None,
        })
    });
    each.collect()
}

/// The nodes that failed while they played and are still switched off because of it.
pub fn failed(all: &[Failed]) -> Json {
    let each = all.iter();
    each.map(|one| json!({ "node": one.node.to_string(), "nth": one.nth }))
        .collect()
}

/// Whether the Mac can hardly keep up with the song. Null while it can.
pub fn busy(now: Option<&Busy>) -> Json {
    now.map_or(
        Json::Null,
        |now| json!({ "how": now.how.word(), "tracks": ids(&now.tracks) }),
    )
}

pub fn volume(now: &Volume) -> Json {
    // In hundredths, as an f32 would have a long tail of digits.
    let db = now.db.map(|db| (f64::from(db) * 100.0).round() / 100.0);
    let mut said = json!({ "db": db.map_or(Json::from(OFF), Json::from) });
    for (name, is_so) in [
        ("moved", now.was_moved),
        ("muted", now.is_muted),
        ("no_sound", now.has_no_sound),
    ] {
        if is_so {
            said[name] = true.into();
        }
    }
    said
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

/// On the connection for what can be dropped.
pub fn place_now(
    now: &Playback,
    levels: &Map<String, Json>,
    readings: Option<[&Map<String, Json>; 2]>,
    clipped: u64,
    loud: Option<f64>,
    settings: &SettingsNow,
) -> Vec<u8> {
    let place = where_it_is(now);
    let mut said = json!({
        "is": "place",
        "turn": now.turn,
        "place": place,
        "levels": levels,
        "clipped": clipped,
        "moving": settings.moving,
        "movers": settings.movers,
        "waits": settings.waits,
    });
    if let Some(loud) = loud {
        said["loud"] = ((loud * 10.0).round() / 10.0).into();
    }
    if let Some([readings, swings]) = readings {
        (said["readings"], said["swings"]) = (json!(readings), json!(swings));
    }
    text(&said)
}

/// The settings that sound at another value than the song's, but for those a hand has, and what waits to be set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsNow {
    /// `{"n5": {"cutoff": 812.3}}`, each in its own unit.
    pub moving: Map<String, Json>,
    /// What has each of those: `{"n5": {"cutoff": {"does": "curve"}}}`. One that isn't here isn't known.
    pub movers: Map<String, Json>,
    /// What isn't a number, a tempo, how far a macro moves the tempo, and the song's end, with what's heard and the next edit that sets it to
    /// something else:
    /// `{"n7": {"set.mute": {"is": false, "next": {"change": 412, "to": true}}}}`.
    pub waits: Map<String, Json>,
}

impl SettingsNow {
    /// Whoever isn't one of the `people` isn't named: a window couldn't say who that is.
    pub fn new(all: &[Moving], waits: &[Waits], people: &[Someone]) -> SettingsNow {
        let mut now = SettingsNow::default();
        for one in waits {
            let of = now.waits.entry(one.id.to_string());
            of.or_insert_with(|| json!({}))[&one.field] = json!({
                "is": one.is.as_ref().map(as_json),
                "next": {"change": one.edit, "to": one.to.as_ref().map(as_json)},
            });
        }
        for one in all {
            let node = one.node.to_string();
            // As short as it's written, and not with the digits it gets by being made longer.
            let is: f64 = one.is.to_string().parse().unwrap_or(f64::from(one.is));
            if let Some(by) = &one.by {
                let of = now.movers.entry(node.clone()).or_insert_with(|| json!({}));
                let mut said = mover(by, people);
                if let Some(next) = one.next {
                    said["next"] = json!({"change": next.edit});
                    if let Some(to) = next.to {
                        said["next"]["to"] = json!(to);
                    }
                }
                of[&one.setting] = said;
            }
            let of = now.moving.entry(node).or_insert_with(|| json!({}));
            of[&one.setting] = is.into();
        }
        now
    }
}

/// A switch, a choice, a number or a time, in quarter notes.
fn as_json(value: &Value) -> Json {
    match value {
        Value::Time(at) => json!(at.quarters()),
        Value::Switch(on) => json!(on),
        Value::Number(x) => json!(x),
        other => json!(other.text()),
    }
}

fn mover(by: &Mover, people: &[Someone]) -> Json {
    let (mut said, who) = match by {
        Mover::Curve => return json!({"does": "curve"}),
        Mover::Waits => return json!({"does": "waits"}),
        Mover::Player { player, who } => {
            let said = json!({"does": "player", "player": player.to_string()});
            (said, who)
        }
        Mover::Ramp { who, on_its_way } => {
            let mut said = json!({"does": "ramp", "on": on_its_way.is_some()});
            if let Some((to, ends)) = on_its_way {
                said["to"] = json!(to);
                said["ends"] = json!(ends.quarters());
            }
            (said, who)
        }
    };
    if people.iter().any(|one| one.id == who.id()) {
        said["by"] = who.id().into();
    }
    said
}

/// `{"t10": [0.41, 0.38]}`, without those under -80 dB, which nobody hears.
pub fn levels(all: &[(Id, [f32; 2])]) -> Map<String, Json> {
    let short = |x: f32| (f64::from(x) * 10_000.0).round() / 10_000.0;
    let all = all.iter().map(|(id, sides)| (id, sides.map(short)));
    let heard = all.filter(|(_, sides)| *sides != [0.0; 2]);
    heard
        .map(|(id, sides)| (id.to_string(), json!(sides)))
        .collect()
}

/// `{"n12": {"turned_down": [0.4, 2.1]}}`, to a tenth.
pub fn readings(all: &[Reading]) -> Map<String, Json> {
    // Without the last part a number just under 0 would be "-0.0".
    by_node(all, |x| (x * 10.0).round() / 10.0 + 0.0)
}

/// `{"n5": {"cutoff": [640.2, 2210]}}`, to four digits, and at most four behind the point: a cutoff has thousands, and a
/// length in beats can be 0.0625.
pub fn swings(all: &[Reading]) -> Map<String, Json> {
    by_node(all, |x| {
        let digits = x.abs().max(0.1).log10().floor() as i32;
        let each = 10f64.powi(3 - digits);
        (x * each).round() / each + 0.0
    })
}

fn by_node(all: &[Reading], short: impl Fn(f64) -> f64) -> Map<String, Json> {
    let mut said = Map::new();
    for (node, id, span) in all {
        let node = said.entry(node.to_string()).or_insert_with(|| json!({}));
        node[*id] = json!(span.map(|x| short(x.into())));
    }
    said
}

/// The place, when the song goes back from there and to where, and a moved tempo.
fn where_it_is(now: &Playback) -> Json {
    let mut said = place(now.at, now.running);
    if let Some((running, to)) = now.back {
        said["back"] = place(to, running);
    }
    if let Some(tempo) = now.tempo {
        said["tempo"] = ((tempo * 100.0).round() / 100.0).into();
    }
    said
}

/// In quarter notes.
fn place(at: Ticks, running: Ticks) -> Json {
    json!({"at": at.quarters(), "running": running.quarters()})
}

fn ids(all: &[Id]) -> Json {
    all.iter().map(Id::to_string).collect()
}

/// What became of a request. It doesn't print itself, because the address for agents can be in it.
#[derive(Clone)]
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
        }
        if !new.is_empty() {
            let ids = new.iter().map(|(name, id)| (name.clone(), id.to_string()));
            by_itself["ids"] = ids.collect();
        }
        Answer {
            ask,
            number,
            by_itself,
        }
    }

    /// What the edit did beside its facts, if there's anything to say.
    pub fn that_did(mut self, told: &Told) -> Answer {
        let outcome = outcome(told);
        if !outcome.is_empty() {
            self.by_itself["outcome"] = outcome.into();
        }
        self
    }

    /// Which of the window's steps was refused, counted from 0.
    pub fn at_step(mut self, step: Option<usize>) -> Answer {
        if let Some(step) = step {
            self.by_itself["step"] = step.into();
        }
        self
    }

    /// What a keep does, or would do. `number`: the change it made, if it was done.
    pub fn kept(ask: u64, number: Option<u64>, kept: Json) -> Answer {
        let mut answer = Answer::done(ask, number, &MadeUp::new());
        answer.by_itself["keep"] = kept;
        answer
    }

    /// A note was tried. `silent`: why nobody hears it, if that's known.
    pub fn tried(ask: u64, silent: Option<Silent>) -> Answer {
        let mut answer = Answer::done(ask, None, &MadeUp::new());
        if let Some(silent) = silent {
            answer.by_itself["silent"] = silent.word().into();
        }
        answer
    }

    /// A sound from a folder that couldn't be read.
    pub fn not_heard(ask: u64, why: &NotHeard) -> Answer {
        Answer::no(ask, plain(ask, &why.wrong, why.fix.as_deref()))
    }

    /// What was recorded, once it's off. The number is of a change that undoes all of it, which can be one that windows have already.
    pub fn recorded(ask: u64, over: &RecordingOver) -> Answer {
        let mut answer = Answer::done(ask, over.number, &MadeUp::new());
        let each = over.recorded.iter().map(|one| {
            let parts = one.stretches.iter();
            let parts = parts
                .map(|(from, until)| json!({"from": from.quarters(), "until": until.quarters()}));
            let mut said = json!({
                "set": one.node.to_string(),
                "field": format!("set.{}", one.setting),
                "parts": parts.collect::<Vec<_>>(),
            });
            if let Some(clip) = one.clip {
                said["in"] = clip.to_string().into();
            }
            if one.is_first {
                said["first"] = true.into();
            }
            said
        });
        answer.by_itself["recorded"] = each.collect();
        answer
    }

    /// What "Stop agents" ended. It made a change in the song if there were edits to take back.
    pub fn stopped(ask: u64, stopped: &StoppedAgents) -> Answer {
        let mut answer = Answer::done(ask, stopped.undo, &MadeUp::new());
        answer.by_itself["stopped"] = json!({
            "cancelled": stopped.cancelled.len(),
            "ramps": stopped.ramps,
            "players": stopped.players.len(),
            "stays": stopped.stays,
        });
        answer
    }

    /// Why nothing was kept, or wouldn't be. `field`: the one of the box that it's about.
    pub fn not_kept(ask: u64, wrong: &str, field: Option<&str>) -> Answer {
        let mut refused = plain(ask, wrong, None);
        if let Some(field) = field {
            refused["field"] = field.into();
        }
        Answer::no(ask, refused)
    }

    fn no(ask: u64, by_itself: Json) -> Answer {
        Answer {
            ask,
            number: None,
            by_itself,
        }
    }

    pub fn address(ask: u64, at: &Address) -> Answer {
        let mut by_itself = json!({"is": "answer", "ask": ask, "address": at.address, "key": at.key, "instructions": at.instructions});
        if at.was_damaged {
            by_itself["new_key"] = true.into();
        }
        if let Some(made) = at.made {
            by_itself["made"] = made.into();
        }
        Answer::no(ask, by_itself)
    }

    /// What a search for `asked` found, the best first. `more`: how many others there are.
    pub fn found(ask: u64, asked: &str, items: &[&Item], more: usize) -> Answer {
        let found = items.iter().map(|item| {
            let mut one = json!({"is": item.is.kind(), "id": item.id, "name": item.name});
            if !item.about.is_empty() {
                one["about"] = item.about.as_str().into();
            }
            let by = item.found_by(asked);
            if !by.is_empty() {
                one["by"] = by.into();
            }
            one
        });
        let found: Vec<Json> = found.collect();
        Answer::no(
            ask,
            json!({"is": "answer", "ask": ask, "found": found, "more": more}),
        )
    }

    /// A page of History: see [`crate::older`].
    pub fn older(ask: u64, page: Json) -> Answer {
        Answer::no(ask, json!({"is": "answer", "ask": ask, "older": page}))
    }

    pub fn songs(ask: u64, went: &SongsWent) -> Answer {
        let by_itself = match went {
            SongsWent::Listed(all) => {
                let all = all.iter().map(|(name, is_open)| match is_open {
                    true => json!({"name": name, "open": true}),
                    false => json!({ "name": name }),
                });
                json!({"is": "answer", "ask": ask, "songs": all.collect::<Vec<_>>()})
            }
            SongsWent::Recent { songs, save_in } => {
                let songs = songs
                    .iter()
                    .map(|one| json!({"song": one.number, "name": one.name, "in": one.lies_in}));
                let mut recent = json!({"songs": songs.collect::<Vec<_>>()});
                if let Some((number, name)) = save_in {
                    recent["save_in"] = json!({"save_in": number, "name": name});
                }
                json!({"is": "answer", "ask": ask, "recent_songs": recent})
            }
            SongsWent::FreeName { name, lies_in } => {
                let free = json!({"name": name, "in": lies_in});
                json!({"is": "answer", "ask": ask, "free_name": free})
            }
            SongsWent::CantOpen { wrong, why } => {
                json!({"is": "refused", "ask": ask, "wrong": wrong, "why": why})
            }
            SongsWent::SavedAs { song, left_out } => {
                let mut answer = json!({"is": "answer", "ask": ask, "song": song});
                if !left_out.is_empty() {
                    answer["left_out"] = left_out.clone().into();
                }
                answer
            }
            SongsWent::Exports(number) => {
                json!({"is": "answer", "ask": ask, "export": number})
            }
            SongsWent::NoSuchFolder => {
                let wrong = "That folder isn't known any more";
                let mut refused = plain(ask, wrong, Some("Choose it again"));
                refused["why"] = why(Why::NotThere).into();
                refused["field"] = "folder".into();
                refused
            }
            SongsWent::Made {
                sample,
                number,
                notes,
            } => {
                let mut made = json!({"is": "answer", "ask": ask, "number": number, "sample": sample.to_string()});
                if !notes.is_empty() {
                    made["notes"] = notes.clone().into();
                }
                made
            }
            SongsWent::Saved(went) => racks::saved(ask, went),
            SongsWent::Version { version, same } => {
                let mut answer = json!({"is": "answer", "ask": ask, "version": version});
                if *same {
                    answer["same"] = true.into();
                }
                answer
            }
            SongsWent::OpenedVersion { change, made } => {
                let mut answer = json!({"is": "answer", "ask": ask, "change": change});
                if let Some(made) = made {
                    answer["made_version"] = (*made).into();
                }
                answer
            }
            SongsWent::NotDone { wrong, fix } => plain(ask, wrong, Some(fix)),
            SongsWent::NotRenamed { wrong, fix, beside } => {
                let mut refused = plain(ask, wrong, Some(fix));
                refused["field"] = "name".into();
                if let Some(beside) = beside {
                    refused["beside"] = (*beside).into();
                }
                refused
            }
            SongsWent::Shown | SongsWent::Done => json!({"is": "answer", "ask": ask}),
            SongsWent::NewKey(at) => return Answer::address(ask, at),
            SongsWent::Refused { wrong, field } => {
                let mut refused = json!({"is": "refused", "ask": ask, "wrong": wrong});
                if let Some(field) = field {
                    refused["field"] = (*field).into();
                }
                refused
            }
        };
        Answer::no(ask, by_itself)
    }

    /// `you`: the person at this Mac.
    pub fn refused(ask: u64, why: &Refused, new: &MadeUp, you: &Who, people: &[Someone]) -> Answer {
        let refusal = match why {
            Refused::Song(refusal) => whole_refusal(ask, refusal, new, you, people),
            Refused::Stage { wrong, fix } => plain(ask, wrong, Some(fix)),
            // A person's own loop always goes before.
            Refused::PersonsLoop { .. } => plain(ask, &why.to_string(), None),
        };
        Answer::no(ask, refusal)
    }

    /// The change that the person's next undo tries, when this one of theirs couldn't be undone.
    pub fn before(mut self, before: Option<u64>) -> Answer {
        if let Some(before) = before {
            self.by_itself["before"] = before.into();
        }
        self
    }

    /// Like a refusal of the song's, for what it would take.
    pub fn not_here(ask: u64, not: &sounds::Not, new: &MadeUp) -> Answer {
        let mut refused = plain(ask, &not.wrong, Some(not.fix));
        refused["why"] = why(not.why).into();
        if let Some(id) = not.id {
            refused["id"] = called(id, new).into();
        }
        if let Some(name) = &not.name {
            refused["name"] = name.as_str().into();
        }
        Answer::no(ask, refused)
    }

    pub fn wrong(ask: u64, Wrong { wrong, fix }: &Wrong) -> Answer {
        Answer::no(ask, plain(ask, wrong, Some(fix)))
    }

    /// The export that was to be stopped is on no list.
    pub fn no_such_export(ask: u64) -> Answer {
        Answer::not_there(ask, "That export isn't there any more")
    }

    /// Another measurement has taken the place of the one that was to be stopped, or another song is open.
    pub fn no_such_measurement(ask: u64) -> Answer {
        Answer::not_there(ask, "That measurement isn't there any more")
    }

    fn not_there(ask: u64, wrong: &str) -> Answer {
        let mut refused = plain(ask, wrong, None);
        refused["why"] = why(Why::NotThere).into();
        Answer::no(ask, refused)
    }

    /// The number of the measurement that was begun.
    pub fn measures(ask: u64, number: u64) -> Answer {
        Answer::no(
            ask,
            json!({"is": "answer", "ask": ask, "measuring": number}),
        )
    }

    /// For what only has one sentence to say.
    pub fn cannot(ask: u64, why: &str) -> Answer {
        Answer::no(ask, plain(ask, why, None))
    }

    pub fn text(&self) -> Vec<u8> {
        text(&self.by_itself)
    }
}

/// As data, with only what isn't empty. What's new and what's gone is in the change already.
fn outcome(told: &Told) -> Map<String, Json> {
    let Told {
        outcome,
        no_place,
        came_back,
        turned_down,
    } = told;
    let mut out = Map::new();
    let mut put = |field: &str, all: Vec<Json>| {
        if !all.is_empty() {
            out.insert(field.into(), all.into());
        }
    };
    let text = |id: &Id| id.to_string();
    let ids = |all: &[Id]| all.iter().map(|id| text(id).into()).collect::<Vec<Json>>();
    let boxes = outcome.boxes.iter();
    let boxes = boxes.map(|(around, node)| json!({"box": text(around), "round": text(node)}));
    put("boxes", boxes.collect());
    put("silent", ids(&outcome.silent));
    put("unheard", ids(&outcome.unheard));
    put("go_nowhere", ids(&outcome.go_nowhere));
    put("lost_trigger", ids(&outcome.lost_trigger));
    put("move_nothing", ids(&outcome.move_nothing));
    let cleared = outcome.cleared.iter().map(|one| match one.setting {
        Some(setting) => json!({"id": text(&one.id), "setting": setting}),
        None => json!({"id": text(&one.id)}),
    });
    put("cleared", cleared.collect());
    let copied = outcome.copied.iter();
    let copied = copied.map(|(id, copy)| json!({"id": text(id), "copy": text(copy)}));
    put("copied", copied.collect());
    put("left_out", ids(&outcome.left_out));
    let past_end = outcome.past_end.iter();
    let past_end = past_end
        .map(|one| json!({"id": text(&one.clip), "notes": one.notes, "points": one.points}));
    put("past_end", past_end.collect());
    for (field, all) in [("no_place", no_place), ("came_back", came_back)] {
        let all = all.iter();
        let all = all.map(|(node, setting)| json!({"node": text(node), "setting": setting}));
        put(field, all.collect());
    }
    let turned_down = turned_down.iter();
    let turned_down = turned_down.map(|(id, by)| json!({"id": text(id), "by": by}));
    put("turned_down", turned_down.collect());
    let automated = outcome.automated.iter().map(|one| {
        let mut all = json!({"curve": text(&one.curve)});
        if let Some(covers) = &one.covers {
            all["covers"] = text(covers).into();
        }
        all
    });
    put("automated", automated.collect());
    let unautomated = outcome.unautomated.iter().map(|one| {
        let mut all = json!({"node": text(&one.of.node), "setting": one.of.setting});
        for (field, id) in [("in", &one.of.clip), ("follows", &one.follows)] {
            if let Some(id) = id {
                all[field] = text(id).into();
            }
        }
        all
    });
    put("unautomated", unautomated.collect());
    out
}

pub(crate) fn plain(ask: u64, wrong: &str, fix: Option<&str>) -> Json {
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

/// Something new was never there, so the window only knows its own name for it.
fn called(id: Id, new: &MadeUp) -> String {
    let made_up = new.iter().find(|(_, new)| **new == id);
    made_up.map_or(id.to_string(), |(name, _)| name.clone())
}

/// What's wrong and what to do about it, as a person is told: without a change's number, which they never see, and without
/// what only means something to an agent. Who did it and what it was stay in the `causes`.
fn for_a_person<'a>(
    refusal: &'a Refusal,
    you: &Who,
    people: &[Someone],
) -> (String, Option<&'a str>) {
    let fix = refusal.fix.as_str();
    if fix == song::TOO_OLD {
        return ("It's too old to undo".into(), Some(fix));
    }
    let has = who_has(refusal, you, people);
    let since = |did: &str, was_done: String| match &has {
        Some(who) => format!("{who} {did} since"),
        None => format!("{was_done} since"),
    };
    let wrong = match refusal.why {
        Why::ChangedSince => since("changed it", "It has been changed".into()),
        Why::GoneSince => {
            // Such as the track of the clip that would come back.
            let other = refusal.causes.first().filter(|one| one.id != refusal.id);
            match other.and_then(|one| one.name.as_deref()) {
                Some(name) => since(
                    &format!("removed {name}"),
                    format!("{name} has been removed"),
                ),
                None => since("removed it", "It has been removed".into()),
            }
        }
        Why::AddedToSince => since(
            "added or connected something to it",
            "Something has been added or connected to it".into(),
        ),
        Why::AlreadyUndone => "It's already undone".into(),
        _ => return (refusal.wrong.clone(), fix_for_a_person(refusal.why, fix)),
    };
    (wrong, None)
}

/// What to do about it, without what only means something to an agent, or a change's number.
fn fix_for_a_person(why: Why, fix: &str) -> Option<&str> {
    if why == Why::Loop {
        // The window shows where it goes round.
        return Some("Nothing was changed");
    }
    let fix = Some(fix).filter(|fix| !fix.starts_with(song::UNDO_CHANGE));
    fix.map(|fix| fix.strip_suffix(song::IN_THE_SAME_EDIT).unwrap_or(fix))
}

/// "You have" or "Juniper has", if one person the window knows made all that's in the way.
fn who_has(refusal: &Refusal, you: &Who, people: &[Someone]) -> Option<String> {
    if refusal.causes_in_all as usize > refusal.causes.len() {
        return None;
    }
    let mut all = { refusal.causes.iter() }.map(|cause| Some(known_as(cause.who.as_ref()?, you)));
    let first = all.next()??;
    if !all.all(|one| one.as_ref() == Some(&first)) {
        return None;
    }
    if first == you.id().to_string() {
        return Some("You have".into());
    }
    let one = people.iter().find(|one| one.id == first)?;
    Some(format!("{} has", one.name))
}

/// The window only knows the person at this Mac by the id they have now.
fn known_as(who: &Who, you: &Who) -> String {
    let own = who.counts_as(you);
    if own { you } else { who }.id().to_string()
}

fn whole_refusal(ask: u64, refusal: &Refusal, new: &MadeUp, you: &Who, people: &[Someone]) -> Json {
    let called = |id| called(id, new);
    let (wrong, fix) = for_a_person(refusal, you, people);
    let mut refused = plain(ask, &wrong, fix);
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
        let who = cause.who.as_ref().map(|who| known_as(who, you));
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

/// Every node the song can have, with its words from the node itself and its ranges as the song keeps them. And every note
/// tool, all of it from the tool itself. After the sounds that are one node come those that have a file, `ready`.
pub fn node_list(nodes: &Nodes, ready: &[Ready]) -> Vec<u8> {
    let said = Found::every_node();
    let all = nodes.all().iter().filter_map(|node| {
        let def = describe::find(node.id)?;
        let mut about = about_node(node, def);
        let said = said.iter().find(|said| said.id == node.id);
        if let Some(words) = said.and_then(|said| sounds::add_words(said)) {
            about["add"] = words.into();
        }
        Some(about)
    });
    let tools = note_tools().iter().map(about_tool);
    let sounds = SOUNDS.iter().map(about_sound);
    let sounds = sounds.chain(ready.iter().map(about_ready));
    text(&json!({
        "is": "nodes",
        "nodes": all.collect::<Json>(),
        "note_tools": tools.collect::<Json>(),
        "sounds": sounds.collect::<Json>(),
    }))
}

fn about_sound(sound: &Sound) -> Json {
    let sort = match sound.sort {
        Sort::Instrument => "instrument",
        Sort::Drum => "drum",
        Sort::Effect => "effect",
    };
    json!({"id": sound.id, "name": sound.name, "about": sound.about, "sort": sort})
}

fn about_ready(sound: &Ready) -> Json {
    json!({"id": sound.id, "name": sound.name, "about": sound.short, "sort": sound.sort.word()})
}

fn about_tool(tool: &NoteTool) -> Json {
    let settings = tool.settings.iter().map(|setting| {
        let unit = unit_of(setting).unwrap_or(Unit::Count);
        // Nothing glides between two values of a tool. That also keeps a knob on whole numbers, so only a tool that takes
        // others gets a scale to move along.
        let moves = match setting.holds {
            Hold::Number { .. } => unit.moves(),
            _ => Moves::Never,
        };
        let mut about = json!({
            "id": setting.id,
            "name": setting.name,
            "help": setting.help,
            "unit": unit.word(),
            "moves": self::moves(moves),
            "fast": false,
            "automates": false,
        });
        put_values(&mut about, setting.holds, Some(&setting.start));
        about
    });
    let mut about = json!({
        "id": tool.id,
        "name": tool.name,
        "about": tool.help,
        "pitch": tool.changes_pitch,
        "settings": settings.collect::<Json>(),
    });
    if let Some(main) = tool.amount {
        about["main"] = main.into();
    }
    if let Some(grid) = tool.settings.iter().find(|setting| setting.is_the_grid) {
        about["grid"] = grid.id.into();
    }
    about
}

/// A tool only says how its unit is written. Nothing if the window has no such unit.
fn unit_of(setting: &ToolSetting) -> Option<Unit> {
    match (setting.holds, setting.unit) {
        (Hold::Choice(_), _) => Some(Unit::Choice),
        (Hold::Switch, _) => Some(Unit::Switch),
        (_, "") => Some(Unit::Count),
        (_, "%") => Some(Unit::Percent),
        (_, "st") => Some(Unit::Semitones),
        _ => None,
    }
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
    if !def.shows.is_empty() {
        let shows = def.shows.iter().map(|show| {
            json!({
                "id": show.id,
                "help": show.help,
                "unit": show.unit.word(),
                "low": show.lowest,
                "high": show.highest,
            })
        });
        about["shows"] = shows.collect();
    }
    about
}

/// Nothing automates what's in a list.
fn settings(all: &[song::Setting], defs: &[describe::Setting], automate: bool) -> Json {
    let each = all.iter().zip(defs).map(|(setting, def)| {
        let mut about = json!({
            "id": setting.id,
            "name": name_of_setting(setting),
            "help": def.help,
            "unit": def.unit.word(),
            "moves": moves(def.unit.moves()),
            "fast": setting.fast,
            "automates": automate && setting.can_be_automated(),
        });
        put_values(&mut about, setting.holds, setting.start.as_ref());
        // What's in a list can't be moved.
        if let Some(Hold::Number { low, high }) = setting.amount.filter(|_| automate) {
            about["amount"] = json!({ "low": low, "high": high });
        }
        about
    });
    each.collect()
}

/// What a setting can be, and where it starts.
fn put_values(about: &mut Json, holds: Hold, start: Option<&Value>) {
    match holds {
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
    let start = start.and_then(|start| match start {
        Value::Number(x) => Some(json!(x)),
        Value::Whole(n) => Some(json!(n)),
        Value::Text(text) => Some(json!(&**text)),
        Value::Switch(on) => Some(json!(on)),
        Value::Time(_) | Value::Id(_) => None,
    });
    if let Some(start) = start {
        about["start"] = start;
    }
}

fn moves(moves: Moves) -> &'static str {
    match moves {
        Moves::BySemitones => "semitones",
        Moves::ByTimes => "times",
        Moves::Evenly => "evenly",
        Moves::Never => "never",
    }
}

pub(crate) fn text(message: &Json) -> Vec<u8> {
    let mut out = vec![];
    put(&mut out, message);
    out
}

fn put(out: &mut Vec<u8>, json: &Json) {
    serde_json::to_writer(out, json).expect("memory takes everything");
}

/// Each example in messages/ is what's really written, as JSON: only the spaces are for people.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::exports::{self, Apart, Export, ExportIs};
    use crate::measuring::{
        self, Broke, Clash, End, FoundPush, Measured, Measurement, MeasurementIs, ToMeasure,
    };
    use crate::{HowBusy, RecentSong};
    use nodes as _;
    use song::saving::BesideLine;
    use song::saving::text::Reader;
    use song::{
        Automated, By, Cleared, CurveOf, Kind, NodeInfo, Outcome, PastEnd, Scale, Setting, Step,
        Unautomated, Who, Written,
    };
    use stage::{
        Ask, EndedByIt, Place, Recorded, Stage, Things, ToKeep, UndoneBy, When, WhichBars, Writing,
    };
    use std::collections::BTreeSet;

    fn example(name: &str) -> Json {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    fn json(text: Vec<u8>) -> Json {
        serde_json::from_slice(&text).expect("it's JSON")
    }

    /// Which fields there are, and what sort of thing each holds. For what's in words, which can be said better.
    fn shape(json: &Json) -> BTreeSet<String> {
        let inside = |name: &str, json: &Json| {
            let all = shape(json).into_iter().map(|rest| format!("{name}.{rest}"));
            all.collect::<Vec<_>>()
        };
        match json {
            Json::Object(all) => all.iter().flat_map(|(n, json)| inside(n, json)).collect(),
            Json::Array(all) => all.iter().flat_map(|json| inside("each", json)).collect(),
            Json::String(_) => ["text".into()].into(),
            Json::Number(_) => ["number".into()].into(),
            Json::Bool(_) => ["on or off".into()].into(),
            Json::Null => ["nothing".into()].into(),
        }
    }

    /// The settings that the examples have.
    fn nodes() -> Arc<Nodes> {
        let setting = |id, holds, start| Setting {
            id,
            shown: None,
            holds,
            scale: match holds {
                Hold::Number { .. } => Scale::Evenly,
                _ => Scale::Never,
            },
            start,
            unit: "",
            fast: false,
            amount: None,
            written: Written::default(),
            amount_written: Written::default(),
        };
        let number = |id| {
            setting(
                id,
                Hold::Number {
                    low: 0.0,
                    high: 20_000.0,
                },
                None,
            )
        };
        let filter = NodeInfo {
            id: "filter",
            inputs: vec!["sound"],
            settings: vec![
                number("cutoff"),
                setting("kind", Hold::Choice(&["Low", "Band", "High"]), None),
            ],
            ..NodeInfo::default()
        };
        let plain = |id| NodeInfo {
            id,
            inputs: vec!["sound"],
            settings: vec![setting("sample", Hold::Recording, None)],
            ..NodeInfo::default()
        };
        let mut all: Vec<_> = ["in", "mute", "level", "out", "sampler"].map(plain).into();
        all.push(filter);
        Arc::new(Nodes::new(all))
    }

    #[test]
    fn records_and_changes_are_written_as_in_the_examples() {
        let reader = Reader::new(&nodes());
        for name in ["dawai-whole", "dawai-whole-back"] {
            for record in example(name)["song"].as_array().unwrap() {
                let (id, read) = reader.record(record.clone()).expect("it's a record");
                let mut out = vec![];
                put_record(&mut out, id, &read);
                assert_eq!(numbers(&json(out)), numbers(record), "{name}");
            }
        }
        let ids = [("?clip", "c60"), ("?note", "x61")];
        let ids = ids.map(|(name, id)| (name.to_string(), id.parse().unwrap()));
        for (name, ask, ids) in [
            ("dawai-change", Some(1), ids.into()),
            ("dawai-change-drag", Some(2), MadeUp::new()),
            ("dawai-change-drag-on", Some(3), MadeUp::new()),
            ("dawai-change-undo", None, MadeUp::new()),
            ("dawai-change-bars", None, MadeUp::new()),
        ] {
            let example = example(name);
            let line = example["change"].to_string();
            let (after, read) = reader.change(line.as_bytes()).expect(name);
            let answer = ask.map(|ask| Answer::done(ask, Some(read.number), &ids));
            let together = example["together"].as_str().map(String::from);
            let tracks = example["tracks"].as_array().expect(name).iter();
            let tracks: Vec<Id> = tracks
                .map(|t| t.as_str().unwrap().parse().unwrap())
                .collect();
            let mut out = change(after, &read, &tracks, together);
            out.extend(change_ends(answer.as_ref()));
            assert_eq!(numbers(&json(out)), numbers(&example), "{name}");
        }
    }

    /// 400 and 400.0 are the same to a window, but not to `serde_json`.
    fn numbers(json: &Json) -> Json {
        match json {
            Json::Number(n) => n.as_f64().into(),
            Json::Array(all) => all.iter().map(numbers).collect(),
            Json::Object(all) => all.iter().map(|(n, x)| (n.clone(), numbers(x))).collect(),
            json => json.clone(),
        }
    }

    /// #1083: what a refusal says to do is for an agent, and a person sees where it goes round.
    #[test]
    fn a_person_isnt_told_what_only_an_agent_can_do() {
        let round = "Leave out one of these connections";
        assert_eq!(
            fix_for_a_person(Why::Loop, round),
            Some("Nothing was changed")
        );
        let agents = format!("Move it{}", song::IN_THE_SAME_EDIT);
        assert_eq!(fix_for_a_person(Why::InTheWay, &agents), Some("Move it"));
        let plain = "Use a whole number";
        assert_eq!(fix_for_a_person(Why::NotAllowed, plain), Some(plain));
    }

    /// #1411: a person sees no change's number, so a refused undo says who instead. `p1` is at this Mac.
    #[test]
    fn a_refused_undo_tells_a_person_who_and_no_number() {
        let by = |who: &str| By::new(&Who::new(who), 0, 1);
        let people = [("p1", "Sam"), ("a2", "Juniper"), ("a3", "Pico")].map(|(id, name)| Someone {
            id: id.into(),
            name: name.into(),
            is_person: id == "p1",
            is: None,
            has_old_key: false,
        });
        let mut song = Song::new(nodes());
        let (track, steps) = song.new_track("Bass", 1, 1.0);
        song.edit(steps, by("p1")).unwrap();
        let clip = |song: &mut Song| {
            let id = song.new_id(Kind::Clip);
            let bars = Ticks::from_quarters(8.0);
            let fields: [(&str, Value); 6] = [
                ("in", track.into()),
                ("name", "Reply".into()),
                ("at", Ticks(0).into()),
                ("for", bars.into()),
                ("loop", bars.into()),
                ("from", Ticks(0).into()),
            ];
            (id, Step::make(id, fields))
        };
        let (first, step) = clip(&mut song);
        song.edit(vec![step], by("p1")).unwrap();
        // Each row starts from here: `p1` does something, others do more, and `p1`'s undo is refused.
        let start = song;
        let said = |song: &mut Song, number: u64, people: &[Someone]| {
            let refusal = song.undo(number, by("p1")).unwrap_err();
            let refused = Refused::Song(refusal);
            let answer = Answer::refused(1, &refused, &MadeUp::new(), &Who::new("p1"), people);
            let words = |field: &str| answer.by_itself[field].as_str().map(str::to_string);
            (words("wrong").unwrap(), words("fix"))
        };
        let only = |wrong: &str| (wrong.to_string(), None);
        let edit = |song: &mut Song, who: &str, steps: Vec<Step>| {
            song.edit(steps, by(who)).unwrap().unwrap()
        };
        let name = |to: &'static str| Step::set(first, "name", to);

        for (who, has, nameless) in [
            (
                "a2",
                "Juniper has changed it since",
                "It has been changed since",
            ),
            (
                "p1",
                "You have changed it since",
                "You have changed it since",
            ),
        ] {
            let mut song = start.without_history();
            let mine = edit(&mut song, "p1", vec![name("One")]);
            edit(&mut song, who, vec![name("Two")]);
            assert_eq!(said(&mut song, mine, &people), only(has));
            assert_eq!(said(&mut song, mine, &[]), only(nameless));
        }
        // By two people.
        let mut song = start.without_history();
        let both = vec![name("One"), Step::set(track, "colour", 2i64)];
        let mine = edit(&mut song, "p1", both);
        edit(&mut song, "a2", vec![name("Two")]);
        edit(&mut song, "a3", vec![Step::set(track, "colour", 3i64)]);
        assert_eq!(
            said(&mut song, mine, &people),
            only("It has been changed since")
        );

        // Gone, and it's the clip itself, or the track it was in.
        let mut song = start.without_history();
        let mine = edit(&mut song, "p1", vec![name("One")]);
        edit(&mut song, "a2", vec![Step::Remove(first)]);
        assert_eq!(
            said(&mut song, mine, &people),
            only("Juniper has removed it since")
        );
        assert_eq!(
            said(&mut song, mine, &[]),
            only("It has been removed since")
        );
        let mut song = start.without_history();
        let mine = edit(&mut song, "p1", vec![Step::Remove(first)]);
        edit(&mut song, "a2", vec![Step::Remove(track)]);
        assert_eq!(
            said(&mut song, mine, &people),
            only("Juniper has removed Bass since")
        );
        assert_eq!(
            said(&mut song, mine, &[]),
            only("Bass has been removed since")
        );

        // Something hangs on what would go.
        let mut song = start.without_history();
        let (added, step) = clip(&mut song);
        let later = Step::set(added, "at", Ticks::from_quarters(16.0));
        let mine = edit(&mut song, "p1", vec![step, later]);
        let note = song.new_id(Kind::Note);
        let fields: [(&str, Value); 5] = [
            ("in", added.into()),
            ("at", Ticks(0).into()),
            ("pitch", 40i64.into()),
            ("len", Ticks::from_quarters(1.0).into()),
            ("vel", 100i64.into()),
        ];
        edit(&mut song, "a2", vec![Step::make(note, fields)]);
        let has = "Juniper has added or connected something to it since";
        assert_eq!(said(&mut song, mine, &people), only(has));
        let nameless = "Something has been added or connected to it since";
        assert_eq!(said(&mut song, mine, &[]), only(nameless));

        // Already undone, and too old.
        let mut song = start.without_history();
        let mine = edit(&mut song, "p1", vec![name("One")]);
        song.undo(mine, by("p1")).unwrap();
        assert_eq!(said(&mut song, mine, &people), only("It's already undone"));
        let fix = "The history doesn't go back that far. Change it back by hand";
        let too_old = ("It's too old to undo".to_string(), Some(fix.to_string()));
        assert_eq!(said(&mut song.without_history(), mine, &people), too_old);

        // A rule refuses it: a clip is where mine would come back. What the song would say to do names a number.
        let mut song = start.without_history();
        let mine = edit(&mut song, "p1", vec![Step::Remove(first)]);
        let (_, step) = clip(&mut song);
        edit(&mut song, "a2", vec![step]);
        let asked = song.undo(mine, by("p1")).unwrap_err();
        assert!(asked.fix.starts_with(song::UNDO_CHANGE), "{}", asked.fix);
        assert_eq!(
            said(&mut song, mine, &people),
            only(&sentence(&asked.wrong))
        );
    }

    /// What it would do to keep these, after 8 bars of a clip with a note in each.
    fn kept(bars: WhichBars) -> Keep {
        let mut stage = Stage::new(Song::new(nodes()), 48_000.0);
        let (track, mut steps) = stage.make_steps(|song| song.new_track("Bass", 1, 1.0));
        let [clip, note] =
            [Kind::Clip, Kind::Note].map(|kind| stage.make_steps(|song| song.new_id(kind)));
        let quarters = |n| Value::from(Ticks::from_quarters(n));
        let fields: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "Reply".into()),
            ("at", quarters(0.0)),
            ("for", quarters(32.0)),
            ("loop", quarters(4.0)),
            ("from", quarters(0.0)),
        ];
        steps.push(Step::make(clip, fields));
        let fields: [(&str, Value); 5] = [
            ("in", clip.into()),
            ("at", quarters(0.0)),
            ("pitch", 40i64.into()),
            ("len", quarters(1.0)),
            ("vel", 100i64.into()),
        ];
        steps.push(Step::make(note, fields));
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        stage.edit(steps, person).unwrap();
        stage.play();
        stage.play_to(96_000 * 8);
        let wish = ToKeep {
            bars,
            moment: stage.now().running,
            at: Some(Ticks::from_quarters(128.0)),
        };
        stage.would_keep(&wish).unwrap()
    }

    #[test]
    fn the_plain_messages_are_the_examples() {
        let takes = ["edit", "undo", "cancel", "play", "pause", "jump"];
        let people = [
            ("p1", "Anna", None),
            ("a2", "Moss", Some(Is::Working)),
            ("a3", "Pico", None),
            ("a4", "Fern", Some(Is::Here)),
            ("a5", "Wren", Some(Is::Quiet)),
        ];
        let someone = people.map(|(id, name, is)| Someone {
            id: id.into(),
            name: name.into(),
            is_person: id == "p1",
            is,
            has_old_key: id == "a5",
        });
        let place = Playback {
            is_playing: true,
            turn: 4,
            at: Ticks::from_quarters(82.3125),
            running: Ticks::from_quarters(122.8125),
            back: None,
            tempo: None,
            unheard: true,
            is_heard: false,
            by: Some(Who::new("a2")),
            stopped_by: None,
            has_ended: false,
        };
        let stopped = Playback {
            is_playing: false,
            turn: 5,
            unheard: false,
            by: None,
            stopped_by: Some(Who::new("a2")),
            ..place.clone()
        };
        let ended = Playback {
            stopped_by: None,
            has_ended: true,
            ..stopped.clone()
        };
        let later = Playback {
            at: Ticks::from_quarters(83.104),
            running: Ticks::from_quarters(123.604),
            back: Some((Ticks::from_quarters(136.5), Ticks::from_quarters(64.0))),
            tempo: Some(96.504),
            ..place.clone()
        };
        let ramp = |who, on_its_way| {
            let who = Who::new(who);
            Some(Mover::Ramp { who, on_its_way })
        };
        let on = Some((2_000.0, Ticks::from_quarters(136.5)));
        let player = Some(Mover::Player {
            player: Id::new(Kind::Player, 71),
            who: Who::new("a2"),
        });
        let settings = [
            (5, "cutoff", 812.3, ramp("a2", on)),
            (5, "resonance", 40.0, Some(Mover::Curve)),
            (6, "level", -9.5, ramp("a3", None)),
            (7, "amount", 60.0, player),
            (8, "level", -30.0, Some(Mover::Waits)),
        ];
        let settings = settings.map(|(node, setting, is, by)| stage::Moving {
            node: Id::new(Kind::Node, node),
            setting: setting.into(),
            is,
            by,
            // The curve has it now, and this will be what's stored under it.
            next: match setting {
                "resonance" => Some((416, None)),
                "level" if node == 8 => Some((415, Some(-6.0))),
                _ => None,
            }
            .map(|(edit, to)| stage::Next { edit, to }),
        });
        let some = Some::<Value>;
        let end = some(Ticks::from_quarters(256.0).into());
        let waits = [
            (
                Kind::Node,
                9,
                "set.mute",
                some(false.into()),
                412,
                some(true.into()),
            ),
            (
                Kind::Node,
                10,
                "on",
                some(true.into()),
                413,
                some(false.into()),
            ),
            (
                Kind::Cable,
                5,
                "tap",
                some("raw".into()),
                414,
                some("after".into()),
            ),
            (
                Kind::Tempo,
                1,
                "bpm",
                some(91.0.into()),
                417,
                some(180.0.into()),
            ),
            // Nobody has set one that's in force.
            (Kind::Song, 0, "end", None, 418, end),
        ];
        let waits = waits.map(|(kind, id, field, is, edit, to)| stage::Waits {
            id: Id::new(kind, id),
            field: field.into(),
            is,
            edit,
            to,
        });
        let settings = SettingsNow::new(&settings, &waits, &someone);
        // The example's places aren't on a whole tick.
        assert_eq!(
            shape(&json(place_now(
                &later,
                &levels(&[(Id::new(Kind::Track, 10), [0.41, 0.38])]),
                Some([
                    &readings(&[(Id::new(Kind::Node, 12), "turned_down", [0.4, 2.1])]),
                    &swings(&[(Id::new(Kind::Node, 5), "cutoff", [640.2, 2_210.0])]),
                ]),
                2,
                Some(-9.4),
                &settings
            ))),
            shape(&example("dawai-place"))
        );
        let undo = MadeUp::new();
        let address = Address {
            address: "http://127.0.0.1:7373/mcp/0a1b2c3d".into(),
            key: "0a1b2c3d".into(),
            was_damaged: true,
            made: None,
            instructions: "# Making music in dawai\n",
        };
        let made = Address {
            was_damaged: false,
            made: Some(1_766_700_000_000),
            ..address.clone()
        };
        let refused = stage::Refused::Stage {
            wrong: "412 isn't waiting any more".into(),
            fix: "Undo it instead".into(),
        };
        let now = |now: Now| json(now.since(&Now::default()).remove(0));
        let quarters = Ticks::from_quarters;
        let looping = Looping {
            from: quarters(64.0),
            to: quarters(80.0),
            is_on: true,
            by: Who::new("p1"),
            switched_by: Some(Who::new("a2")),
        };
        let chosen = (quarters(16.0), quarters(32.0));
        let starts = Waiting {
            number: 415,
            who: Who::new("a2"),
            title: "loop bars 5-8".into(),
            tracks: vec![],
            is_cue: true,
            acts: vec![Act::Loop(Loops::These {
                from: chosen.0,
                to: chosen.1,
            })],
            asked: When::Bar,
            lands: Some(Place {
                song: quarters(64.0),
                running: quarters(136.5),
                sample: 0,
            }),
            held: false,
            worked_out: true,
            needs: vec![],
            loading: vec![],
            undone_by: None,
            ramp_ends: None,
            ends_first: None,
            makes: vec![],
        };
        let next_bar = |bar, running, goes| NextBar {
            bar,
            long: quarters(4.0),
            running: quarters(running),
            goes,
            waits: false,
        };
        let id = |id: &str| id.parse::<Id>().unwrap();
        let note = |trouble, says: &str| Note::new(trouble, says.into());
        let notes = [
            note(Trouble::HistoryLost, "It has words of its own."),
            note(Trouble::Passing, "Nobody can do anything about it."),
            note(
                Trouble::Other,
                "Some changes in this song are by someone whose name dawai doesn't know: a7.",
            ),
        ];
        let opened = Opened {
            by: Some("Moss"),
            before: Some("First song"),
            song: Some(4),
            notes: &notes,
            at_version: None,
        };
        let songs = [("First song", true), ("Night bus", false)];
        let songs = songs.map(|(name, is_open)| (name.into(), is_open));
        let taken = SongsWent::Refused {
            wrong: "There's already a song called “Rain 2”.".into(),
            field: Some("name"),
        };
        let recent = |number, name: &str, lies_in: &str| RecentSong {
            number,
            name: name.into(),
            lies_in: lies_in.into(),
        };
        let recent = SongsWent::Recent {
            songs: vec![
                recent(1, "First song", "dawai"),
                recent(4, "Intro", "Night album"),
            ],
            save_in: Some((2, "Night album".into())),
        };
        let free = SongsWent::FreeName {
            name: "New song 2".into(),
            lies_in: "Night album".into(),
        };
        let gone = SongsWent::CantOpen {
            wrong: "“Intro” can't be found. It may have been moved or renamed, or its disk isn't connected.".into(),
            why: "not_there",
        };
        let not_renamed = SongsWent::NotRenamed {
            wrong: "“Growl” is taken already".into(),
            fix: "Choose another name".into(),
            beside: Some(3),
        };
        let made_sample = SongsWent::Made {
            sample: Id::new(Kind::Sample, 9),
            number: 431,
            notes: vec!["It's almost silent: its peak is -64 dB".into()],
        };
        // A node that a word of its settings finds, a sample, which says nothing of itself, and a sound that has a file.
        let mut sounds = Stage::new(Song::new(nodes()), 48_000.0);
        let sample = sounds.make_steps(|song| song.new_id(Kind::Sample));
        let fields = [
            ("name", "Dark break".into()),
            ("file", "break.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 100i64.into()),
            ("channels", 1i64.into()),
        ];
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        sounds
            .edit(vec![Step::make(sample, fields)], person)
            .unwrap();
        let things = Things::of(sounds.song().records());
        let item = |id: &str| things.all.iter().find(|item| item.id == id).expect(id);
        let ready = Item::sound(&clap());
        let all = [item("filter"), item(&sample.to_string()), &ready];
        // What a node says of itself may be put in other words, so only the shape counts.
        assert_eq!(
            shape(&json(Answer::found(12, "cutoff", &all, 0).text())),
            shape(&example("dawai-answer-find"))
        );
        let [newest, usual] = [WhichBars::Newest(8), WhichBars::Last(4)].map(kept);
        for (name, written) in [
            (
                "dawai-answer-songs",
                json(Answer::songs(14, &SongsWent::Listed(songs.into())).text()),
            ),
            ("dawai-refused-name", json(Answer::songs(16, &taken).text())),
            (
                "dawai-answer-recent",
                json(Answer::songs(19, &recent).text()),
            ),
            (
                "dawai-answer-free-name",
                json(Answer::songs(20, &free).text()),
            ),
            ("dawai-refused-song", json(Answer::songs(15, &gone).text())),
            (
                "dawai-song_in",
                now(Now {
                    song_in: "Night album".into(),
                    ..Now::default()
                }),
            ),
            (
                "dawai-song_number",
                now(Now {
                    song_number: 7.into(),
                    ..Now::default()
                }),
            ),
            ("dawai-saving_as", json(saving_as(0.4))),
            (
                "dawai-refused-rename",
                json(Answer::songs(33, &not_renamed).text()),
            ),
            (
                "dawai-refused-export-folder",
                json(Answer::songs(22, &SongsWent::NoSuchFolder).text()),
            ),
            (
                "dawai-answer-export",
                json(Answer::songs(21, &SongsWent::Exports(2)).text()),
            ),
            (
                "dawai-answer-made",
                json(Answer::songs(25, &made_sample).text()),
            ),
            ("dawai-answer-measure", json(Answer::measures(24, 3).text())),
            (
                "dawai-exports",
                now(Now {
                    exports: exports::told(&some_exports(), &Who::new("p1")),
                    ..Now::default()
                }),
            ),
            (
                "dawai-hello",
                json(hello(
                    ("7c1f9e.1", "7c1f9e", opened),
                    "w1",
                    "p1",
                    &takes,
                    None,
                )),
            ),
            (
                "dawai-hello-back",
                json(hello(
                    ("7c1f9e.1", "7c1f9e", Opened::default()),
                    "w1",
                    "p1",
                    &takes,
                    Some(7),
                )),
            ),
            (
                "dawai-fault",
                json(fault(&Fault {
                    wrong: "the song can't be changed any more, because of a fault in dawai",
                    fix: "Any music goes on until you stop it or quit dawai. Then open dawai again",
                    quiet: false,
                })),
            ),
            (
                "dawai-fault-quiet",
                json(fault(&Fault {
                    wrong: "the song can't be changed any more, because of a fault in dawai",
                    fix: "It's quiet now. Quit dawai and open it again",
                    quiet: true,
                })),
            ),
            ("dawai-stopping", json(stopping())),
            ("dawai-answer", json(Answer::done(6, None, &undo).text())),
            (
                "dawai-answer-address",
                json(Answer::address(9, &address).text()),
            ),
            (
                "dawai-answer-new-key",
                json(Answer::songs(22, &SongsWent::NewKey(made)).text()),
            ),
            (
                "dawai-refused-plain",
                json(Answer::refused(5, &refused, &undo, &Who::new("p1"), &[]).text()),
            ),
            (
                "dawai-your_name",
                now(Now {
                    your_name: "Ana".into(),
                    ..Now::default()
                }),
            ),
            (
                "dawai-refused-your-name",
                json(
                    Answer::songs(
                        23,
                        &SongsWent::Refused {
                            wrong: "dawai couldn't save it: no space left on device.".into(),
                            field: None,
                        },
                    )
                    .text(),
                ),
            ),
            (
                "dawai-people",
                now(Now {
                    people: self::people(&someone),
                    ..Now::default()
                }),
            ),
            (
                "dawai-loop",
                now(Now {
                    loops: loops(Some(&looping), &[starts], |_| Some(chosen)),
                    ..Now::default()
                }),
            ),
            (
                "dawai-play_marker",
                now(Now {
                    play_marker: play_marker(Ticks::from_quarters(64.0)),
                    ..Now::default()
                }),
            ),
            (
                "dawai-solo",
                json(
                    Now {
                        solo: solo(&[(id("t10"), Who::new("p1"))], &[id("t11"), id("t12")]),
                        ..Now::default()
                    }
                    .solo_since(&Now::default())
                    .unwrap(),
                ),
            ),
            // What's in `keep` is stage's, and tests/keeps.rs holds it to these.
            (
                "dawai-answer-keep",
                json(
                    Answer::kept(31, Some(424), example("dawai-answer-keep")["keep"].clone())
                        .text(),
                ),
            ),
            (
                "dawai-answer-tried",
                json(Answer::tried(35, Some(Silent::Muted)).text()),
            ),
            ("dawai-answer-recorded", {
                let stretch =
                    |from, until| (Ticks::from_quarters(from), Ticks::from_quarters(until));
                let one = |setting: &str, clip, stretches, is_first| Recorded {
                    node: id("n21"),
                    setting: setting.into(),
                    clip,
                    stretches,
                    is_first,
                };
                let recorded = vec![
                    one(
                        "cutoff",
                        None,
                        vec![stretch(64.0, 70.5), stretch(72.0, 80.0)],
                        false,
                    ),
                    one("resonance", Some(id("c4")), vec![stretch(0.0, 2.25)], true),
                ];
                let over = RecordingOver {
                    asked: None,
                    number: Some(433),
                    recorded,
                };
                json(Answer::recorded(36, &over).text())
            }),
            (
                "dawai-recording-off",
                json(
                    Now::default()
                        .recording_since(&Now {
                            recording: json!({}),
                            ..Now::default()
                        })
                        .unwrap(),
                ),
            ),
            (
                "dawai-recording",
                json(
                    Now {
                        recording: recording(Some(&Recording {
                            who: Who::new("p1"),
                            writing: vec![
                                Writing {
                                    node: id("n21"),
                                    setting: "cutoff".into(),
                                    clip: None,
                                    from: Ticks::from_quarters(64.0),
                                    is_held: true,
                                },
                                Writing {
                                    node: id("n21"),
                                    setting: "resonance".into(),
                                    clip: Some(id("c4")),
                                    from: Ticks::from_quarters(1.5),
                                    is_held: false,
                                },
                            ],
                        })),
                        ..Now::default()
                    }
                    .recording_since(&Now::default())
                    .unwrap(),
                ),
            ),
            ("dawai-answer-stopped", {
                let stopped = StoppedAgents {
                    undo: Some(431),
                    cancelled: vec![409, 410, 411],
                    stays: vec![412],
                    ramps: 1,
                    players: vec![id("y1"), id("y2")],
                    ..StoppedAgents::default()
                };
                json(Answer::stopped(33, &stopped).text())
            }),
            ("dawai-refused-keep", {
                let wrong = "The song jumped while you played, so they have no place of their own.";
                let mut refused = Answer::not_kept(30, wrong, Some("at"));
                refused.by_itself["needs_place"] = true.into();
                refused.by_itself["moment"] = 214.5.into();
                json(refused.text())
            }),
            (
                "dawai-keeps",
                json(
                    Now {
                        keeps: keeps([(418, &newest), (424, &usual)].into_iter()),
                        ..Now::default()
                    }
                    .keeps_since(&Now::default())
                    .unwrap(),
                ),
            ),
            (
                "dawai-louder",
                json(
                    Now {
                        louder: louder(Some((Id::new(Kind::Node, 9), "push"))),
                        ..Now::default()
                    }
                    .louder_since(&Now::default())
                    .unwrap(),
                ),
            ),
            (
                "dawai-given",
                json(
                    Now {
                        given: given(&[(10, 71, false), (11, 71, true)].map(
                            |(track, player, is_late)| TrackGiven {
                                track: Id::new(Kind::Track, track),
                                player: Id::new(Kind::Player, player),
                                is_late,
                            },
                        )),
                        ..Now::default()
                    }
                    .given_since(&Now::default())
                    .unwrap(),
                ),
            ),
            (
                "dawai-not_loaded",
                json(
                    Now {
                        not_loaded: not_loaded(&[
                            (Id::new(Kind::Sample, 3), NotHere::Loading),
                            (Id::new(Kind::Sample, 4), NotHere::Missing),
                            (
                                Id::new(Kind::Sample, 5),
                                NotHere::CantBeRead("This file is damaged.".into()),
                            ),
                            (
                                Id::new(Kind::Sample, 6),
                                NotHere::DoesntFit {
                                    needs: 90_000_000,
                                    used: 3_950_000_000,
                                    limit: 4_000_000_000,
                                },
                            ),
                        ]),
                        ..Now::default()
                    }
                    .not_loaded_since(&Now::default())
                    .unwrap(),
                ),
            ),
            (
                "dawai-failed",
                json(
                    Now {
                        failed: failed(&[(Kind::Node, 12, 3), (Kind::Track, 3, 4)].map(
                            |(kind, n, nth)| Failed {
                                node: Id::new(kind, n),
                                nth,
                            },
                        )),
                        ..Now::default()
                    }
                    .failed_since(&Now::default())
                    .unwrap(),
                ),
            ),
            ("dawai-players", {
                let mut two = Song::new(nodes());
                // Ids have to have been given out, so these are asked for until they're the example's.
                let ids = std::iter::repeat_with(|| two.new_id(Kind::Player));
                let ids: Vec<Id> = ids.skip_while(|id| id.number() < 71).take(2).collect();
                let steps = ids.into_iter().map(|id| {
                    let number = id.number();
                    let fields = [
                        ("name", format!("Restless {number}").into()),
                        ("on", Id::SONG.into()),
                        ("code", "function loop() {}".into()),
                        ("seed", 1i64.into()),
                        ("by", "Moss".into()),
                    ];
                    Step::make(id, fields)
                });
                two.edit(steps.collect(), By::new(&Who::new("p1"), 0, 1))
                    .unwrap();
                json(
                    Now {
                        players: players(
                            &[
                                (
                                    Id::new(Kind::Player, 71),
                                    PlayerIs::Running {
                                        by: Who::new("a1"),
                                        in_loop: None,
                                        too_short: false,
                                    },
                                ),
                                (
                                    Id::new(Kind::Player, 72),
                                    PlayerIs::Ended {
                                        how: Ended::Failed {
                                            n: 3,
                                            why: "it ran out of memory".into(),
                                        },
                                        at: stage::Place {
                                            running: Ticks(0),
                                            song: Ticks(0),
                                            sample: 0,
                                        },
                                    },
                                ),
                            ],
                            &[(
                                Id::new(Kind::Player, 71),
                                vec![(Id::new(Kind::Track, 3), Id::new(Kind::Player, 72))],
                                vec![(
                                    Id::new(Kind::Node, 9),
                                    "cutoff".into(),
                                    PlayersSetting::GivenBack { by: Who::new("p1") },
                                )],
                            )],
                            &[],
                            &[LeftOut {
                                player: Id::new(Kind::Player, 71),
                                track: None,
                                between: Some((Ticks(0), Ticks::from_quarters(32.0))),
                            }],
                            [two.records(), two.records()],
                        ),
                        ..Now::default()
                    }
                    .players_since(&Now::default())
                    .unwrap(),
                )
            }),
            (
                "dawai-bars",
                now(Now {
                    bars: bars(&[next_bar(20, 132.5, false), next_bar(17, 136.5, true)]),
                    ..Now::default()
                }),
            ),
            (
                "dawai-saving",
                now(Now {
                    saving: saving(&Saving::Failing(
                        "The disk is full. Make room, and dawai saves again by itself.".into(),
                    )),
                    ..Now::default()
                }),
            ),
            (
                "dawai-troubles",
                now(Now {
                    troubles: troubles(&[
                        Trouble::OldestLost,
                        Trouble::EndLost {
                            after: Some(1_798_032_720_000),
                        },
                        Trouble::CantTellWhoHasIt,
                        Trouble::Passing,
                        Trouble::Other,
                        Trouble::NearlyFull,
                        Trouble::NotRemembered,
                    ]),
                    ..Now::default()
                }),
            ),
            (
                "dawai-busy",
                now(Now {
                    busy: busy(Some(&Busy {
                        how: HowBusy::Nearly,
                        tracks: vec![Id::new(Kind::Track, 3), Id::MAIN],
                    })),
                    ..Now::default()
                }),
            ),
            (
                "dawai-volume",
                now(Now {
                    volume: volume(&Volume {
                        db: Some(-12.5),
                        was_moved: true,
                        ..Volume::default()
                    }),
                    ..Now::default()
                }),
            ),
            (
                "dawai-volume-muted",
                now(Now {
                    volume: volume(&Volume {
                        db: Some(-24.0),
                        is_muted: true,
                        ..Volume::default()
                    }),
                    ..Now::default()
                }),
            ),
            (
                "dawai-volume-none",
                now(Now {
                    volume: volume(&Volume {
                        db: Some(-24.0),
                        has_no_sound: true,
                        ..Volume::default()
                    }),
                    ..Now::default()
                }),
            ),
            (
                "dawai-playback",
                now(Now {
                    playback: playback(&place),
                    ..Now::default()
                }),
            ),
            (
                "dawai-playback-stopped",
                now(Now {
                    playback: playback(&stopped),
                    ..Now::default()
                }),
            ),
            (
                "dawai-playback-ended",
                now(Now {
                    playback: playback(&ended),
                    ..Now::default()
                }),
            ),
            (
                "dawai-next",
                now(Now {
                    next: next((Some(415), Some(418))),
                    ..Now::default()
                }),
            ),
        ] {
            assert_eq!(numbers(&written), numbers(&example(name)), "{name}");
        }
        // The example is from another dawai, so it has another version.
        let mut other = example("dawai-no");
        other["version"] = VERSION.into();
        assert_eq!(json(no(true)), other);
        assert_eq!(
            json(fault(&Fault {
                wrong: "a",
                fix: "b",
                quiet: false,
            })),
            json!({"is": "fault", "wrong": "A", "fix": "B"})
        );
    }

    #[test]
    fn what_isnt_known_of_a_setting_that_moves_isnt_said() {
        let at = |node, by| stage::Moving {
            node: Id::new(Kind::Node, node),
            setting: "cutoff".into(),
            is: 0.1,
            by,
            next: None,
        };
        let gone = Mover::Ramp {
            who: Who::new("a9"),
            on_its_way: None,
        };
        let now = SettingsNow::new(&[at(5, None), at(6, Some(gone))], &[], &[]);
        let is = json!({"n5": {"cutoff": 0.1}, "n6": {"cutoff": 0.1}});
        assert_eq!(json!(now.moving), is);
        // Nobody knows who a9 is.
        let by = json!({"n6": {"cutoff": {"does": "ramp", "on": false}}});
        assert_eq!(json!(now.movers), by);
    }

    #[test]
    fn a_moved_setting_is_the_example() {
        let mut stage = Stage::new(Song::new(nodes()), 48_000.0);
        let person = || Ask::person(By::new(&Who::new("p1"), 0, 1));
        let (track, mut steps) = stage.make_steps(|song| song.new_track("Bass", 1, 1.0));
        let [node, curve, point] = [Kind::Node, Kind::Curve, Kind::Point]
            .map(|kind| stage.make_steps(|song| song.new_id(kind)));
        let fields: [(&str, Value); 5] = [
            ("in", track.into()),
            ("is", "filter".into()),
            ("name", "Filter".into()),
            ("on", true.into()),
            ("set.cutoff", 200.0.into()),
        ];
        steps.push(Step::make(node, fields));
        steps.push(Step::make(
            curve,
            [("node", node.into()), ("setting", "cutoff".into())],
        ));
        let fields: [(&str, Value); 4] = [
            ("in", curve.into()),
            ("at", Ticks(0).into()),
            ("value", 100.0.into()),
            ("then", "line".into()),
        ];
        steps.push(Step::make(point, fields));
        stage.edit(steps, person()).unwrap();
        let turn = Step::set(node, "set.cutoff", 950.0);
        stage.edit(vec![turn], person()).unwrap();
        let now = Now {
            moved: moved(&stage.settings()),
            ..Now::default()
        };
        let mut written = json(now.moved_since(&Now::default()).unwrap());
        assert_eq!(written["moved"][0]["set"], node.to_string());
        written["moved"][0]["set"] = "n21".into();
        assert_eq!(numbers(&written), numbers(&example("dawai-moved")));
        let now = Now {
            taken: taken(&stage.settings(), &[]),
            ..Now::default()
        };
        let mut written = json(now.taken_since(&Now::default()).unwrap());
        written["taken"][0]["set"] = "n21".into();
        assert_eq!(numbers(&written), numbers(&example("dawai-taken")));
        let coming = ComesBack {
            node,
            setting: "cutoff".into(),
            clip: None,
            at: Some(Place {
                song: Ticks::from_quarters(64.0),
                running: Ticks::from_quarters(96.0),
                sample: 0,
            }),
        };
        let written = taken(&stage.settings(), &[coming]);
        let example = &example("dawai-taken-back")["taken"][0];
        let back = "comes_back";
        assert_eq!(numbers(&written[0][back]), numbers(&example[back]));
    }

    #[test]
    fn the_list_of_what_waits_is_the_example() {
        let line = |number, title: &str, asked, lands: Option<(f64, f64)>| Waiting {
            worked_out: true,
            number,
            who: Who::new("a2"),
            title: title.into(),
            tracks: vec!["t10".parse().unwrap()],
            is_cue: false,
            acts: vec![],
            asked,
            lands: lands.map(|(at, running)| Place {
                song: Ticks::from_quarters(at),
                running: Ticks::from_quarters(running),
                sample: 0,
            }),
            held: false,
            needs: vec![],
            loading: vec![],
            undone_by: None,
            ramp_ends: None,
            ends_first: None,
            makes: vec![],
        };
        let first = line(
            412,
            "added 3 notes to Bass/Answer",
            When::FourBars,
            Some((96.0, 136.5)),
        );
        let second = Waiting {
            held: true,
            needs: vec![412],
            loading: vec!["9f3a.wav".into()],
            makes: vec!["c61".parse().unwrap()],
            ..line(413, "added Rain to Bass", When::Bar, None)
        };
        let undone = Waiting {
            undone_by: Some(UndoneBy {
                number: 416,
                who: Who::new("p1"),
            }),
            ..line(
                414,
                "changed Bass Cutoff from 1000 Hz to 400 Hz",
                When::FourBars,
                Some((96.0, 136.5)),
            )
        };
        let undo = Waiting {
            who: Who::new("p1"),
            ..line(
                416,
                "undid: changed Bass Cutoff from 1000 Hz to 400 Hz",
                When::FourBars,
                Some((96.0, 136.5)),
            )
        };
        let written = numbers(&waiting(&[undone, undo], false));
        assert_eq!(
            written,
            numbers(&example("dawai-waiting-undone")["waiting"])
        );
        let not_yet = Waiting {
            worked_out: false,
            ..first.clone()
        };
        let line = &waiting(&[first.clone(), not_yet], false);
        assert_eq!(line[0].get("worked_out"), None);
        assert_eq!(line[1]["worked_out"], false);
        // The song stops before that, also if it would go round some bars.
        let late = Waiting {
            lands: None,
            ends_first: Some(Ticks::from_quarters(64.0)),
            ..first.clone()
        };
        let line = &waiting(&[first.clone(), late], true);
        assert_eq!(line[0].get("after_the_end"), None);
        assert_eq!(line[1]["after_the_end"], true);
        assert_eq!(
            line[1].get("lands").or(line[1].get("not_while_looping")),
            None
        );
        let example = example("dawai-waiting");
        let written = numbers(&waiting(&[first, second], true));
        assert_eq!(written, numbers(&example["waiting"]));
    }

    #[test]
    fn a_cue_that_waits_says_what_it_does_to_each_track() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let line =
            |number, who, title: &str, tracks: &[&str], asked, lands: (f64, f64), acts| Waiting {
                worked_out: true,
                number,
                who: Who::new(who),
                title: title.into(),
                tracks: tracks.iter().map(|track| id(track)).collect(),
                is_cue: true,
                acts,
                asked,
                lands: Some(Place {
                    song: Ticks::from_quarters(lands.0),
                    running: Ticks::from_quarters(lands.1),
                    sample: 0,
                }),
                held: false,
                needs: vec![],
                loading: vec![],
                undone_by: None,
                ramp_ends: None,
                ends_first: None,
                makes: vec![],
            };
        let launches = vec![
            Act::Launch { clip: id("c31") },
            Act::Silence { track: id("t11") },
            // What a cue does besides isn't about what tracks play.
            Act::Stop,
        ];
        let back = vec![
            Act::Back {
                track: Some(id("t10")),
            },
            Act::Back { track: None },
        ];
        let all = [
            line(
                417,
                "p1",
                "launch Loops, stop Bass",
                &["t10", "t11"],
                When::Bar,
                (96.0, 136.5),
                launches,
            ),
            line(
                418,
                "a2",
                "back to the song",
                &[],
                When::FourBars,
                (112.0, 152.5),
                back,
            ),
        ];
        let mut ramp = line(
            419,
            "p1",
            "Fade Energy to 90 % over 4 bars",
            &[],
            When::Bar,
            (96.0, 136.5),
            vec![],
        );
        ramp.ramp_ends = Some(Ticks::from_quarters(152.5));
        let [launch, back] = all;
        let written = numbers(&waiting(&[launch, back, ramp], false));
        assert_eq!(written, numbers(&example("dawai-waiting-cue")["waiting"]));
    }

    #[test]
    fn what_tracks_play_is_the_example() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let quarters = Ticks::from_quarters;
        let line = |track, plays, at, is_gone| TrackPlays {
            track: id(track),
            plays,
            told_at: Some(quarters(at)),
            is_gone,
        };
        let clip = |clip, since, by| OnTrack::Clip {
            clip: id(clip),
            since: quarters(since),
            by: Who::new(by),
        };
        let nothing = OnTrack::Nothing { by: Who::new("a2") };
        let follows = TrackPlays {
            track: id("t13"),
            plays: OnTrack::Timeline,
            told_at: None,
            is_gone: false,
        };
        let all = [
            line("t10", clip("c31", 104.5, "p1"), 64.0, false),
            line("t11", nothing, 80.0, false),
            line("t12", clip("c33", 120.5, "a2"), 80.0, true),
            follows,
        ];
        let now = Now {
            plays: plays(&all),
            ..Now::default()
        };
        let [written] = &now.since(&Now::default())[..] else {
            panic!("one message");
        };
        assert_eq!(
            numbers(&json(written.clone())),
            numbers(&example("dawai-plays"))
        );
    }

    #[test]
    fn a_refusal_has_what_the_example_has() {
        let mut stage = Stage::new(Song::new(nodes()), 48_000.0);
        let by = || By::new(&Who::new("p1"), 0, 1);
        let (track, mut steps) = stage.make_steps(|song| song.new_track("Bass", 1, 1.0));
        let mut clip = |name: &'static str| {
            let id = stage.make_steps(|song| song.new_id(Kind::Clip));
            let bars = Ticks::from_quarters(8.0);
            let fields: [(&str, Value); 6] = [
                ("in", track.into()),
                ("name", name.into()),
                ("at", Ticks(0).into()),
                ("for", bars.into()),
                ("loop", bars.into()),
                ("from", Ticks(0).into()),
            ];
            (id, Step::make(id, fields))
        };
        let ((clips, there), (new, over)) = (clip("Long notes"), clip("Reply"));
        steps.push(there);
        stage.edit(steps, Ask::person(by())).unwrap();
        let longer = Step::set(clips, "for", Ticks::from_quarters(12.0));
        stage.edit(vec![longer], Ask::person(by())).unwrap();
        let refused = stage.edit(vec![over], Ask::person(by())).unwrap_err();
        let made_up = [("?clip".to_string(), new)].into();
        let written = Answer::refused(1, &refused, &made_up, &Who::new("p1"), &[]).by_itself;
        let example = example("dawai-refused");
        assert_eq!(shape(&written), shape(&example));
        for field in ["ask", "why", "id", "name"] {
            assert_eq!(written[field], example[field], "{field}");
        }

        // And of a sound in a folder.
        let gone = NotHeard {
            wrong: "That sound isn't there now".into(),
            fix: Some(
                "Look whether its disk is connected, and then look again in its folder".into(),
            ),
        };
        let written = Answer::not_heard(36, &gone).by_itself;
        assert_eq!(written, self::example("dawai-refused-in-folder"));

        // And of an undo, with the change that the next one tries.
        let longer = |quarters| Step::set(clips, "for", Ticks::from_quarters(quarters));
        let mut edit = |step| stage.edit(vec![step], Ask::person(by())).unwrap().unwrap();
        let mine = edit(longer(16.0)).number;
        edit(longer(20.0));
        let refused = stage.undo(mine, Ask::person(by())).unwrap_err();
        let answer = Answer::refused(5, &refused, &MadeUp::new(), &Who::new("p1"), &[]);
        let written = answer.before(Some(409)).by_itself;
        let example = self::example("dawai-refused-undo");
        assert_eq!(shape(&written), shape(&example));
        for field in ["wrong", "why", "before"] {
            assert_eq!(written[field], example[field], "{field}");
        }
    }

    #[test]
    fn an_outcome_is_written_as_in_the_example() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let on = |setting: &str, node, clip| CurveOf {
            node: id(node),
            setting: setting.into(),
            clip,
        };
        let outcome = Outcome {
            boxes: vec![(id("n71"), id("n72"))],
            silent: vec![id("t70")],
            unheard: vec![id("n73")],
            go_nowhere: vec![id("t11")],
            lost_trigger: vec![id("n21")],
            // Only an agent is told.
            hears_all: vec![],
            move_nothing: vec![id("n24")],
            cleared: vec![
                Cleared {
                    id: id("n21"),
                    setting: Some("cutoff"),
                },
                Cleared {
                    id: id("v24"),
                    setting: None,
                },
            ],
            copied: vec![(id("t10"), id("t70"))],
            cut: vec![],
            left_out: vec![id("w15")],
            past_end: vec![PastEnd {
                clip: id("c31"),
                notes: 3,
                points: 1,
            }],
            moved_bars: vec![],
            automated: vec![
                Automated {
                    curve: id("v75"),
                    covers: None,
                },
                Automated {
                    curve: id("v76"),
                    covers: Some(id("v75")),
                },
            ],
            unautomated: vec![
                Unautomated {
                    of: on("cutoff", "n21", Some(id("c31"))),
                    follows: Some(id("v24")),
                },
                Unautomated {
                    of: on("level", "n20", None),
                    follows: None,
                },
            ],
            // These are in the change already.
            made: vec![id("t70")],
            gone: vec![id("x1")],
            deed: None,
        };
        let no_place = vec![(id("n21"), "cutoff".to_string())];
        let told = Told {
            outcome,
            no_place,
            came_back: vec![(id("n20"), "level".to_string())],
            turned_down: vec![(id("n19"), 6.5)],
        };
        let new = [("?track".to_string(), id("t70"))].into();
        let answer = Answer::done(9, Some(420), &new).that_did(&told);
        assert_eq!(answer.by_itself, example("dawai-answer-outcome"));
        let end = json([b"{\"is\":1".to_vec(), change_ends(Some(&answer))].concat());
        assert_eq!(end["answer"]["outcome"], answer.by_itself["outcome"]);
        let nothing = Answer::done(9, Some(420), &MadeUp::new()).that_did(&Told::default());
        assert_eq!(nothing.by_itself.get("outcome"), None);
    }

    /// Someone who undid and redid for days doesn't make every window wait.
    #[test]
    fn what_was_done_before_is_never_too_much() {
        let you = Who::new("p1");
        let by = || By::new(&you, 1_798_000_000_000, 1);
        let mut song = Song::new(nodes());
        let mut last = 0;
        for line in 0..100 {
            let named = Step::set(Id::SONG, "name", format!("Song {line}"));
            last = song.edit(vec![named], by()).unwrap().unwrap();
            for _ in 0..100 {
                last = song.undo(last, by()).unwrap();
            }
        }
        let (told, ..) = happened(last, &song, &you, |_| vec![]);
        let long = told.iter().map(|one| one.len() + 1).sum::<usize>();
        assert!((MOST_BYTES * 9 / 10..=MOST_BYTES).contains(&long), "{long}");
        // The newest are there, up to the change that the rest of the message is about.
        let newest = |until| {
            json(
                happened(until, &song, &you, |_| vec![])
                    .0
                    .pop()
                    .unwrap()
                    .into(),
            )["change"]["edit"]
                .clone()
        };
        assert_eq!(
            (newest(last), newest(last - 1)),
            (json!(last), json!(last - 1))
        );
        // What the example has is what there is.
        let example = example("dawai-whole-back");
        let all = example["happened"].as_array().unwrap();
        let fields = |one: &Json| -> Vec<String> {
            one["change"].as_object().unwrap().keys().cloned().collect()
        };
        let mut agents = by();
        (agents.who, agents.title) = (Who::new("a2"), Some("named it".into()));
        let mut song = Song::new(nodes());
        song.edit(vec![Step::set(Id::SONG, "name", "Rain")], agents)
            .unwrap();
        for bpm in [130.0, 140.0] {
            let step = Step::set(Id::new(Kind::Tempo, 1), "bpm", bpm);
            song.edit_group("drag", vec![step], by()).unwrap();
        }
        song.undo(3, by()).unwrap();
        let (told, ..) = happened(4, &song, &you, |_| vec![]);
        assert_eq!((told.len(), all.len()), (3, 3));
        for (told, example) in told.into_iter().zip(all) {
            let told = json(told.into());
            assert_eq!(fields(&told), fields(example));
            assert!(example["tracks"].is_array());
            assert_eq!(
                told.get("together").is_some(),
                example.get("together").is_some()
            );
        }
    }

    #[test]
    fn a_line_that_is_no_change_is_written_as_in_the_example() {
        let line = |after, who, name: Option<&str>, date, rack: &str| BesideLine {
            after,
            date,
            who: Who::new(who),
            name: name.map(String::from),
            did: Did::SavedRack(rack.into()),
        };
        let mut all = Beside::default();
        let now = |all: &Beside| Now {
            beside: Arc::new(beside(all)),
            ..Now::default()
        };
        all.add(line(412, "a2", Some("Moss"), 1_798_453_200_000, "Growl 2"));
        let one = now(&all);
        all.add(line(413, "a2", Some("Moss"), 1_798_453_200_000, "Between"));
        all.add(line(415, "a3", None, 1_798_453_260_000, "Dust"));
        let mut written = json(now(&all).beside_since(&Now::default()).unwrap());
        written["beside"].as_array_mut().unwrap().remove(1);
        assert_eq!(written, example("dawai-beside"));
        // Only what's new comes.
        let new = json(now(&all).beside_since(&one).unwrap());
        assert_eq!(new["beside"].as_array().unwrap().len(), 2);
        assert_eq!(one.beside_since(&one), None);
    }

    /// Those from before the oldest change that a window is sent have no place in its list.
    #[test]
    fn a_window_gets_no_line_older_than_its_oldest_change() {
        let you = Who::new("p1");
        let mut song = Song::new(nodes());
        let mut all = Beside::default();
        let mut adds = |after: u64| {
            all.add(BesideLine {
                after,
                date: 0,
                who: Who::new("a2"),
                name: None,
                did: Did::SavedRack("Growl".into()),
            });
            all.clone()
        };
        adds(0);
        let whole = |song: &Song, all: &Beside| {
            let newest = song.since(0).next_back().unwrap().number;
            let now = Now {
                beside: Arc::new(beside(all)),
                ..Now::default()
            };
            let mut out = whole(newest, song, &now, &you, |_| vec![]);
            out.extend(whole_ends(std::iter::empty()));
            let whole = json(out);
            let after = |line: &Json| line["after"].as_u64().unwrap();
            let lines = whole["beside"].as_array().unwrap().iter().map(after);
            let oldest = whole["happened"][0]["change"]["edit"].as_u64().unwrap();
            (oldest, lines.collect::<Vec<_>>())
        };
        for n in 1..=210 {
            let step = Step::set(Id::SONG, "name", format!("Song {n}"));
            let by = By::new(&you, 1_798_000_000_000, 1);
            let number = song.edit(vec![step], by).unwrap().unwrap();
            if n % 10 > 0 {
                continue;
            }
            let all = adds(number);
            // As long as nothing is left out of the list, one from before the first change has a place too.
            if n == 100 {
                assert_eq!(whole(&song, &all), (1, (0..=10).map(|n| n * 10).collect()));
            }
            if n == 210 {
                assert_eq!(whole(&song, &all), (11, (2..=21).map(|n| n * 10).collect()));
            }
        }
    }

    /// Each line has the tracks it's about, and those that are gone have their names beside the list: the name they went with.
    #[test]
    fn what_happened_names_its_tracks_also_those_that_are_gone() {
        let you = Who::new("p1");
        let by = || By::new(&you, 1_798_000_000_000, 1);
        let mut song = Song::new(nodes());
        let [bass, hats, dust] = [(); 3].map(|()| song.new_id(Kind::Track));
        for (order, (id, name)) in [(bass, "Bass"), (hats, "Hats"), (dust, "Dust")]
            .into_iter()
            .enumerate()
        {
            let fields = [
                ("name", Value::Text(name.into())),
                ("colour", Value::Whole(1)),
                ("order", Value::Whole(order as i64 + 1)),
            ];
            song.edit(vec![Step::make(id, fields)], by()).unwrap();
        }
        song.edit(vec![Step::set(bass, "name", "Sub")], by())
            .unwrap();
        let all = [bass, hats, dust].map(|id| Step::set(id, "colour", 2));
        song.edit(all.to_vec(), by()).unwrap();
        song.edit(vec![Step::Remove(dust)], by()).unwrap();
        let tracks_of = |change: &Change| {
            let ids = change.facts.iter().map(Fact::id);
            let mut ids: Vec<Id> = ids.filter(|id| id.kind() == Kind::Track).collect();
            ids.sort();
            ids.dedup();
            ids
        };
        let (told, gone, _) = happened(
            song.since(0).next_back().unwrap().number,
            &song,
            &you,
            tracks_of,
        );
        let told: Vec<Json> = told.into_iter().map(|one| json(one.into())).collect();
        assert_eq!(told[3]["tracks"], json!([bass.to_string()]));
        assert_eq!(
            told[4]["tracks"],
            json!([bass.to_string(), hats.to_string(), dust.to_string()])
        );
        assert_eq!(told[4]["change"]["lines"].as_array().unwrap().len(), 3);
        // Bass is only renamed, so the window finds it in the song.
        assert_eq!(Json::from(gone), json!({ dust.to_string(): "Dust" }));
    }

    #[test]
    fn a_whole_song_has_what_the_example_has() {
        let example = example("dawai-whole-back");
        let now = Now {
            racks: Arc::new(example["racks"].clone()),
            people: example["people"].clone(),
            waiting: example["waiting"].clone(),
            plays: example["plays"].clone(),
            loops: example["loop"].clone(),
            play_marker: example["play_marker"].clone(),
            solo: example["solo"].clone(),
            bars: example["bars"].clone(),
            playback: example["playback"].clone(),
            saving: example["saving"].clone(),
            troubles: example["troubles"].clone(),
            busy: example["busy"].clone(),
            volume: example["volume"].clone(),
            next: example["next"].clone(),
            moved: example["moved"].clone(),
            taken: example["taken"].clone(),
            recording: example["recording"].clone(),
            tempo_taken: example["tempo_taken"].clone(),
            turned_on: example["turned_on"].clone(),
            beside: Arc::new(example["beside"].clone()),
            given: example["given"].clone(),
            players: example["players"].clone(),
            keeps: example["keeps"].clone(),
            exports: example["exports"].clone(),
            not_loaded: example["not_loaded"].clone(),
            failed: example["failed"].clone(),
            measuring: example["measuring"].clone(),
            louder: example["louder"].clone(),
            versions: Arc::default(),
            your_name: example["your_name"].clone(),
            song_in: example["song_in"].clone(),
            song_number: example["song_number"].clone(),
        };
        let answers = [
            Answer::done(5, None, &MadeUp::new()),
            Answer::done(
                6,
                Some(416),
                &[("?note".into(), "x70".parse().unwrap())].into(),
            ),
            Answer::no(
                7,
                plain(7, "There's nothing to cancel", Some("Undo it instead")),
            ),
        ];
        let mut out = whole(416, &Song::new(nodes()), &now, &Who::new("p1"), |_| vec![]);
        out.extend(whole_ends(answers.iter()));
        let mut written = json(out);
        // The records and what happened have tests of their own.
        for name in ["song", "happened", "gone"] {
            written[name] = example[name].clone();
        }
        assert_eq!(written, example);
    }

    /// Its words can be said better without a change to the example. The rest is what a panel is made from.
    #[test]
    fn every_note_tool_is_told() {
        fn without_words(mut json: Json) -> Json {
            for word in ["about", "help"] {
                json.as_object_mut().expect("it's an object").remove(word);
            }
            if let Some(settings) = json.get_mut("settings") {
                let all = std::mem::take(settings.as_array_mut().expect("it's a list"));
                *settings = all.into_iter().map(without_words).collect();
            }
            json
        }
        let list = json(node_list(&nodes(), &[clap()]));
        let told = list["note_tools"].as_array().expect("it's a list");
        let ids: Vec<&str> = told.iter().filter_map(|tool| tool["id"].as_str()).collect();
        let all: Vec<&str> = note_tools().iter().map(|tool| tool.id).collect();
        assert_eq!(ids, all);
        let example = example("dawai-nodes");
        for theirs in example["note_tools"].as_array().expect("it's a list") {
            let ours = told.iter().find(|tool| tool["id"] == theirs["id"]);
            let ours = ours.unwrap_or_else(|| panic!("no {}", theirs["id"]));
            assert_eq!(without_words(ours.clone()), without_words(theirs.clone()));
        }
        assert_eq!(list["sounds"], example["sounds"]);
        // A new tool can have a unit that the window can't write yet.
        for setting in note_tools().iter().flat_map(|tool| &tool.settings) {
            assert!(
                unit_of(setting).is_some(),
                "{}: {}",
                setting.id,
                setting.unit
            );
        }
    }

    /// Called as the one that comes with dawai. Which nodes it's made of isn't told.
    fn clap() -> Ready {
        let first = r#"{"dawai":"sound","version":1,"name":"Clap","sort":"drum","short":"Three hands, one room","about":"Three bursts of noise.","words":[]}"#;
        Ready::read("clap", first, &nodes()).expect("it's right")
    }

    fn some_exports() -> Vec<Export> {
        let done = |over, silent, files| ExportIs::Done {
            seconds: 126.4,
            over,
            silent,
            files,
            broke: (over > 0).then(|| "Echo".into()).into_iter().collect(),
        };
        let failed = ExportIs::Failed("the disk is full".into());
        let all = [
            ("Rain song.wav", "p1", done(412, vec![(1, 2), (9, 9)], None)),
            ("Rain song stems", "p1", done(0, vec![], Some(6))),
            ("Rain song 2.wav", "p1", failed),
            ("Rain song 3.wav", "a1", ExportIs::Cancelled),
            ("Rain song 4.wav", "a1", ExportIs::Going(0.6204)),
            ("Rain song stems 2", "p1", ExportIs::Waiting),
        ];
        let all = (1..).zip(all).map(|(number, (name, by, how))| Export {
            number,
            name: name.into(),
            by: Who::new(by),
            by_name: "Moss".into(),
            bars: (number == 3).then_some((17, 32)),
            folder: (number == 3).then(|| "Bounces".into()),
            apart: match number {
                1 => Apart {
                    off: vec!["Bass cutoff".into(), "Lead level".into()],
                    moved: vec!["Energy".into()],
                    players: vec!["gaps".into()],
                },
                _ => Apart::default(),
            },
            how,
        });
        all.collect()
    }

    #[test]
    fn a_measurement_is_written_as_in_the_examples() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let quarters = |from, to| (Ticks::from_quarters(from), Ticks::from_quarters(to));
        let track = |of: &str, silent, notes, on_kick| crate::OfTrack {
            id: id(of),
            silent,
            notes,
            on_kick,
            goes_nowhere: of == "t13",
        };
        let found = Measured {
            loudness: Some(-10.84),
            peak: Some(-1.02),
            over: 12,
            balance: [
                Some(-9.1),
                Some(-4.2),
                Some(-11.3),
                Some(-10.0),
                Some(-14.4),
                None,
            ],
            tracks: vec![
                track("t10", None, 16, Some(0)),
                track("t11", None, 32, None),
                track("t12", Some("muted"), 0, None),
                track("t13", None, 4, None),
            ],
            clashes: Some(vec![Clash {
                tracks: [id("t10"), id("t11")],
                hz: (45.0, 90.5),
                at: vec![quarters(64.0, 64.5), quarters(66.25, 67.0)],
            }]),
        };
        let one = |how| Measurement {
            number: 3,
            what: ToMeasure::WholeSong,
            aim: None,
            bars: (1, 64),
            after: 416,
            not_landed: vec![],
            missing: vec![],
            how,
        };
        let failed = MeasurementIs::Failed {
            why: "Dust/Grains broke on the way".into(),
            broke: Some(Broke {
                node: id("n70"),
                name: "Dust/Grains".into(),
                track: Some(id("t12")),
            }),
        };
        let done = Measurement {
            not_landed: vec![415, 416],
            missing: vec!["Rain".into()],
            ..one(MeasurementIs::Done(Box::new(found)))
        };
        let going = Measurement {
            what: ToMeasure::FourBars,
            bars: (21, 24),
            ..one(MeasurementIs::Going(0.4049))
        };
        let push = |how| Measurement {
            what: ToMeasure::Push,
            aim: Some(-9.0),
            ..one(how)
        };
        let trying = MeasurementIs::Trying {
            nth: 2,
            done: 0.4049,
        };
        let too_far = MeasurementIs::Found(FoundPush {
            push: 24.0,
            loudness: -9.8,
            is_reached: false,
            end: Some(End::Up),
        });
        for (name, one) in [
            ("dawai-measuring", Some(done)),
            ("dawai-measuring-trying", Some(push(trying))),
            ("dawai-measuring-push", Some(push(too_far))),
            ("dawai-measuring-going", Some(going)),
            ("dawai-measuring-failed", Some(one(failed))),
            ("dawai-measuring-none", None),
        ] {
            let now = Now {
                measuring: measuring::told(one.as_ref()),
                ..Now::default()
            };
            // Nobody has been told anything yet, so nothing is news too.
            let before = Now {
                measuring: "something".into(),
                ..Now::default()
            };
            let [written] = &now.since(&before)[..] else {
                panic!("it's one message");
            };
            assert_eq!(json(written.clone()), example(name));
        }
    }

    #[test]
    fn a_ramp_of_the_tempo_is_written_as_in_the_example() {
        let taken = TempoTaken {
            by: TempoBy::Ramp {
                cue: None,
                from: (Ticks(0), 120.0),
                to: (Ticks::from_quarters(136.5), 96.0),
            },
            who: Who::new("a2"),
            told_at: Ticks(0),
        };
        let now = Now {
            tempo_taken: tempo_taken(Some(&taken)),
            ..Now::default()
        };
        let written = json(now.tempo_taken_since(&Now::default()).unwrap());
        assert_eq!(numbers(&written), numbers(&example("dawai-tempo_taken")));
    }

    #[test]
    fn a_macro_that_moves_the_tempo_is_written_as_in_the_example() {
        let taken = TempoTaken {
            by: TempoBy::Macro {
                node: "n30".parse().unwrap(),
                to: 110.0,
            },
            who: Who::new("p1"),
            told_at: Ticks(0),
        };
        let now = Now {
            tempo_taken: tempo_taken(Some(&taken)),
            ..Now::default()
        };
        let written = json(now.tempo_taken_since(&Now::default()).unwrap());
        assert_eq!(written, example("dawai-tempo_taken-macro"));
    }

    #[test]
    fn what_turning_automation_back_on_ended_is_written_as_in_the_example() {
        let id = |id: &str| id.parse::<Id>().unwrap();
        let ended = |setting: &str, who, is_player| EndedByIt {
            node: id("n21"),
            setting: setting.into(),
            who: Who::new(who),
            is_player,
        };
        let one = |id, who, track, ended, left| TurnedOn {
            id,
            who: Who::new(who),
            after: 411 + id,
            track,
            ended,
            left,
        };
        let held = ((id("n13"), "level".into()), Who::new("p1"));
        let mut many = vec![ended("cutoff", "a2", false), ended("reso", "a3", true)];
        let first = one(1, "a2", Some(id("t10")), vec![], vec![held.clone()]);
        let mut all = vec![first, one(2, "p1", None, many.clone(), vec![])];
        let now = |all: &[TurnedOn]| Now {
            turned_on: turned_on(all.iter()),
            ..Now::default()
        };
        let before = now(&all);
        let written = json(before.turned_on_since(&Now::default()).unwrap());
        assert_eq!(written, example("dawai-turned_on"));
        assert_eq!(before.turned_on_since(&before), None);

        // Only what's new comes, and of very many some are only counted.
        many.resize(23, ended("cutoff", "a2", false));
        many.push(ended("reso", "a3", true));
        all.push(one(3, "p1", None, many, vec![held; 21]));
        all.remove(0);
        let written = json(now(&all).turned_on_since(&before).unwrap());
        let new = written["turned_on"].as_array().unwrap();
        let [new] = new.as_slice() else {
            panic!("it's one: {written}");
        };
        assert_eq!(new["ended"].as_array().unwrap().len(), 20);
        assert_eq!(new["more_ended"], json!({"ramps": 3, "players": 1}));
        assert_eq!(new["more_left"], 1);
    }

    #[test]
    fn what_a_file_is_told_is_the_example() {
        assert_eq!(json(ready(None)), example("dawai-ready"));
        assert_eq!(json(ready(Some(1536044))), example("dawai-ready-sound"));
        assert_eq!(json(took(1 << 20)), example("dawai-took"));
        let file = "00c5a4c1d2e3f405162738495a6b7c8d.wav";
        assert_eq!(
            json(read(file, "break 120bpm", None)),
            example("dawai-read")
        );
        let same = "a12".parse().ok();
        let again = read(file, "break 120bpm 2", same);
        assert_eq!(json(again), example("dawai-read-same"));
        let wrong = "notes.pdf: This isn't a sound file dawai can read";
        let fix = "Use a WAV, AIFF, FLAC, MP3 or M4A file";
        let no = NotTaken::new(crate::Cant::NotSound, wrong, fix);
        assert_eq!(json(no_file(&no)), example("dawai-no-file"));
        let wrong = "break 120bpm.wav: Its disk isn't answering";
        let fix = "Look whether it's connected, and then try again";
        let no = NotTaken::new(crate::Cant::NotAnswering, wrong, fix);
        assert_eq!(json(no_file(&no)), example("dawai-no-sound"));
        assert_eq!(json(read_rack(3, "Growl")), example("dawai-read-rack"));
        let wrong = "This rack isn't in the browser any more";
        let no = NotTaken::new(crate::Cant::Gone, wrong, "Choose another one");
        assert_eq!(json(no_file(&no)), example("dawai-no-rack"));
    }

    #[test]
    fn a_waveform_is_the_example() {
        // It dies away evenly, with more digits than are told.
        let part = |n: u8| 1.0 - f32::from(n) / 120.0;
        let sound = Waveform {
            seconds: 0.480_4,
            parts: (0..120).map(part).collect(),
        };
        assert_eq!(json(waveform(8, &sound)), example("dawai-waveform"));
    }

    #[test]
    fn what_the_app_is_told_of_a_picked_folder_is_the_example() {
        let folder = json(picked(PickFor::Browse, 7, "Drums"));
        assert_eq!(folder, example("dawai-picked"));
        let song = json(picked(PickFor::Song, 9, "Intro"));
        assert_eq!(song, example("dawai-picked-song"));
        let no = not_picked(CantPick::AnotherApp);
        assert_eq!(json(no), example("dawai-no-folder"));
    }

    #[test]
    fn a_song_opened_at_a_version_says_how_that_went() {
        let says = |at_version| {
            let opened = Opened {
                by: Some("You"),
                before: Some("First song"),
                song: Some(12),
                notes: &[],
                at_version: Some(at_version),
            };
            let song = ("7c1f9e.2", "7c1f9e", opened);
            json(hello(song, "w1", "p1", &["edit", "undo"], None))
        };
        let opened = says(AtVersion::Opened {
            version: 2,
            change: Some(128),
            made: Some(5),
        });
        assert_eq!(opened, example("dawai-hello-version"));
        let why = "damaged";
        let cant = says(AtVersion::Cant { version: 2, why });
        assert_eq!(cant, example("dawai-hello-cant"));
        let same = says(AtVersion::Opened {
            version: 2,
            change: None,
            made: None,
        });
        assert_eq!(same["at_version"], json!({"version": 2}));
    }

    /// A new example has to get a test here too.
    #[test]
    fn every_example_is_looked_at() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let source = [
            include_str!("messages.rs"),
            include_str!("browse.rs"),
            include_str!("inside.rs"),
            include_str!("older.rs"),
            include_str!("racks.rs"),
            include_str!("versions.rs"),
        ]
        .concat();
        // The second is in tests/players.rs. The last two are the window's part of "Save as": #2266 writes them here too.
        let elsewhere = [
            "dawai-nodes",
            "dawai-taken-player",
            "dawai-saving_as",
            "dawai-song_number",
        ];
        for file in std::fs::read_dir(folder).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            let name = name.trim_end_matches(".json");
            if name.starts_with("dawai-") && !elsewhere.contains(&name) {
                assert!(source.contains(&format!("\"{name}\"")), "{name}");
            }
        }
    }
}
