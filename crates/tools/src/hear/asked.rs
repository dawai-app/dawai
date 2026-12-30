//! What an agent wants to hear: some bars, rows or clips of the grid, or one note through a track.
use super::listed::Listed;
use crate::Refusal;
use crate::about::{few, in_order, listed, shown_name, time_in, track_of};
use crate::cue::nothing_in;
use crate::names::Names;
use crate::places::{self, Rows};
use crate::players::{clip_of, on_called};
use serde_json::{Map, Value};
use song::{Id, Kind, Records};
use time::Ticks;

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Bars(Bars),
    /// What's playing now, of these tracks. None of them means all that's heard. And which of them get a line.
    Now(Vec<Id>, Listed),
    Grid(Grid),
    Note(Note),
    /// A sample by itself, slice by slice.
    Sample(Id),
    /// The first loops of a player. One on the song or on a setting has the bars, of the whole mix.
    Player(Id, Option<Bars>),
}

/// Rows and clips of the grid, heard once round.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// At most one on a track.
    pub clips: Vec<Id>,
    /// The rows and clips that were named, as they're called.
    pub named: Vec<String>,
    /// Only rows were named.
    pub are_rows: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    pub from: Ticks,
    pub to: Ticks,
    /// The first and the last bar.
    pub bars: (i64, i64),
    /// None of them means the whole mix.
    pub tracks: Vec<Id>,
    /// Which tracks get a line. Only `main` in `what` makes it fewer than those that are measured.
    pub listed: Listed,
    /// The loudness to find the limiter's push for, in LUFS.
    pub aim: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub track: Id,
    /// Its start means nothing.
    pub note: places::Note,
}

pub fn read(names: &Names, fields: &Map<String, Value>) -> Result<Asked, Refusal> {
    let text = |name| fields.get(name).and_then(Value::as_str);
    let what = fields.get("what").and_then(Value::as_array);
    let what = what.into_iter().flatten().filter_map(Value::as_str);
    let what: Vec<&str> = what.collect();
    let with = ["bars", "note", "aim"].into_iter();
    let with: Vec<&str> = with.filter(|name| text(*name).is_some()).collect();
    if let Some(player) = player_alone(names, &what, &with)? {
        let bars = bars_of_a_player(names, player, &with, text("bars"))?;
        return Ok(Asked::Player(player, bars));
    }
    if text("aim").is_some() {
        let note = text("note").is_some();
        if let Some(grid) = what
            .iter()
            .find_map(|name| in_grid(names, name))
            .filter(|_| !note)
        {
            let name = grid.called(names);
            let wrong =
                format!(r#""aim" is for bars of the whole mix, so it can't go with {name}"#);
            return Err(Refusal::new(wrong, "Leave one of them out"));
        }
        if let Some(with) = match note {
            true => Some("note"),
            // With `main` it's the whole mix all the same.
            false => (!what.is_empty() && !what.iter().any(|name| is_main(names, name)))
                .then_some("what"),
        } {
            let wrong = format!(r#""aim" is for the whole mix, so it can't go with "{with}""#);
            return Err(Refusal::new(wrong, "Leave one of them out"));
        }
    }
    if let (Some(_), None, Some(bars)) = (text("aim"), text("bars"), whole_song(names)) {
        let wrong =
            r#""aim" needs "bars", because a part of the song needs another push than all of it"#;
        let fix = format!(r#"The whole song is "bars": "{bars}""#);
        return Err(Refusal::new(wrong, fix));
    }
    if let (Some(_), None) = (text("aim"), text("bars")) {
        let wrong = r#""aim" needs "bars", and the timeline is empty"#;
        return Err(Refusal::new(wrong, "Put clips on it first"));
    }
    match (text("bars"), text("note")) {
        (None, None) => match sample_alone(names, &what)? {
            Some(sample) => Ok(Asked::Sample(sample)),
            None => grid(names, &what),
        },
        (Some(_), Some(_)) => Err(Refusal::new(
            r#""bars" and "note" don't go together"#,
            "Use one of them",
        )),
        (Some(bars), None) => {
            let (from, to) = names.bars().read_stretch(bars)?;
            let mut tracks = vec![];
            for name in what {
                // A track first: a row can have the same name as one, or as the final mix.
                let grid = in_grid(names, name).filter(|_| !is_track(names, name));
                if let Some(grid) = grid {
                    let wrong = format!(
                        r#"{} goes round by itself, so it takes no "bars""#,
                        grid.called(names)
                    );
                    return Err(Refusal::new(wrong, "Leave them out"));
                }
                if let Some(sample) = sample_called(names, name).filter(|_| !is_track(names, name))
                {
                    let name = names.name(sample.of());
                    let wrong = format!(r#"{name} is a sample, so it takes no "bars""#);
                    return Err(Refusal::new(wrong, "Leave them out"));
                }
                let track = track(names, name)?;
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
            let (tracks, listed) = the_mix_or_tracks(tracks);
            let bars = (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1)));
            Ok(Asked::Bars(Bars {
                from,
                to,
                bars,
                tracks,
                listed,
                aim: text("aim").map(|aim| loudness(names, aim)).transpose()?,
            }))
        }
        (None, Some(note)) => {
            let one = "A note goes through one track";
            let fix = r#"Use "what": ["bass"]"#;
            let [name] = what[..] else {
                return Err(Refusal::new(one, fix));
            };
            if let Some(sample) = sample_called(names, name).filter(|_| !is_track(names, name)) {
                let name = names.name(sample.of());
                let wrong = format!("{name} is a sample, and a note goes through a track");
                let fix = r#"Name the track that plays it, or leave "note" out"#;
                return Err(Refusal::new(wrong, fix));
            }
            let track = track(names, name)?;
            if track == Id::MAIN {
                let wrong = format!("{one}, and {} has no notes", names.name(track));
                return Err(Refusal::new(wrong, fix));
            }
            // As a line of a clip has it, but without a start.
            let rows = Rows::of_track(names.records, track);
            let read = places::Note::read(&format!("1 {note}"), names.bars(), &rows);
            let note = read.map_err(|_| {
                let fix = r#"Use pitch, length in beats and velocity: "C2 2 v100""#;
                Refusal::new(format!("\"{}\" isn't a note", note.trim()), fix)
            })?;
            Ok(Asked::Note(Note { track, note }))
        }
    }
}

fn is_main(names: &Names, name: &str) -> bool {
    is_track(names, name) && track(names, name).is_ok_and(|track| track == Id::MAIN)
}

/// With `main` among them it's the whole mix, and the others are only those that get a line.
fn the_mix_or_tracks(mut tracks: Vec<Id>) -> (Vec<Id>, Listed) {
    if !tracks.contains(&Id::MAIN) {
        return (tracks, Listed::All);
    }
    tracks.retain(|track| *track != Id::MAIN);
    (vec![], Listed::Named(tracks))
}

fn whole_mix(names: &Names) -> Refusal {
    let name = names.name(Id::MAIN);
    let fix = r#"Leave "what" out to hear it"#;
    Refusal::new(format!("{name} is the whole mix"), fix)
}

/// What a name is in the grid.
#[derive(Clone, Copy)]
enum InGrid {
    Row(Id),
    Clip(Id),
}

impl InGrid {
    fn called(self, names: &Names) -> String {
        match self {
            InGrid::Row(row) => names.row(row),
            InGrid::Clip(clip) => names.name(clip),
        }
    }
}

fn in_grid(names: &Names, name: &str) -> Option<InGrid> {
    if let Some(row) = names.row_called(name) {
        return Some(InGrid::Row(row));
    }
    let thing = names.find_one_of(name, &[Kind::Track]).ok()?;
    let id = thing.id;
    // By its id, or it was found above.
    if id.kind() == Kind::Row && thing.part.is_none() {
        return Some(InGrid::Row(id));
    }
    let is_clip = id.kind() == Kind::Clip && thing.part.is_none();
    let record = names.records.get(id).filter(|_| is_clip)?;
    record.get("row").map(|_| InGrid::Clip(id))
}

/// A sample, or one slice of it.
#[derive(Clone, Copy)]
enum Sample {
    Whole(Id),
    Slice(Id),
}

impl Sample {
    fn of(self) -> Id {
        match self {
            Sample::Whole(sample) | Sample::Slice(sample) => sample,
        }
    }
}

fn sample_called(names: &Names, name: &str) -> Option<Sample> {
    let thing = names.find_one_of(name, &[Kind::Sample]).ok()?;
    if thing.part.is_some() {
        return None;
    }
    match thing.id.kind() {
        Kind::Sample => Some(Sample::Whole(thing.id)),
        // A sampler's list has entries too.
        Kind::Entry => {
            let of = names.records.get(thing.id)?.owner()?;
            (of.kind() == Kind::Sample).then_some(Sample::Slice(of))
        }
        _ => None,
    }
}

/// The sample that's asked for, without `bars` and `note`. A row or a clip of the grid comes first, and a track is
/// refused there anyway.
fn sample_alone(names: &Names, what: &[&str]) -> Result<Option<Id>, Refusal> {
    let mut samples = what
        .iter()
        .filter(|name| in_grid(names, name).is_none())
        .filter_map(|name| sample_called(names, name));
    let Some(sample) = samples.next() else {
        return Ok(None);
    };
    let name = names.name(sample.of());
    if what.len() > 1 {
        let wrong = format!("{name} is a sample, and hear takes one of those by itself");
        return Err(Refusal::new(wrong, "Leave the others out"));
    }
    match sample {
        Sample::Whole(sample) => Ok(Some(sample)),
        Sample::Slice(_) => Err(Refusal::new(
            "hear measures all the slices of a sample at once",
            format!(r#"Use "what": [{}]"#, serde_json::json!(name)),
        )),
    }
}

/// The player that's asked for. A row or a clip of the grid comes first, then a sample, and with one of these fields a track.
fn player_alone(names: &Names, what: &[&str], with: &[&str]) -> Result<Option<Id>, Refusal> {
    let mut players = what.iter().filter_map(|name| {
        let thing = names.find_one_of(name, &[Kind::Player]).ok()?;
        let is_one = thing.id.kind() == Kind::Player && thing.part.is_none();
        let is_other = || {
            in_grid(names, name).is_some()
                || sample_called(names, name).is_some()
                || !with.is_empty() && is_track(names, name)
        };
        (is_one && !is_other()).then_some(thing.id)
    });
    let Some(player) = players.next() else {
        return Ok(None);
    };
    let name = shown_name(names.records, player);
    if what.len() > 1 {
        let wrong = format!("{name} is a player, and hear takes one of those by itself");
        return Err(Refusal::new(wrong, "Leave the others out"));
    }
    Ok(Some(player))
}

/// The most bars that a player on the song or on a setting is measured over: four of its loops.
const MOST_OF_A_PLAYER: i64 = 16;

/// The bars for one on the song or on a setting. One on a clip has none, because its loops are counted from the clip's start.
fn bars_of_a_player(
    names: &Names,
    player: Id,
    with: &[&str],
    bars: Option<&str>,
) -> Result<Option<Bars>, Refusal> {
    let records = names.records;
    let name = shown_name(records, player);
    let is_on_clip = clip_of(records, player).is_some();
    let mut with = with.to_vec();
    with.retain(|field| is_on_clip || *field != "bars");
    if !with.is_empty() {
        let fields: Vec<String> = with.iter().map(|field| format!("\"{field}\"")).collect();
        let fix = match with[..] {
            ["note" | "aim"] => "Leave it out",
            _ => "Leave them out",
        };
        let wrong = format!("{name} is a player, so it takes no {}", fields.join(" or "));
        return Err(Refusal::new(wrong, fix));
    }
    if is_on_clip {
        return Ok(None);
    }
    let Some(bars) = bars else {
        let on = on_called(records, names, player);
        let wrong = format!("{name} is on {on}, so say which bars");
        return Err(Refusal::new(wrong, r#"Use "bars": "17-24""#));
    };
    let (from, to) = names.bars().read_stretch(bars)?;
    let bars = (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1)));
    if bars.1 - bars.0 >= MOST_OF_A_PLAYER {
        let wrong = format!("{name} is measured over {MOST_OF_A_PLAYER} bars at most");
        return Err(Refusal::new(wrong, "Ask for fewer"));
    }
    Ok(Some(Bars {
        from,
        to,
        bars,
        tracks: vec![],
        listed: Listed::All,
        aim: None,
    }))
}

pub fn is_track(names: &Names, name: &str) -> bool {
    let thing = names.find_one_of(name, &[Kind::Track]);
    thing.is_ok_and(|thing| thing.id.kind() == Kind::Track && thing.part.is_none())
}

/// Whether this names a row or a clip of the grid.
pub fn is_in_grid(names: &Names, name: &str) -> bool {
    in_grid(names, name).is_some()
}

/// What's played without `bars` and `note`. There a name means a row or a clip first, and a track last.
pub fn grid(names: &Names, what: &[&str]) -> Result<Asked, Refusal> {
    let records = names.records;
    let (mut clips, mut named, mut tracks) = (vec![], vec![], vec![]);
    let mut are_rows = true;
    for name in what {
        let Some(found) = in_grid(names, name) else {
            let track = track(names, name)?;
            if !tracks.contains(&track) {
                tracks.push(track);
            }
            continue;
        };
        let more: Vec<Id> = match found {
            InGrid::Row(row) => {
                let mut all = in_order(records, Kind::Clip);
                all.retain(|&clip| {
                    records.value(clip, "row").and_then(|row| row.id()) == Some(row)
                });
                if all.is_empty() {
                    return Err(nothing_in(row, records, names));
                }
                all
            }
            InGrid::Clip(clip) => {
                are_rows = false;
                vec![clip]
            }
        };
        let called = found.called(names);
        if !named.contains(&called) {
            named.push(called);
        }
        for clip in more {
            if !clips.contains(&clip) {
                clips.push(clip);
            }
        }
    }
    if clips.is_empty() {
        let (tracks, listed) = the_mix_or_tracks(tracks);
        return Ok(Asked::Now(tracks, listed));
    }
    if tracks.contains(&Id::MAIN) {
        return Err(whole_mix(names));
    }
    let owner = |clip: Id| records.get(clip).and_then(|clip| clip.owner());
    if let Some(&track) = tracks.first() {
        let name = names.name(track);
        let mut its = in_order(records, Kind::Clip);
        its.retain(|&clip| owner(clip) == Some(track) && records.value(clip, "row").is_some());
        let its: Vec<String> = its.into_iter().map(|clip| names.name(clip)).collect();
        let fix = match its.is_empty() {
            true => "Leave it out".into(),
            false => format!(
                "Leave it out, or name one of its clips in the grid: {}",
                listed(&its)
            ),
        };
        let wrong = format!(
            "{name} is a track, and {} goes round by itself",
            few(&named)
        );
        return Err(Refusal::new(wrong, fix));
    }
    for (at, &clip) in clips.iter().enumerate() {
        let track = owner(clip);
        if let Some(&other) = clips[..at].iter().find(|&&other| owner(other) == track) {
            let of = track.map_or_else(String::new, |track| names.name(track));
            let fix = format!("Leave out {} or {}", names.name(clip), names.name(other));
            return Err(Refusal::new(format!("{of} plays one clip at a time"), fix));
        }
    }
    Ok(Asked::Grid(Grid {
        clips,
        named,
        are_rows,
    }))
}

/// The bars from the first to the song's end, such as `1-96`. Nothing for an empty timeline.
fn whole_song(names: &Names) -> Option<String> {
    Some(written(1, last_bar(names.records, names.bars())?))
}

/// The bar in which the song ends. Nothing for an empty timeline.
pub fn last_bar(records: &Records, bars: &places::Bars) -> Option<i64> {
    let end = records.last_clip_ends().and(records.ends_at())?;
    Some(bars.bar(Ticks(end.0 - 1)))
}

/// `-9 LUFS`, a plain `-9`, or `song` for the song's aim. It takes what `song.aim` takes.
fn loudness(names: &Names, text: &str) -> Result<f64, Refusal> {
    let words = text.trim().to_lowercase().replace('\u{a0}', " ");
    let song = names.records;
    if words == "song" {
        let aim = song.value(Id::SONG, "aim").and_then(|aim| aim.number());
        return aim.ok_or_else(|| {
            let fix =
                r#"Give one here, such as "-9 LUFS", or set it: {"set": {"song.aim": "-9 LUFS"}}"#;
            Refusal::new("The song has no aim", fix)
        });
    }
    let number = words.strip_suffix("lufs").unwrap_or(&words).trim();
    let number = number.parse::<f64>().ok();
    let Some(number) = number.filter(|x| x.is_finite()) else {
        let wrong = format!(r#""{}" isn't a loudness"#, text.trim());
        let fix = r#"Use "aim": "-9 LUFS", or "song" for the song's aim"#;
        return Err(Refusal::new(wrong, fix));
    };
    if let Some(refusal) = crate::edit::aim_refused(song, text) {
        return Err(refusal);
    }
    Ok(number)
}

/// A whole track. For anything else it says which track to use.
fn track(names: &Names, name: &str) -> Result<Id, Refusal> {
    let cant = |what: &str| format!("hear can't take {what} yet");
    track_for(names, name, "what", None, &cant)
}

/// The same for whatever takes tracks in this field. `bars` is what was asked for beside it, and `cant` says that it can't
/// take `a clip`.
pub fn track_for(
    names: &Names,
    name: &str,
    field: &str,
    bars: Option<&str>,
    cant: &dyn Fn(&str) -> String,
) -> Result<Id, Refusal> {
    let thing = names.find_one_of(name, &[Kind::Track])?;
    let id = thing.id;
    if id.kind() == Kind::Track && thing.part.is_none() {
        return Ok(id);
    }
    let Some(track) = track_of(names.records, id) else {
        if id.kind() == Kind::Row {
            let fix = format!("Use the name of a track, such as \"{field}\": [\"bass\"]");
            return Err(Refusal::new(cant("a row"), fix));
        }
        let wrong = format!("\"{}\" isn't a track", name.trim());
        let fix = format!("Use the name of a track, such as \"{field}\": [\"bass\"]");
        return Err(Refusal::new(wrong, fix));
    };
    let what = format!("\"{field}\": [\"{}\"]", names.name(track));
    let beside = bars.map_or(String::new(), |bars| format!(", \"bars\": \"{bars}\""));
    if id.kind() != Kind::Clip {
        let fix = format!("Use its track: {what}{beside}");
        return Err(Refusal::new(cant("a node"), fix));
    }
    let time = |field| time_in(names.records, id, field);
    Err(match time("at").zip(time("for")) {
        Some((at, long)) => {
            let bar = |at| names.bars().bar(at);
            let (first, last) = (bar(at), bar(Ticks(at.0 + long.0 - 1)));
            let bars = written(first, last);
            let fix = format!("Use its track and its bars: {what}, \"bars\": \"{bars}\"");
            Refusal::new(cant("a clip"), fix)
        }
        // In the grid it has no bars, and nobody hears it yet.
        None => Refusal::new(cant("a clip"), format!("Use its track: {what}{beside}")),
    })
}

/// `17-24`, or `17`.
pub fn written(first: i64, last: i64) -> String {
    match first == last {
        true => first.to_string(),
        false => format!("{first}-{last}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::small;
    use serde_json::json;

    fn says(fields: Value) -> String {
        let small = small();
        let names = Names::new(small.made.song().records());
        match read(&names, fields.as_object().unwrap()) {
            Ok(asked) => format!("{asked:?}"),
            Err(refusal) => refusal.to_string(),
        }
    }

    #[test]
    fn bars_of_the_mix_or_of_some_tracks() {
        let small = small();
        let names = Names::new(small.made.song().records());
        let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        let some = |tracks| {
            Asked::Bars(Bars {
                from: bar(3),
                to: bar(5),
                bars: (3, 4),
                tracks,
                listed: Listed::All,
                aim: None,
            })
        };
        assert_eq!(read(json!({"bars": "3-4"})), Ok(some(vec![])));
        assert_eq!(read(json!({"bars": "3-4", "what": []})), Ok(some(vec![])));
        let twice = json!({"bars": "3-4", "what": ["Bass", "bass"]});
        assert_eq!(read(twice), Ok(some(vec![small.bass])));
        // With `main` it's the whole mix, and the others only say which get a line.
        for (what, named) in [
            (json!(["main"]), vec![]),
            (json!(["bass", "Master"]), vec![small.bass]),
        ] {
            let Ok(Asked::Bars(bars)) = read(json!({"bars": "3-4", "what": what})) else {
                panic!("it's bars");
            };
            assert_eq!(
                (bars.tracks, bars.listed),
                (vec![], Listed::Named(named.clone()))
            );
            let now = Asked::Now(vec![], Listed::Named(named));
            assert_eq!(read(json!({"what": what})), Ok(now));
        }
        let aimed = read(json!({"bars": "3-4", "what": ["main"], "aim": "-9"}));
        assert!(matches!(aimed, Ok(Asked::Bars(Bars { aim: Some(_), .. }))));
    }

    /// dawai refuses to add a second thing of one name, but a song can come to have them.
    #[test]
    fn a_sample_and_a_track_of_one_name() {
        let mut small = small();
        let fields = [
            ("name", "Bass".into()),
            ("file", "bass.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 48_000i64.into()),
            ("channels", 1i64.into()),
        ];
        let sample = small.made.make(Kind::Sample, fields);
        let names = Names::new(small.made.song().records());
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        let alone = read(json!({"what": ["bass"]}));
        assert_eq!(alone, Ok(Asked::Sample(sample)));
        let Ok(Asked::Bars(bars)) = read(json!({"what": ["bass"], "bars": "1"})) else {
            panic!("with bars it's the track");
        };
        assert_eq!(bars.tracks, [small.bass]);
    }

    #[test]
    fn without_bars_a_track_is_what_it_plays_now() {
        let small = small();
        let names = Names::new(small.made.song().records());
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        assert_eq!(read(json!({})), Ok(Asked::Now(vec![], Listed::All)));
        let bass = json!({"what": ["bass", "Bass"]});
        assert_eq!(read(bass), Ok(Asked::Now(vec![small.bass], Listed::All)));
    }

    #[test]
    fn one_note_is_read_as_a_clip_has_it() {
        let small = small();
        let names = Names::new(small.made.song().records());
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        for (note, velocity) in [("C2 2 v100", 100), ("c2 2", 96)] {
            let Ok(Asked::Note(asked)) = read(json!({"what": ["bass"], "note": note})) else {
                panic!("it's a note");
            };
            assert_eq!(asked.track, small.bass);
            let note = asked.note;
            assert_eq!((note.pitch, note.velocity), (36, velocity));
            assert_eq!(note.length, Ticks::from_quarters(2.0));
        }
    }

    #[test]
    fn each_refusal_says_what_to_use() {
        let one = r#"A note goes through one track. Use "what": ["bass"]."#;
        for (fields, want) in [
            (
                json!({"what": ["main", "Row 1"]}),
                r#"Master is the whole mix. Leave "what" out to hear it."#,
            ),
            (
                json!({"bars": "1", "note": "C2 2"}),
                r#""bars" and "note" don't go together. Use one of them."#,
            ),
            (json!({"note": "C2 2"}), one),
            (json!({"note": "C2 2", "what": ["bass", "pads"]}), one),
            (
                json!({"note": "C2 2", "what": ["main"]}),
                r#"A note goes through one track, and Master has no notes. Use "what": ["bass"]."#,
            ),
            (
                json!({"note": "C2 loud", "what": ["bass"]}),
                r#""C2 loud" isn't a note. Use pitch, length in beats and velocity: "C2 2 v100"."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/answer"]}),
                r#"hear can't take a clip yet. Use its track and its bars: "what": ["Bass"], "bars": "1-8"."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/idea"]}),
                r#"Bass/Idea goes round by itself, so it takes no "bars". Leave them out."#,
            ),
            (
                json!({"bars": "1", "what": ["Row 1"]}),
                r#"Row 1 goes round by itself, so it takes no "bars". Leave them out."#,
            ),
            (
                json!({"aim": "-9", "what": ["Row 1"]}),
                r#""aim" is for bars of the whole mix, so it can't go with Row 1. Leave one of them out."#,
            ),
            (
                json!({"what": ["bass", "Row 1"]}),
                r#"Bass is a track, and Row 1 goes round by itself. Leave it out, or name one of its clips in the grid: Bass/Idea."#,
            ),
            (
                json!({"what": ["bass/answer"]}),
                r#"hear can't take a clip yet. Use its track and its bars: "what": ["Bass"], "bars": "1-8"."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/filter"]}),
                r#"hear can't take a node yet. Use its track: "what": ["Bass"]."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/filter.cutoff"]}),
                r#"hear can't take a node yet. Use its track: "what": ["Bass"]."#,
            ),
            (
                json!({"bars": "1", "what": ["Energy"]}),
                r#""Energy" isn't a track. Use the name of a track, such as "what": ["bass"]."#,
            ),
            (
                json!({"bars": "4-3"}),
                "\"4-3\" isn't a stretch of bars. Write the first and the last bar: 17-24.",
            ),
        ] {
            assert_eq!(says(fields), want);
        }
        let gone = says(json!({"bars": "1", "what": ["bas"]}));
        assert!(
            gone.starts_with("There's nothing called \"bas\". "),
            "{gone}"
        );
    }

    #[test]
    fn a_player_is_heard_by_itself_with_bars_unless_its_on_a_clip() {
        let mut small = small();
        let mut player = |name: &str, on: Id| {
            let fields = [
                ("name", name.into()),
                ("on", on.into()),
                ("code", "function loop() { return [] }".into()),
                ("seed", 1i64.into()),
                ("by", "Fern".into()),
            ];
            small.made.make(Kind::Player, fields)
        };
        let gaps = player("gaps", small.idea);
        let breaks = player("breaks", Id::SONG);
        let names = Names::new(small.made.song().records());
        let read = |fields: Value| {
            let read = read(&names, fields.as_object().unwrap());
            read.map_err(|no| no.to_string())
        };
        assert_eq!(
            read(json!({"what": ["Gaps"]})),
            Ok(Asked::Player(gaps, None))
        );
        let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
        let bars = |first, last| Bars {
            from: bar(first),
            to: bar(last + 1),
            bars: (first, last),
            tracks: vec![],
            listed: Listed::All,
            aim: None,
        };
        for (text, first, last) in [("17-24", 17, 24), ("2-17", 2, 17)] {
            let asked = Asked::Player(breaks, Some(bars(first, last)));
            assert_eq!(read(json!({"what": ["breaks"], "bars": text})), Ok(asked));
        }
        for (fields, want) in [
            (
                json!({"what": ["bass", "gaps"]}),
                "gaps is a player, and hear takes one of those by itself. Leave the others out.",
            ),
            (
                json!({"what": ["gaps"], "bars": "1-2"}),
                r#"gaps is a player, so it takes no "bars". Leave them out."#,
            ),
            (
                json!({"what": ["gaps"], "note": "C2 1"}),
                r#"gaps is a player, so it takes no "note". Leave it out."#,
            ),
            (
                json!({"what": ["gaps"], "bars": "1-2", "aim": "-9"}),
                r#"gaps is a player, so it takes no "bars" or "aim". Leave them out."#,
            ),
            (
                json!({"what": ["breaks"]}),
                r#"breaks is on the song, so say which bars. Use "bars": "17-24"."#,
            ),
            (
                json!({"what": ["breaks"], "bars": "1-17"}),
                "breaks is measured over 16 bars at most. Ask for fewer.",
            ),
            (
                json!({"what": ["breaks"], "bars": "1-2", "aim": "-9"}),
                r#"breaks is a player, so it takes no "aim". Leave it out."#,
            ),
        ] {
            assert_eq!(read(fields), Err(want.into()));
        }
    }

    #[test]
    fn a_row_needs_clips_and_a_track_plays_one_at_a_time() {
        let mut small = small();
        let row = [("name", "Row 2".into()), ("order", 2.0.into())];
        let second = small.made.make(Kind::Row, row);
        let other = small.made.grid_clip(small.bass, "Other", second);
        let row = [("name", "Row 3".into()), ("order", 3.0.into())];
        small.made.make(Kind::Row, row);
        let names = Names::new(small.made.song().records());
        let says = |what: &[&str]| {
            let fields = json!({ "what": what });
            let read = read(&names, fields.as_object().unwrap());
            read.expect_err("it's refused").to_string()
        };
        assert_eq!(
            says(&["Row 3"]),
            "Row 3 has no clips. These have some: Row 1, Row 2."
        );
        let (idea, other) = (names.name(small.idea), names.name(other));
        assert_eq!(
            says(&["Row 1", "Row 2"]),
            format!("Bass plays one clip at a time. Leave out {other} or {idea}.")
        );
    }
}
