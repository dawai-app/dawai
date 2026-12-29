//! What isn't on a track, in full: the song itself, rows, samples and the smaller things.
use super::Room;
use super::outline::{clip_in_short, knob, sections, time_change};
use super::page::{Block, Line, Rest};
use super::values::Reading;
use crate::NotHere;
use crate::about::{capital, counted, from_outside, in_order, shown_name, slices, time_in};
use crate::cuts::Measure;
use crate::performed;
use crate::places::{Bars, Note, Rows};
use crate::players::{self, LoopAt};
use crate::tempo;
use song::{Id, Kind, Record};
use stage::{InLoop, LoopPlays, PlayerIs, PlayersSetting};

/// One that has a name of its own to ask for it by.
fn named(text: String, id: Id, shows: Vec<Id>) -> Line {
    let rest = Rest::Named(id.to_string());
    Line { text, shows, rest }
}

/// Tempos, signatures, sections, rows and players.
pub fn whole_song(reading: &Reading) -> Block {
    let song = reading.song;
    let mut head = format!("The song is called {}", shown_name(song, Id::SONG));
    if let Some(key) = song.value(Id::SONG, "key") {
        head.push_str(&format!(", in {}", reading.value(None, Some(&key))));
    }
    if let Some(aim) = song.value(Id::SONG, "aim") {
        head.push_str(&format!(", aiming for {aim} LUFS"));
    }
    if let Some(end) = song.set_end() {
        let end = reading.names.bars().place(end);
        head.push_str(&format!(", with its end set at {end}"));
    }
    let mut lines = vec![];
    let by_time = |kind| {
        let mut all: Vec<Id> = song.of(kind).map(|(id, _)| id).collect();
        all.sort_by_key(|id| time_in(song, *id, "at"));
        all
    };
    for id in by_time(Kind::Tempo)
        .into_iter()
        .chain(by_time(Kind::Signature))
    {
        let what = time_change(reading, id);
        let text = format!("  {what} from {} ({id})", reading.starts(id));
        lines.push(named(text, id, vec![id]));
    }
    let names = sections(reading).into_iter();
    for (id, text) in by_time(Kind::Section).into_iter().zip(names) {
        lines.push(named(format!("  section {text}"), id, vec![id]));
    }
    for id in in_order(song, Kind::Row) {
        lines.push(named(format!("  row {}", reading.short(id)), id, vec![]));
    }
    for (id, _) in song.of(Kind::Player) {
        lines.push(named(format!("  player {}", reading.short(id)), id, vec![]));
    }
    Block {
        name: "song".into(),
        head,
        shows: vec![Id::SONG],
        lines,
        ..Block::default()
    }
}

/// `gaps (y7), a player on Drums/Four, by Juniper: running, in loop 12, at bar 17`, the notes of that loop, and its code.
pub fn a_player(reading: &Reading, id: Id) -> Block {
    let song = reading.song;
    let [by, code] = ["by", "code"].map(|field| song.value(id, field));
    let text = |value: &Option<song::Value>| Some(value.as_ref()?.text()?.to_string());
    let mut head = format!(
        "{}, a player on {}, by {}",
        reading.short(id),
        players::on_called(song, &reading.names, id),
        text(&by).unwrap_or("someone".into())
    );
    let mut lines = vec![];
    let mut says = |text: String| {
        let rest = Rest::Lost;
        let shows = vec![];
        lines.push(Line { text, shows, rest });
    };
    if let Some(room) = reading.room.filter(|room| room.while_playing) {
        let is = players::how_it_is(room.stage, &reading.names, id, room.name_of);
        head += &format!(": {is}");
        if let PlayerIs::Running {
            in_loop: Some(one), ..
        } = room.stage.player(id)
        {
            what_it_gives(reading, room, id, &one)
                .into_iter()
                .for_each(&mut says);
        }
    }
    says("Its code:".into());
    let code = text(&code).unwrap_or_default();
    code.lines().for_each(|line| says(line.into()));
    // It only counts as seen if the code is there to its end.
    if let Some(last) = lines.last_mut() {
        last.shows.push(id);
    }
    Block {
        name: reading.names.name(id),
        head,
        lines,
        ..Block::default()
    }
}

/// What a running player gives in the loop that plays, and what of it is heard.
fn what_it_gives(reading: &Reading, room: &Room, id: Id, one: &InLoop) -> Vec<String> {
    let (stage, sound) = (room.stage, reading.sound);
    let (begins, _) = stage.fours_in_the_song(one.began.song);
    let at = LoopAt::new(sound, id, begins);
    let mut lines = vec![];
    if let LoopPlays::Given(gave) = &one.plays {
        if let Some(notes) = &gave.notes {
            let clip = players::clip_of(sound, id).and_then(|clip| sound.get(clip));
            let notes = at.notes(sound, clip.and_then(Record::owner), notes);
            lines.push(match notes.is_empty() {
                true => "It gives no notes in this loop, so its clip is silent.".into(),
                false => "Its notes in this loop:".into(),
            });
            lines.extend(notes);
        }
        let given = stage.given();
        for (name, notes) in &gave.tracks {
            let track = players::track_called(sound, name);
            let notes = at.notes(sound, track, notes);
            let gives = match notes.len() {
                0 => "silence".into(),
                n => format!("{}: {}", counted(n, "note"), players::some_of(notes)),
            };
            let by = given.iter().find(|given| Some(given.track) == track);
            let instead = match by {
                Some(by) if by.player != id => {
                    let other = shown_name(sound, by.player);
                    format!(". Not heard, because {other} gives it notes")
                }
                None if track.is_some() => ". Not heard, because the track is stopped".into(),
                _ => String::new(),
            };
            lines.push(format!("{name} gets {gives}{instead}"));
        }
    }
    let settings = stage.settings_of(id).into_iter();
    lines.extend(settings.map(|(node, setting, is)| {
        let name = reading.names.setting(node, &setting);
        let who = |by| (room.name_of)(by);
        match is {
            PlayersSetting::Heard => {
                let now = stage.is_stored_at(node, &setting).map(performed::rounded);
                let now = now.map(|is| players::value_called(reading, (node, &setting), &is));
                format!("It moves {name}: {} now", now.unwrap_or("nowhere".into()))
            }
            PlayersSetting::Held { by } => format!(
                "It isn't heard on {name}, because {} moved that. Once it's given back, start the player again",
                who(&by)
            ),
            PlayersSetting::GivenBack { by } => format!(
                "It leaves {name} alone, because {} gave that back. Starting it again ends that",
                who(&by)
            ),
            PlayersSetting::Other(other) => format!(
                "It isn't heard on {name}, because {} moves that",
                shown_name(sound, other)
            ),
            PlayersSetting::IsGone => format!(
                "It leaves {name} alone, because that isn't the setting any more that its code was written for. New code or a new start ends that"
            ),
        }
    }));
    let all = one.put_right.iter();
    lines.extend(all.map(|one| players::put_right(reading, one)));
    lines
}

/// Anything that isn't a track, a clip, a node, a curve or a player.
pub fn other(reading: &Reading, id: Id) -> Block {
    let song = reading.song;
    let owner = |id| song.get(id).and_then(Record::owner);
    let on = |clip| owner(clip).map_or(String::new(), |track| shown_name(song, track));
    let mut lines = vec![];
    let shows = vec![id];
    let head = match id.kind() {
        Kind::Tempo | Kind::Signature => {
            let from = reading.starts(id);
            let room = reading.room.filter(|room| room.while_playing);
            let moved = room.filter(|_| id.kind() == Kind::Tempo);
            let moved = moved.and_then(|room| tempo::moved(room.stage, room.name_of));
            let moved = moved.map_or(String::new(), |moved| format!(". {moved}"));
            format!(
                "{} ({id}): {} from {from}{moved}",
                id.kind(),
                time_change(reading, id)
            )
        }
        Kind::Section => format!("section {} from {}", reading.short(id), reading.starts(id)),
        Kind::Row => {
            for clip in song.naming_of(id, Kind::Clip) {
                let text = format!("  {}, on {}", clip_in_short(reading, clip), on(clip));
                lines.push(named(text, clip, vec![]));
            }
            let clips = counted(lines.len(), "clip");
            format!("{}, a row of the grid with {clips}", reading.short(id))
        }
        Kind::Sample => sample(reading, id, &mut lines),
        Kind::Note => {
            let clip = owner(id);
            let note = song.get(id).and_then(Note::from);
            let text = clip.zip(note).map(|(clip, note)| {
                let rows = owner(clip).map(|track| Rows::of_track(song, track));
                let bars = Bars::of_clip(song, clip);
                let written = note.written(&bars, &rows.unwrap_or_default());
                format!("{written} ({id}), a note in {}", reading.names.name(clip))
            });
            text.unwrap_or_default()
        }
        kind => {
            let record = song.get(id);
            let fields = record.iter().flat_map(|record| record.fields());
            let fields = fields.map(|(field, value)| (field.to_string(), value));
            let fields = fields.map(|(name, value)| {
                let value = reading.value(None, Some(value));
                format!("{} {value}", name.trim_start_matches("set."))
            });
            let fields = fields.collect::<Vec<_>>().join(", ");
            let article = if kind == Kind::Entry { "an" } else { "a" };
            format!("{id}, {article} {kind}: {fields}")
        }
    };
    Block {
        name: reading.names.name(id),
        head,
        shows,
        lines,
        ..Block::default()
    }
}

/// `break (a3), a sample: from break.wav, 2.000 s, 44100 Hz, 2 channels`, and a line for each slice.
fn sample(reading: &Reading, id: Id, lines: &mut Vec<Line>) -> String {
    let field = |field| reading.song.value(id, field);
    let shown = |name| field(name).map_or(String::new(), |v| reading.value(None, Some(&v)));
    let whole = |name| field(name).and_then(|value| value.whole()).unwrap_or(0);
    let measure = Measure::of(reading.song, id);
    for (n, slice) in slices(reading.song, id).into_iter().enumerate() {
        let at = reading.song.value(slice, "set.at");
        let at = at.and_then(|at| at.whole()).unwrap_or(0);
        let at = measure.written(measure.shown(at));
        let text = format!("  slice {} ({slice}) starts at {at}", n + 1);
        lines.push(named(text, slice, vec![slice]));
    }
    let seconds = whole("frames") as f64 / whole("rate").max(1) as f64;
    // Its own `file` says nothing: that's a fingerprint of 64 letters.
    let source = field("source").and_then(|source| source.text().map(from_outside));
    let source = source.filter(|source| !source.is_empty());
    let from = source.map_or(String::new(), |source| format!("from {source}, "));
    let mut text = format!(
        "{}, a sample: {from}{seconds:.3} s, {} Hz, {}",
        reading.short(id),
        shown("rate"),
        counted(whole("channels") as usize, "channel"),
    );
    for (name, words) in [("beats", "beats long"), ("root", "is its root note")] {
        if field(name).is_some() {
            text.push_str(&format!(", {} {words}", shown(name)));
        }
    }
    let mut not_loaded = reading.room.iter().flat_map(|room| room.not_loaded);
    if let Some((_, why)) = not_loaded.find(|(sample, _)| *sample == id) {
        text.push_str(&format!(". {}", silent(why)));
    }
    text
}

/// `It's missing, so what plays it is silent`
fn silent(why: &NotHere) -> String {
    let is = capital(&why.it_is());
    match why {
        NotHere::Loading => format!("{is}, so what plays it is silent until then"),
        NotHere::Missing => format!("{is}, so what plays it is silent"),
        NotHere::CantBeRead(why) => {
            let mut why = why.trim_end_matches('.').chars();
            let first = why.next().map(|first| first.to_lowercase().to_string());
            let first = first.unwrap_or_default();
            format!("{is}: {first}{}. What plays it is silent", why.as_str())
        }
        NotHere::DoesntFit { needs, used, limit } => {
            let [needs, used, limit] = [needs, used, limit].map(|bytes| bytes.div_ceil(1_000_000));
            format!(
                "{is}: it needs {needs} MB, and the other samples use {used} of {limit} MB. What plays it is silent"
            )
        }
    }
}

/// A macro: its knob, and what it moves.
pub fn a_macro(reading: &Reading, id: Id) -> Block {
    let cables = reading.song.naming_of(id, Kind::Cable);
    Block {
        name: reading.names.name(id),
        head: knob(reading, id),
        shows: cables.chain([id]).collect(),
        ..Block::default()
    }
}
