//! `hear`: plays some bars where nobody hears it, and measures them.
//!
//! - `asked` reads what an agent wants to hear.
//! - `in_time` measures the sound while it's rendered, and gives up early if it takes too long.
//! - `player` has a player's first loops run, and hears those.
//! - `along` cuts some bars into their sections, and says how loud each is.
//! - `silence` knows why a track is silent, with `recordings` for one that only plays those, and `say` puts it all in words.
//!
//! The song is only needed for a moment. The rest happens where the program renders, and whoever asked waits for it on a
//! thread of its own.
use crate::about::{
    capital, few, in_order, info, inside, plain_spaces, shown_name, time_in, track_of,
};
use crate::edit::{self, Tried};
use crate::feeds_back;
use crate::look::values::Reading;
use crate::names::Names;
use crate::performed::{MOST_NAMES, away, together};
use crate::places::Bars;
use crate::{Call, Dawai, GoesOn, Later, Refusal};
use asked::Asked;
pub(crate) use asked::{track_for, written};
pub use in_time::loudness;
use in_time::{Among, Cut, Heard};
pub(crate) use in_time::{Pace, Stopped};
use push::Aimed;
pub use push::{Find, Push, Reach};
use serde_json::json;
pub(crate) use silence::{Why, held_up, is_muted};
use song::{Hold, Id, Kind, NoteNames, Records, Song, Value};
use stage::{OnTrack, Stage};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use time::{TICKS_PER_QUARTER, Ticks};

mod along;
mod asked;
mod boxes;
mod in_time;
mod kick;
mod player;
mod push;
mod recordings;
mod sample;
mod say;
pub(crate) mod silence;

/// What of a song.
#[derive(Clone, Debug, PartialEq)]
pub enum ToHear {
    /// Some of the timeline.
    Bars {
        from: Ticks,
        to: Ticks,
        /// Each of these is listened to by itself too, after its level.
        tracks: Vec<Id>,
        /// Only these are in the final mix. The others play too, so that a bass still ducks, but nobody hears them.
        only_these: bool,
        /// Clips of the grid. If there are any, each plays as if launched at the song's start, `from` is 0, and no other
        /// track plays anything. If there are none, it's the timeline.
        launched: Vec<Id>,
        /// The notes that a player gives a track in the place of what's written, for all of this. Then no other track plays
        /// anything. If its clip is in the grid, that's launched too.
        given: Option<(Id, stage::NotesGiven)>,
    },
    /// The same stretch with only these tracks heard. After each of them comes what arrives at Master, before anything on it.
    Arriving {
        from: Ticks,
        to: Ticks,
        tracks: Vec<Id>,
    },
    /// One note through one track, and nothing else, until it has rung out. The track is listened to by itself too.
    Note {
        track: Id,
        pitch: i64,
        velocity: i64,
        long: Ticks,
    },
}

/// What's rendered, a piece at a time.
pub trait Sound {
    /// Samples a second.
    fn rate(&self) -> u32;
    /// How many there will be. That can become more while a note rings out.
    fn samples(&self) -> usize;
    /// The next piece: the final mix, and then each track that was asked for. They're equally long. Nothing once it's over.
    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]>;
    /// Whether it was stopped while something could still be heard.
    fn still_sounding(&self) -> bool;
    /// The nodes that broke up to now, and were switched off.
    fn broken(&mut self) -> Vec<Id>;
    /// The song it's played from.
    fn song(&self) -> &Records;
    /// The pitch of every note each of those tracks plays in there.
    fn pitches(&self) -> Vec<Vec<i64>>;
    /// Where each note begins in there and its pitch, for every track, also one that isn't listened to. Only for bars.
    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)>;
    /// Looks for the push that reaches an aim, by playing the same bars again. It's only asked of bars.
    fn find_push(&mut self, _: &Find) -> Result<Push, String> {
        Err("it can't try another push".into())
    }
}

/// Is given the sound once it's there, or why it can't be played. It takes as long as it takes, so not on the thread that
/// has the song.
pub type Listens = Box<dyn FnOnce(Result<&mut dyn Sound, String>) + Send>;

/// The longest a whole call takes, so that it's under the 50 seconds an agent waits.
pub(crate) const MOST: Duration = Duration::from_secs(45);
/// If nothing has come by then, nothing will in time.
const GIVES_UP: Duration = Duration::from_secs(48);
/// How often it looks whether there's still someone to do it for.
const LOOKS: Duration = Duration::from_millis(250);
/// With an `aim` the bars are played about this many times over.
const AIM_TIMES: f64 = 6.0;

/// What's known of a track before it's heard.
struct Track {
    id: Id,
    name: String,
    /// Why it's silent, if it is.
    why: Why,
    goes_nowhere: bool,
    /// Other tracks go into it.
    is_fed: bool,
    /// How the song's key spells its notes.
    spelled: NoteNames,
}

/// Where `hear` is once it has had the song.
pub(crate) enum Halfway {
    Answer(Later),
    /// It waits for a player's code, without the song. Then it needs the song again.
    Again(Box<dyn FnOnce(GoesOn) -> Result<Again, Refusal> + Send>),
}

type Again = Box<dyn FnOnce(&mut Call) -> Result<Later, Refusal> + Send>;

/// All of it at once, for whoever has the song to themselves, such as a test.
pub fn hear(call: &mut Call) -> Result<Later, Refusal> {
    match in_turns(call)? {
        Halfway::Answer(later) => Ok(later),
        Halfway::Again(waits) => waits(&|| Ok(()))?(call),
    }
}

pub(crate) fn in_turns(call: &mut Call) -> Result<Halfway, Refusal> {
    let called = Instant::now();
    let tried = match ["steps", "try"]
        .iter()
        .any(|name| call.fields.contains_key(*name))
    {
        true => Some(edit::as_if(call).map_err(|no| Refusal {
            wrong: plain_spaces(&no.wrong),
            fix: plain_spaces(&no.fix),
        })?),
        false => None,
    };
    let song = Played::new(call.dawai, tried);
    let asked = asked::read(&Names::new(&song.records), call.fields)?;
    let later = match asked {
        Asked::Player(player) => return player::hear(call, song, player, called),
        Asked::Bars(asked) => some_bars(call.dawai, song, asked, None, called),
        Asked::Grid(asked) => once_round(call.dawai, song, asked, called),
        Asked::Note(asked) => one_note(call.dawai, song, asked, called),
        Asked::Sample(asked) => sample::hear(call.dawai, song, asked, called),
    };
    later.map(Halfway::Answer)
}

/// What goes round by itself: clips of the grid, or a player's loops.
struct Round {
    /// What the reply begins with.
    first: String,
    too_long: Refusal,
    launched: Vec<Id>,
    given: Option<(Id, stage::NotesGiven)>,
    /// A player gives this track nothing, and what to say of it then.
    no_notes: Option<(Id, String)>,
    /// What to say of the timeline's automation. A clip there has its own place in it, so nothing.
    automated: Option<fn(&Names, &[Track], i64) -> String>,
}

/// The song that's played: a copy, with every edit in it, also those that wait to land.
struct Played {
    records: Records,
    /// What the reply says of steps that are only tried, after what waits to land.
    tried: String,
}

impl Played {
    fn new(dawai: &dyn Dawai, tried: Option<Tried>) -> Played {
        let song = || dawai.stage().song().records().clone();
        let Some(tried) = tried else {
            return Played {
                records: song(),
                tried: String::new(),
            };
        };
        let steps = match (tried.steps, &tried.in_try) {
            (0, _) => None,
            (1, _) => Some("your step".to_string()),
            (n, _) => Some(format!("your {n} steps")),
        };
        let own = tried.in_try.map(|name| format!("your try {}", json!(name)));
        let many = tried.steps > 1 || own.is_some() && steps.is_some();
        let which: Vec<String> = own.into_iter().chain(steps).collect();
        let which = capital(&which.join(" and "));
        let mut says = match (&tried.song, many) {
            (Some(_), false) => format!(" {which} is in it too, but not in the song."),
            (Some(_), true) => format!(" {which} are in it too, but not in the song."),
            (None, false) => format!(" {which} changes nothing, so this is the song as it is."),
            (None, true) => " Your steps change nothing, so this is the song as it is.".into(),
        };
        if !tried.left_out.is_empty() {
            let lines: Vec<String> = tried
                .left_out
                .iter()
                .map(|one| format!("{one}. "))
                .collect();
            says += &format!(" {}{}", lines.concat(), edit::private::reads::NOT_IN_THIS);
        }
        let then = tried.song;
        Played {
            records: then.unwrap_or_else(song),
            tried: says,
        }
    }

    /// What to call a track. One that's only tried is never said by its id: there's nothing with that id afterwards.
    fn name(&self, names: &Names, stage: &Stage, track: Id) -> String {
        match stage.song().records().get(track) {
            Some(_) => names.name(track),
            None => shown_name(&self.records, track),
        }
    }
}

/// Clips of the grid, as long as the longest of their loops.
fn once_round(
    dawai: &mut dyn Dawai,
    song: Played,
    grid: asked::Grid,
    called: Instant,
) -> Result<Later, Refusal> {
    let records = &song.records;
    let names = Names::new(records);
    let loops = grid
        .clips
        .iter()
        .filter_map(|&clip| time_in(records, clip, "loop"));
    let to = loops.max().unwrap_or_default();
    let clips = grid.clips.iter();
    let tracks = heard_with(
        records,
        clips.filter_map(|&clip| records.get(clip)?.owner()),
    );
    let asked = asked::Bars {
        from: Ticks(0),
        to,
        bars: (1, names.bars().bar(Ticks(to.0 - 1))),
        tracks,
        aim: None,
    };
    let stage = dawai.stage();
    let first = grid_line(stage, &grid, &names.bars().beats(to), to, &names) + &song.tried;
    let round = Round {
        first: first + &player::not_in_it(stage, &names, |clip| grid.clips.contains(&clip)),
        too_long: too_long_round(&grid, &names),
        launched: grid.clips,
        given: None,
        no_notes: None,
        automated: Some(automated_by_the_timeline),
    };
    some_bars(dawai, song, asked, Some(round), called)
}

/// These tracks and what they go into, such as a group or a shared reverb, in the song's order.
fn heard_with(records: &Records, tracks: impl IntoIterator<Item = Id>) -> Vec<Id> {
    let mut heard: HashSet<Id> = tracks.into_iter().collect();
    let reading = Reading::of(records);
    for track in heard.clone() {
        heard.extend(reaches(records, &reading, track));
    }
    let mut tracks = in_order(records, Kind::Track);
    tracks.retain(|id| *id != Id::MAIN && heard.contains(id));
    tracks
}

fn some_bars(
    dawai: &mut dyn Dawai,
    song: Played,
    asked: asked::Bars,
    round: Option<Round>,
    called: Instant,
) -> Result<Later, Refusal> {
    let stage = dawai.stage();
    let records = &song.records;
    let names = Names::new(records);
    let only_these = round.is_none() && !asked.tracks.is_empty();
    let listed_already = round.is_some() || only_these;
    let tracks = match listed_already {
        true => asked.tracks,
        false => {
            let mut all = in_order(records, Kind::Track);
            all.retain(|id| *id != Id::MAIN);
            all
        }
    };
    let (from, to, bars) = (asked.from, asked.to, asked.bars);
    let aimed = asked.aim.map(|aim| push::aimed(&names, aim)).transpose()?;
    let reading = Reading::of(records);
    let known: Vec<Track> = tracks
        .iter()
        .map(|&track| Track {
            id: track,
            name: song.name(&names, stage, track),
            why: why_silent(&names, track, (from, to), round.as_ref()),
            goes_nowhere: records.goes_nowhere(track),
            is_fed: reading.arrives(track),
            spelled: names.notes,
        })
        .collect();
    let heard: Vec<String> = match only_these {
        true => known.iter().map(|track| track.name.clone()).collect(),
        false => vec![],
    };
    let mut first = match &round {
        Some(round) => round.first.clone(),
        None => {
            let mut first = first_line(stage, bars, &heard) + &song.tried;
            first += &elsewhere(stage, &names);
            // One that only goes into what's asked for is in it too.
            let is_heard = |track: Id| {
                let into = || reaches(records, &reading, track);
                !only_these
                    || tracks.contains(&track)
                    || into().iter().any(|to| tracks.contains(to))
            };
            first += &player::not_in_it(stage, &names, |clip| {
                let owner = records.get(clip).and_then(|clip| clip.owner());
                player::is_between(records, clip, (from, to)) && owner.is_some_and(is_heard)
            });
            first
        }
    };
    if stage.tempo_taken().is_some() {
        first += "\nThe tempo is moved now. This is measured at the song's own.";
    }
    let master = names.name(Id::MAIN);
    let not_loaded = not_loaded(dawai, records, &tracks);
    let map = stage::time_map(records);
    let ends = bar_ends(&names, from, bars);
    let (one, last) = bars;
    // Before a list of all its beats is made, which for millions of bars takes hundreds of megabytes.
    if let Some(round) = round.as_ref().filter(|_| last - one >= MOST_BARS) {
        return Err(round.too_long.clone());
    }
    if last - one >= MOST_BARS {
        let some = written(one, one + 7);
        return Err(Refusal::new(
            "That's more than hear can do at once",
            format!(
                "Ask for fewer bars, such as \"{some}\". If that's still too much, the answer says how many fit"
            ),
        ));
    }
    let kick = kick::Kick::of(&names);
    let (compared, fed) = compared(records, &tracks);
    let clashing = Clashing {
        tracks: compared,
        fed,
        from,
        to,
        bars: names.bars().clone(),
        only_two: only_these && tracks.len() == 2,
    };
    // Only for bars of the timeline: what goes round has no sections.
    let stretches = match round {
        Some(_) => along::Stretches::default(),
        None => {
            let listened: Vec<(Id, &str)> =
                known.iter().map(|one| (one.id, &one.name[..])).collect();
            let span = (from, to);
            along::stretches(records, names.bars(), &listened, only_these, span, bars)
        }
    };
    let among = Among {
        ends: stretches.ends(),
        all: tracks.clone(),
        tracks: clashing.tracks.clone(),
        map,
        from,
        to,
        only: match known[..] {
            [Track { id, is_fed, .. }] if !is_fed => Some(id),
            _ => None,
        },
    };
    let cut = Cut {
        start: from != Ticks(0),
        end: true,
    };
    let to_hear = ToHear::Bars {
        from,
        to,
        tracks,
        only_these,
        launched: round
            .as_ref()
            .map_or_else(Vec::new, |round| round.launched.clone()),
        given: round.as_ref().and_then(|round| round.given.clone()),
    };
    // What the tracks play besides what's in these bars.
    let besides = match &round {
        Some(round) => {
            let says = round.automated;
            says.map_or_else(String::new, |says| says(&names, &known, bars.1))
        }
        None => {
            let heard: Vec<Id> = known.iter().map(|one| one.id).collect();
            let starts = stage::time_map(records).seconds(from).0;
            feeds_back::heard_from_later(records, &heard, starts, bars.0, !only_these)
        }
    };
    let round_too_long = round.map(|round| round.too_long);
    let aim = aimed.as_ref().map(|aimed| (aimed.limiter, aimed.aim));
    let measured = measured(
        dawai,
        song.records,
        to_hear,
        cut,
        Some(among),
        None,
        aim,
        called,
    )?;
    Ok(Box::new(move |goes_on| {
        let aims = aimed.is_some();
        let heard = measured(goes_on, &|fits| {
            round_too_long
                .clone()
                .unwrap_or_else(|| too_long(bars, &ends, fits, aims))
        })?;
        if let Some((Push::OutOfTime, _)) = &heard.push {
            return Err(busy());
        }
        Ok(reply(
            &first,
            &master,
            known,
            &heard,
            &clashing,
            &stretches,
            &kick,
            &not_loaded,
            aimed.as_ref(),
            &besides,
        ))
    }))
}

fn why_silent(names: &Names, track: Id, bars: (Ticks, Ticks), round: Option<&Round>) -> Why {
    let is_grid = round.is_some_and(|round| !round.launched.is_empty());
    let why = Why::new(names, track, (!is_grid).then_some(bars));
    match round.and_then(|round| round.no_notes.as_ref()) {
        Some((of, says)) if *of == track => why.with_no_notes(says),
        _ => why,
    }
}

/// `Row 1, once round from silence: 4 bars, after #417. Only its clips play.`
fn grid_line(stage: &Stage, grid: &asked::Grid, beats: &str, long: Ticks, names: &Names) -> String {
    let bars = names.bars();
    let last = bars.bar(long);
    let long = match bars.start_of(last) == Some(long) {
        true if last == 2 => "1 bar".into(),
        true => format!("{} bars", last - 1),
        false if beats == "1" => "1 beat".into(),
        false => format!("{beats} beats"),
    };
    let after = newest(stage.song()).map_or(String::new(), |newest| format!(", after {newest}"));
    let only = match (grid.are_rows, grid.named.len(), grid.clips.len()) {
        (true, 1, _) => "Only its clips play.",
        (true, _, _) => "Only their clips play.",
        (false, _, 1) => "Only it plays.",
        _ => "Only they play.",
    };
    let named = few(&grid.named);
    format!("{named}, once round from silence: {long}{after}. {only}") + &waiting(stage)
}

fn too_long_round(grid: &asked::Grid, names: &Names) -> Refusal {
    let named = few(&grid.named);
    let fix = grid.clips.first().map_or_else(String::new, |&clip| {
        format!(
            r#"Name fewer of its clips: "what": [{}]"#,
            json!(names.name(clip))
        )
    });
    Refusal::new(
        format!("{named} would take too long to play once round"),
        fix,
    )
}

/// For clips of the grid, when a curve of the timeline moves a setting of a track that's heard, or of Master.
fn automated_by_the_timeline(names: &Names, heard: &[Track], last: i64) -> String {
    let records = names.records;
    let mut settings = vec![];
    for (id, curve) in records.of(Kind::Curve) {
        // One in a clip is the clip's own. One without points is no curve.
        if curve.owner().is_some() || records.naming_of(id, Kind::Point).next().is_none() {
            continue;
        }
        let node = curve.get("node").and_then(Value::id);
        let setting = curve.get("setting").and_then(Value::text);
        let Some((node, setting)) = node.zip(setting) else {
            continue;
        };
        let is_heard = |node| {
            let track = track_of(records, node);
            track.is_some_and(|on| on == Id::MAIN || heard.iter().any(|one| one.id == on))
        };
        // A macro is on no track: it counts when it goes into one that's heard.
        let mut cables = records.naming_of(node, Kind::Cable);
        let moves = cables.any(|cable| {
            let end = |field| records.value(cable, field).and_then(|end| end.id());
            end("from") == Some(node) && end("to").is_some_and(is_heard)
        });
        if !is_heard(node) && !(track_of(records, node).is_none() && moves) {
            continue;
        }
        let name = names.setting(node, setting);
        if !settings.contains(&name) {
            settings.push(name);
        }
    }
    if settings.is_empty() {
        return String::new();
    }
    let bars = match last {
        1 => "bar 1".into(),
        last => format!("bars 1-{last}"),
    };
    let settings = together(&settings);
    format!(
        "\n\nThe timeline's automation is in it, as at {bars}: it sets {settings} there. Launched at another place in the song, this can sound different."
    )
}

/// For bars of the timeline while something else is what plays, or is heard.
fn elsewhere(stage: &Stage, names: &Names) -> String {
    let away = away(stage);
    let soloed = !stage.soloed().is_empty();
    let but = match (away.is_empty(), soloed) {
        (true, false) => return String::new(),
        (true, true) => "It's measured as if nothing were soloed.",
        (false, false) => "What's launched or stopped now isn't in it.",
        (false, true) => {
            "What's launched or stopped now isn't in it, and it's measured as if nothing were soloed."
        }
    };
    let mut line = format!("\nThis is the song's timeline. {but}");
    let clips = away.iter().filter_map(|on| match &on.plays {
        OnTrack::Clip { clip, .. } if !on.is_gone => Some(json!(names.name(*clip)).to_string()),
        _ => None,
    });
    let mut clips: Vec<String> = clips.collect();
    if !clips.is_empty() {
        let more = clips.len().saturating_sub(MOST_NAMES);
        clips.truncate(MOST_NAMES);
        let and = match more {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        line += &format!(
            r#" To hear that: "what": [{}]{and}, without "bars"."#,
            clips.join(", ")
        );
    }
    line
}

/// Where each of the bars ends, in seconds after the first begins: for how many there's time for. By the song with every edit
/// in it, as it's rendered. What sounds now can have another tempo.
pub(crate) fn bar_ends(names: &Names, from: Ticks, (one, last): (i64, i64)) -> Vec<f64> {
    let map = stage::time_map(names.records);
    let second = |at: Ticks| map.seconds(at).0;
    let ends = (one..=last.min(one + MOST_BARS - 1)).filter_map(|bar| {
        let end = names.bars().start_of(bar + 1)?;
        Some(second(end) - second(from))
    });
    ends.collect()
}

/// Which of these tracks are compared for clashes, as places in the list. One that another of them goes into, by itself or
/// through others, has that one's sound in it: a group, or a shared reverb. One that goes nowhere isn't heard.
/// The second list is those that are left out because another goes into them.
fn compared(records: &Records, tracks: &[Id]) -> (Vec<usize>, Vec<usize>) {
    let reading = Reading::of(records);
    let mut fed = HashSet::new();
    for &track in tracks {
        fed.extend(reaches(records, &reading, track));
    }
    let compared = tracks.iter().enumerate();
    let compared =
        compared.filter(|(_, track)| !fed.contains(*track) && !records.goes_nowhere(**track));
    let compared = compared.map(|(place, _)| place).collect();
    let others = tracks.iter().enumerate();
    let others = others.filter(|(_, track)| fed.contains(*track) && !records.goes_nowhere(**track));
    (compared, others.map(|(place, _)| place).collect())
}

/// The tracks that this one's sound goes into, by itself or through others. Master isn't among them.
fn reaches(records: &Records, reading: &Reading, track: Id) -> HashSet<Id> {
    let (mut from, mut reached) = (vec![track], HashSet::new());
    while let Some(at) = from.pop() {
        for cable in reading.sound_from(at) {
            let to = records.get(cable).and_then(|cable| cable.get("to")?.id());
            let to = to.and_then(|to| track_of(records, to));
            // Everything ends in Master, so it says nothing.
            let Some(to) = to.filter(|to| *to != Id::MAIN && *to != track) else {
                continue;
            };
            if reached.insert(to) {
                from.push(to);
            }
        }
    }
    reached
}

/// What the words about clashes need, once the song has been let go.
struct Clashing {
    /// The tracks that are compared, as places among those listened to.
    tracks: Vec<usize>,
    /// Those that others go into.
    fed: Vec<usize>,
    from: Ticks,
    to: Ticks,
    bars: Bars,
    /// Only two tracks were asked for, so there's no closer look to offer.
    only_two: bool,
}

impl Clashing {
    /// `17|3.5`, for a place counted in beats as `measure` gives them: 1 is `from`, and each is a quarter note, or what's
    /// left of one before `to`.
    fn place(&self, beat: f64) -> String {
        let beat = beat - 1.0;
        let quarter = |n: f64| (self.from.0 + n as i64 * TICKS_PER_QUARTER).min(self.to.0);
        let (one, next) = (quarter(beat.floor()), quarter(beat.floor() + 1.0));
        let part = (beat.fract() * (next - one) as f64).round() as i64;
        self.bars.place(Ticks(one + part))
    }

    /// The lines about clashes, and about tracks with notes of their own that aren't compared.
    fn says(&self, known: &[String], heard: &Heard) -> String {
        let own = self
            .fed
            .iter()
            .filter(|&&place| heard.pitches.get(place).is_some_and(|all| !all.is_empty()));
        let own: Vec<&str> = own.map(|&at| known[at].as_str()).collect();
        self.found(known, heard) + &say::not_compared(&own)
    }

    /// Nothing if there aren't two tracks to compare that can be heard.
    fn found(&self, known: &[String], heard: &Heard) -> String {
        let Some(found) = &heard.clashes else {
            return String::new();
        };
        let is_heard = |place: &&usize| heard.numbers.get(**place + 1).is_some_and(|it| !it.silent);
        if self.tracks.iter().filter(is_heard).count() < 2 {
            return String::new();
        }
        let names: Vec<&str> = self.tracks.iter().map(|&at| known[at].as_str()).collect();
        say::clashes(
            &found.worst,
            &names,
            &|beat| self.place(beat),
            self.only_two,
        )
    }
}

fn one_note(
    dawai: &mut dyn Dawai,
    song: Played,
    asked: asked::Note,
    called: Instant,
) -> Result<Later, Refusal> {
    let stage = dawai.stage();
    let records = &song.records;
    let names = Names::new(records);
    let (track, note) = (asked.track, asked.note);
    let name = song.name(&names, stage, track);
    let beats = match names.bars().beats(note.length) {
        one if one == "1" => "1 beat".into(),
        more => format!("{more} beats"),
    };
    let spelled = names.notes;
    let pitch = names.notes.write(note.pitch);
    let velocity = note.velocity;
    let mut first = format!("{pitch} for {beats} at v{velocity}, through {name} alone");
    if let Some(newest) = newest(stage.song()) {
        first += &format!(", after {newest}");
    }
    first += ".";
    first += &waiting(stage);
    first += &song.tried;
    let master = names.name(Id::MAIN);
    let why = Why::new(&names, track, Some((Ticks(0), note.length)));
    let why_silent = why.says(&[note.pitch]);
    let is_automated = recordings::is_automated(&names, track);
    let goes_nowhere = records.goes_nowhere(track);
    let not_loaded = not_loaded(dawai, records, &[track]);
    let ends = stage::time_map(records).seconds(note.length).0;
    let to_hear = ToHear::Note {
        track,
        pitch: note.pitch,
        velocity,
        long: note.length,
    };
    // It begins in silence, and the render lets it fade. Cutting off the start would blunt a drum's hit.
    let cut = Cut {
        start: false,
        end: false,
    };
    let measured = measured(
        dawai,
        song.records,
        to_hear,
        cut,
        None,
        Some(ends),
        None,
        called,
    )?;
    Ok(Box::new(move |goes_on| {
        let too_long = |_| {
            let wrong = "That note would take too long";
            Refusal::new(wrong, "Use a shorter one, such as \"C2 2 v100\"")
        };
        let heard = measured(goes_on, &too_long)?;
        let [together, alone] = &heard.numbers[..] else {
            return Err(cant_play("a sound is missing".into()));
        };
        let alone_heard = say::Track {
            name,
            numbers: *alone,
            why_silent: broken_on(&heard, track).unwrap_or(why_silent),
            notes: None,
            on_kick: None,
            pieces: vec![],
            swing: heard.swings.and_then(|swings| swings.moves),
            brighter: None,
            is_fed: false,
            spelled,
            goes_nowhere,
        };
        let note = heard.note.unwrap_or_default();
        let shape = say::shape(&heard.last, ends, &note);
        let shape = shape.map(|shape| shape + &say::moves(&note, spelled));
        let mut after = String::new();
        if is_automated {
            after += &say::left_out(&alone_heard.name);
        }
        after += &say::broken(&heard.broken);
        after += &say::missing(&not_loaded);
        Ok(say::note(
            &first,
            &master,
            &alone_heard,
            together,
            shape,
            &after,
        ))
    }))
}

/// Waits for what's measured, as long as `goes_on` says there's someone to do it for. It's told what to say if it would
/// take too long, given how many seconds of it there's time for.
type Waits = Box<dyn FnOnce(GoesOn, &dyn Fn(f64) -> Refusal) -> Result<Heard, Refusal> + Send>;

fn measured(
    dawai: &mut dyn Dawai,
    song: Records,
    what: ToHear,
    cut: Cut,
    among: Option<Among>,
    held: Option<f64>,
    aim: Option<((Id, &'static str), f64)>,
    called: Instant,
) -> Result<Waits, Refusal> {
    let (tell, told) = channel();
    // Once this is gone, nobody wants it any more.
    let wanted = Arc::new(());
    let is_wanted = Arc::downgrade(&wanted);
    let times = if aim.is_some() { AIM_TIMES } else { 1.0 };
    let listens: Listens = Box::new(move |sound| {
        let measured = match sound {
            Ok(sound) => {
                let is_wanted = || is_wanted.strong_count() > 0;
                in_time::all(sound, cut, among.as_ref(), held, called, MOST, times)
                    .and_then(|heard| with_push(sound, heard, aim, called + MOST, &is_wanted))
            }
            Err(why) => Err(Stopped::CantPlay(why)),
        };
        let _ = tell.send(measured); // whoever asked can be gone
    });
    dawai.render(song, what, listens).map_err(cant_play)?;
    Ok(Box::new(move |goes_on, too_long| {
        let _wanted = wanted;
        let measured = waits(&told, called, goes_on, busy)?;
        measured.map_err(|stopped| match stopped {
            Stopped::Busy => busy(),
            Stopped::CantPlay(why) => cant_play(why),
            Stopped::TooLong(fits) => too_long(fits),
        })
    }))
}

/// Waits for what's measured elsewhere, for as long as someone waits for it and there's time.
fn waits<T>(
    told: &Receiver<T>,
    called: Instant,
    goes_on: GoesOn,
    late: impl FnOnce() -> Refusal,
) -> Result<T, Refusal> {
    loop {
        let left = GIVES_UP.saturating_sub(called.elapsed());
        match told.recv_timeout(left.min(LOOKS)) {
            Ok(measured) => return Ok(measured),
            Err(RecvTimeoutError::Timeout) if left <= LOOKS => return Err(late()),
            Err(RecvTimeoutError::Timeout) => goes_on()?,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(cant_play("there was a fault in dawai".into()));
            }
        }
    }
}

/// With the push for an aim, once the rest is measured.
fn with_push(
    sound: &mut dyn Sound,
    mut heard: Heard,
    aim: Option<((Id, &'static str), f64)>,
    done_by: Instant,
    is_wanted: &dyn Fn() -> bool,
) -> Result<Heard, Stopped> {
    // A sound that's half missing would get a push that's far too high, and the reply says what broke.
    let Some((limiter, aim)) = aim.filter(|_| heard.broken.is_empty()) else {
        return Ok(heard);
    };
    let now = heard.numbers.first().and_then(|mix| mix.loudness);
    let find = Find {
        limiter,
        aim,
        now,
        done_by,
        is_wanted,
    };
    let push = sound.find_push(&find).map_err(Stopped::CantPlay)?;
    let broke = match &push {
        Push::Broke(nodes) => in_time::named(sound.song(), nodes.clone()),
        _ => vec![],
    };
    heard.push = Some((push, broke));
    Ok(heard)
}

/// The nodes that broke, in the words `hear` has for that.
pub(crate) fn broken_words(records: &Records, broken: Vec<Id>) -> String {
    say::broken(&in_time::named(records, broken))
}

/// The names of the nodes that broke, as [`broken_words`] has them.
pub(crate) fn broken_names(records: &Records, broken: Vec<Id>) -> Vec<String> {
    let broken = in_time::named(records, broken).into_iter();
    broken.map(|one| one.name).collect()
}

/// For how many bars it's worked out where they end. More never fit.
pub(crate) const MOST_BARS: i64 = 2_000;

pub(crate) fn cant_play(why: String) -> Refusal {
    let wrong = format!("dawai couldn't play that: {why}");
    Refusal::new(wrong, "Try other bars, or ask the person to look at dawai")
}

pub(crate) fn busy() -> Refusal {
    let wrong = "dawai is still busy with something else it has to render";
    Refusal::new(wrong, "Try again in a moment")
}

/// `fits` is how many seconds of this there's time for.
fn too_long(bars: (i64, i64), ends: &[f64], fits: f64, aims: bool) -> Refusal {
    let (what, can, bars) = what_fits(bars, ends, fits);
    let (with, but) = match aims {
        true => (
            r#" with "aim""#,
            ", but the push for a part isn't the push for the whole song",
        ),
        false => ("", ""),
    };
    Refusal::new(
        format!("{what} would take too long"),
        format!(
            "hear can do about {can} of this song at once{with}. Use \"bars\": \"{bars}\"{but}"
        ),
    )
}

/// `Bars 1-128`, `40 bars` for how many there's time for, and those: `1-40`.
pub(crate) fn what_fits(
    (first, last): (i64, i64),
    ends: &[f64],
    fits: f64,
) -> (String, String, String) {
    let many = ends.iter().take_while(|end| **end <= fits).count().max(1) as i64;
    // It was too long, so all of it never fits.
    let many = many.min((last - first).max(1));
    let bars = written(first, first + many - 1);
    let can = match many {
        1 => "1 bar".into(),
        many => format!("{many} bars"),
    };
    let what = match first == last {
        true => format!("Bar {first}"),
        false => format!("Bars {first}-{last}"),
    };
    (what, can, bars)
}

/// The recordings these tracks use that dawai hasn't got ready. They're silent, and nothing in the song is wrong.
pub(crate) fn not_loaded(dawai: &dyn Dawai, records: &Records, tracks: &[Id]) -> Vec<String> {
    let mut nodes = vec![];
    let mut holders = tracks.to_vec();
    while let Some(holder) = holders.pop() {
        let more: Vec<Id> = inside(records, holder, Kind::Node).collect();
        holders.extend(&more);
        nodes.extend(more);
    }
    let mut names = vec![];
    for node in nodes {
        let Some(info) = info(records, node) else {
            continue;
        };
        let lines = inside(records, node, Kind::Entry).map(|line| (line, true));
        for (id, is_line) in [(node, false)].into_iter().chain(lines) {
            let settings = match is_line {
                true => {
                    let list = records.get(id).and_then(|line| line.get("list")?.text());
                    list.and_then(|list| info.list(list))
                        .map(|list| &list.values)
                }
                false => Some(&info.settings),
            };
            for setting in settings.into_iter().flatten() {
                let value = records.value(id, &format!("set.{}", setting.id));
                let used = value.as_ref().and_then(Value::id);
                let Some(used) = used.filter(|_| setting.holds == Hold::Recording) else {
                    continue;
                };
                // It can be a slice of one.
                let sample = match used.kind() {
                    Kind::Sample => Some(used),
                    _ => records.get(used).and_then(|slice| slice.owner()),
                };
                if let Some(sample) = sample.filter(|sample| !dawai.is_loaded(*sample)) {
                    names.push(shown_name(records, sample));
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

/// `Bars 17-24 of the song after #417. #415 and #417 haven't landed yet, and are in it.`
fn first_line(stage: &Stage, (first, last): (i64, i64), only: &[String]) -> String {
    let bars = match first == last {
        true => format!("Bar {first}"),
        false => format!("Bars {first}-{last}"),
    };
    let of = match only {
        [] => "the song".into(),
        some => few(some),
    };
    let after = newest(stage.song()).map_or(String::new(), |newest| format!(" after {newest}"));
    let mut line = format!("{bars} of {of}{after}.");
    if !only.is_empty() {
        line += " The other tracks played too, unheard.";
    }
    line + &waiting(stage)
}

/// The song's last change, such as `#417`.
fn newest(song: &Song) -> Option<String> {
    let newest = song.since(0).next_back()?;
    Some(format!("#{}", newest.number))
}

/// Every edit that hasn't landed yet, such as `#417`.
pub(crate) fn numbers_waiting(stage: &Stage) -> Vec<String> {
    let waiting = stage.waiting().into_iter().filter(|one| !one.is_cue);
    let mut waiting: Vec<u64> = waiting.map(|one| one.number).collect();
    waiting.sort_unstable();
    waiting.iter().map(|number| format!("#{number}")).collect()
}

/// ` #417 hasn't landed yet, and is in it.`, or nothing.
pub(crate) fn waiting(stage: &Stage) -> String {
    match &numbers_waiting(stage)[..] {
        [] => String::new(),
        [one] => format!(" {one} hasn't landed yet, and is in it."),
        some => format!(" {} haven't landed yet, and are in it.", few(some)),
    }
}

fn reply(
    first: &str,
    master: &str,
    known: Vec<Track>,
    heard: &Heard,
    clashing: &Clashing,
    stretches: &along::Stretches,
    kick: &kick::Kick,
    not_loaded: &[String],
    aimed: Option<&Aimed>,
    besides: &str,
) -> String {
    let [together, each @ ..] = &heard.numbers[..] else {
        return first.into();
    };
    let names: Vec<String> = known.iter().map(|track| track.name.clone()).collect();
    let clashes = clashing.says(&names, heard);
    let on_kick = kick.counts(&heard.starts);
    let off_time = off_time(&known, heard, &clashing.bars);
    let tracks = known.into_iter().zip(each).zip(&heard.pitches);
    let tracks: Vec<say::Track> = tracks
        .map(|((track, numbers), pitches)| {
            let range = pitches.iter().min().zip(pitches.iter().max());
            say::Track {
                name: track.name,
                numbers: *numbers,
                why_silent: broken_on(heard, track.id).unwrap_or_else(|| track.why.says(pitches)),
                notes: range.map(|(low, high)| (pitches.len(), *low, *high)),
                on_kick: on_kick.get(&track.id).copied(),
                pieces: heard.pieces.clone().unwrap_or_default(),
                swing: heard.swings.and_then(|swings| swings.moves),
                brighter: heard.swings.and_then(|swings| swings.brighter),
                is_fed: track.is_fed,
                goes_nowhere: track.goes_nowhere,
                spelled: track.spelled,
            }
        })
        .collect();
    let mut after = say::broken(&heard.broken) + &say::missing(not_loaded);
    if let (Some(aimed), Some((found, broke))) = (aimed, &heard.push)
        && let Some(line) = say::push(aimed, together.loudness, found, broke)
    {
        after = format!("\n\n{line}{after}");
    }
    after += besides;
    let after = say::timing(&off_time) + &after;
    let along = along::says(stretches, &heard.along);
    say::reply(first, master, together, &tracks, &clashes, &along, &after)
}

/// The tracks that have notes that start late or make no sound, with the bars and beats of those. A track that's silent
/// all through isn't one: its own line says why.
fn off_time(known: &[Track], heard: &Heard, bars: &Bars) -> Vec<say::OffTime> {
    let off = heard.timing.iter().filter_map(|(place, timing)| {
        let is_heard = heard.numbers.get(place + 1).is_some_and(|it| !it.silent);
        if !is_heard || timing.late.is_empty() && timing.silent.is_empty() {
            return None;
        }
        let track = known.get(*place)?;
        let begins = in_time::begins(&heard.starts, track.id);
        let at = |note: usize| begins.get(note).map(|&at| bars.place(at));
        let late = timing.late.iter();
        Some(say::OffTime {
            name: track.name.clone(),
            notes: timing.notes,
            late: late
                .filter_map(|&(note, by)| Some((at(note)?, by)))
                .collect(),
            silent: timing.silent.iter().filter_map(|&note| at(note)).collect(),
            unclear: timing.unclear,
        })
    });
    off.collect()
}

/// A better reason for silence than any that's in the song.
fn broken_on(heard: &Heard, track: Id) -> Option<String> {
    let mut broken = heard.broken.iter();
    let one = broken.find(|one| one.track == Some(track))?;
    Some(format!("silent. {} broke while this played", one.name))
}

#[cfg(test)]
mod tests;
