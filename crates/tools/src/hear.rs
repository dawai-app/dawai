//! `hear`: plays some bars where nobody hears it, and measures them.
//!
//! - `asked` reads what an agent wants to hear.
//! - `in_time` measures the sound while it's rendered, and gives up early if it takes too long.
//! - `found` says what the song needs for that, and what some bars measured, as data without words.
//! - `now` hears what's playing now, with all that's performed.
//! - `player` has a player's first loops run, and hears those.
//! - `early` says the words for fewer bars than were asked for, if there's no time for all of them.
//! - `along` cuts some bars into their sections, and says how loud each is.
//! - `devices` says what the devices showed while they played, such as how far a compressor turned the sound down.
//! - `listed` knows which tracks get a line of their own.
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
use crate::performed::{away, together};
use crate::places::Bars;
use crate::{Call, Dawai, GoesOn, Later, NotHere, Refusal};
pub(crate) use asked::{Asked, grid, is_in_grid, is_track, track_for, written};
pub use devices::Showed;
use devices::{Devices, Whose};
use found::Known;
pub use found::{Found, Measuring, OfTrack, Stretch};
pub use in_time::loudness;
use in_time::{Among, Cut, Heard};
pub(crate) use in_time::{Pace, Stopped};
pub(crate) use listed::Listed;
use push::Aimed;
pub use push::{Find, NoPush, Push, Reach, can_find_push};
use serde_json::json;
pub use silence::Silence;
pub(crate) use silence::{Why, held_up, is_muted};
use song::{Hold, Id, Kind, NoteNames, Records, Song, Value};
use stage::{PlayingNow, Stage};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use time::Ticks;

mod along;
mod asked;
mod boxes;
mod devices;
mod early;
mod found;
mod in_time;
mod kick;
mod listed;
mod now;
mod player;
mod push;
mod recordings;
mod sample;
mod say;
mod side;
pub(crate) mod silence;
pub(crate) use say::silent_in;
mod stutter;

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
        /// What's performed beside the song for all of this: the first loops of a player that nobody has started. It says what each
        /// track plays, so it doesn't go with `launched`.
        given: Option<stage::Performed>,
    },
    /// What's playing now, for its next four bars, with all that's performed.
    Now {
        playing: Arc<PlayingNow>,
        /// Each of these is listened to by itself too, after its level.
        tracks: Vec<Id>,
        /// Only these are in the final mix, as with bars. If there are none, it's everything.
        only: Vec<Id>,
    },
    /// Some of the timeline with only these tracks heard. After each of them comes what arrives at Master, before anything on it.
    /// `launched` as in `Bars`.
    Arriving {
        from: Ticks,
        to: Ticks,
        tracks: Vec<Id>,
        launched: Vec<Id>,
    },
    /// The same stretch with everything heard. After the final mix comes what this node gives, before its track's level.
    Leaving { from: Ticks, to: Ticks, node: Id },
    /// `Bars`, `Arriving` or `Leaving`, and what still rings after its end.
    Tailed { what: Box<ToHear>, tail: Tail },
    /// One note through one track, and nothing else, until it has rung out. The track is listened to by itself too.
    Note {
        track: Id,
        pitch: i64,
        velocity: i64,
        long: Ticks,
    },
}

/// What becomes of what still rings after the last bar. Without one of these it's cut there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tail {
    /// It rings on.
    Keep,
    /// It's folded onto the start. So that begins from silence: what rang before it comes from the fold.
    Wrap,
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
    /// Only with a [`Tail`]: how many samples the bars last, and where what rings after them has died away, as far as is known
    /// now. More can be given than that.
    fn rings(&self) -> Option<(usize, usize)> {
        None
    }
    /// The nodes that broke up to now, and were switched off.
    fn broken(&mut self) -> Vec<Id>;
    /// The song it's played from.
    fn song(&self) -> &Records;
    /// The pitch of every note each of those tracks plays in there.
    fn pitches(&self) -> Vec<Vec<i64>>;
    /// Where each note begins in there and its pitch, for every track, also one that isn't listened to. Only for bars.
    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)>;
    /// How long it has taken to render up to here, if it isn't the clock that says. Only a test's sound says.
    fn took(&self) -> Option<Duration> {
        None
    }
    /// From the next piece on, it also keeps what these nodes show. The sound stays the same.
    fn reads(&mut self, _: &[Id]) {}
    /// The song rendered again from its start to here, with what this node gives after the final mix, as
    /// [`ToHear::Leaving`] has it. Nothing if it can't be done.
    fn leaves(&mut self, _to: Ticks, _node: Id) -> Option<Box<dyn Sound>> {
        None
    }
    /// For each number of those nodes, what it did up to now.
    fn shown(&self) -> Vec<Showed> {
        vec![]
    }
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

/// Where `hear` or `cue` is once it has had the song.
pub(crate) enum Halfway {
    Answer(Later),
    /// It waits for a player's code or the sound device, without the song. Then it needs the song again.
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
    let mut tried = tried;
    let done = tried.as_mut().map(|tried| std::mem::take(&mut tried.done));
    let song = Played::new(call.dawai, tried);
    let mut asked = asked::read(&Names::new(&song.records), call.fields)?;
    // Without `what`, a try or steps list only the tracks they touch.
    let is_named = call
        .fields
        .get("what")
        .and_then(serde_json::Value::as_array);
    if let Some(done) = done.filter(|_| is_named.is_none_or(Vec::is_empty)) {
        let current = call.dawai.stage().song().records();
        if let Some(tracks) = listed::touched(current, &song.records, &done) {
            let bars = call.fields.get("bars").and_then(serde_json::Value::as_str);
            let bars = bars.map(str::to_string);
            let listed = Listed::Touched { tracks, bars };
            match &mut asked {
                Asked::Bars(asked) => asked.listed = listed,
                Asked::Now(_, all) => *all = listed,
                _ => {}
            }
        }
    }
    let later = match asked {
        Asked::Player(player, bars) => return player::hear(call, song, (player, bars), called),
        Asked::Bars(asked) => some_bars(call.dawai, song, asked, None, called),
        Asked::Now(tracks, listed) => now::hear(call.dawai, song, (tracks, listed), called),
        Asked::Grid(asked) => once_round(call.dawai, song, asked, called),
        Asked::Note(asked) => one_note(call.dawai, song, asked, called),
        Asked::Sample(asked) => sample::hear(call.dawai, song, asked, called),
    };
    later.map(Halfway::Answer)
}

/// What isn't simply some bars of the song: clips of the grid, or a player's loops.
struct Round {
    /// What the reply begins with.
    first: String,
    /// It goes round by itself. Without this it's bars of the timeline with what a player gives in them, and it's measured as those.
    by_itself: bool,
    /// Of the tracks that are listened to, nobody hears the others. Those play too.
    only_these: bool,
    /// Whoever asks named the tracks, their clips or their player. So what the tracks' devices did is told too.
    is_named: bool,
    /// What to say if there's no time for it. Without it that's what is said of bars.
    too_long: Option<Refusal>,
    /// Its clips are in the grid.
    is_in_grid: bool,
    launched: Vec<Id>,
    given: Option<stage::Performed>,
    /// The tracks that a player gives nothing, and what to say of each then.
    no_notes: Vec<(Id, String)>,
    /// What to say of the timeline's automation. A clip there has its own place in it, so nothing.
    automated: Option<fn(&Names, &[Id], i64) -> String>,
    /// It's what's playing now, and its ticks are counted by that.
    now: Option<Arc<PlayingNow>>,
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
        listed: Listed::All,
        aim: None,
    };
    let stage = dawai.stage();
    let first = grid_line(stage, &grid, &names.bars().beats(to), to, &names) + &song.tried;
    let round = Round {
        first: first + &player::not_in_it(stage, &names, |clip| grid.clips.contains(&clip)),
        by_itself: true,
        only_these: false,
        is_named: true,
        now: None,
        too_long: Some(too_long_round(&grid, &names)),
        is_in_grid: true,
        launched: grid.clips,
        given: None,
        no_notes: vec![],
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
    let only_these = match &round {
        None => !asked.tracks.is_empty(),
        Some(round) => round.only_these,
    };
    let by_itself = round.as_ref().is_some_and(|round| round.by_itself);
    let listed_already = by_itself || only_these;
    let tracks = match listed_already {
        true => asked.tracks,
        false => {
            let mut all = in_order(records, Kind::Track);
            all.retain(|id| *id != Id::MAIN);
            all
        }
    };
    // With `main` alone in `what` no track is measured by itself. All play the same, and what the song says of the bars is
    // of all of these. With others named beside it all are measured, as in the call to compare a try with.
    let every = tracks;
    let tracks = match &asked.listed {
        Listed::Named(named) if named.is_empty() => vec![],
        _ => every.clone(),
    };
    let (from, to, bars) = (asked.from, asked.to, asked.bars);
    let aimed = asked.aim.map(|aim| push::aimed(&names, aim)).transpose()?;
    let reading = Reading::of(records);
    let each = tracks.iter().map(|&track| song.name(&names, stage, track));
    let track_names: Vec<String> = each.collect();
    let heard = if only_these { &track_names[..] } else { &[] };
    let mut first = match &round {
        Some(round) => round.first.clone(),
        None => {
            let mut first = first_line(stage, bars, heard) + &song.tried;
            first += &elsewhere(stage, "`bars`");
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
    let playing = round.as_ref().and_then(|round| round.now.clone());
    if stage.tempo_taken().is_some() && playing.is_none() {
        first += "\nThe tempo is moved now. This is measured at the song's own.";
    }
    let master = names.name(Id::MAIN);
    let not_loaded = not_loaded(dawai, records, &every);
    let every_called = every.iter().map(|&id| (id, song.name(&names, stage, id)));
    let every_called: Vec<(Id, String)> = every_called.collect();
    let listed = asked.listed;
    let call_bars = match &listed {
        Listed::Touched { bars, .. } => bars.clone(),
        _ => None,
    };
    // The call without the steps is written now, from the song as it is, so that it needn't be copied.
    let compare = listed.compare(stage.song().records(), records, (&tracks, &track_names));
    let is_named = (round.as_ref()).map_or(only_these, |round| round.is_named);
    let devices = Devices::of(&Whose {
        reading: &reading,
        current: stage.song().records(),
        tracks: &tracks,
        called: &track_names,
        listed: &listed,
        is_named,
        // Of only some tracks, what Master does to them says nothing about the song.
        master: (!only_these || !is_named).then_some(&master[..]),
    });
    let reads = devices.reads();
    let ends = bar_ends(&names, from, bars);
    let (one, last) = bars;
    // Before a list of all its beats is made, which for millions of bars takes hundreds of megabytes.
    let round_too_long = round.as_ref().and_then(|round| round.too_long.clone());
    if let Some(too_long) = round_too_long.clone().filter(|_| last - one >= MOST_BARS) {
        return Err(too_long);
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
    // Only for bars of the timeline: what goes round has no sections.
    let stretches = match by_itself {
        true => along::Stretches::default(),
        false => {
            let listened = every_called.iter().map(|(id, name)| (*id, &name[..]));
            let listened: Vec<(Id, &str)> = listened.collect();
            let span = (from, to);
            along::stretches(&names, &listened, only_these, span, bars)
        }
    };
    // What the tracks play besides what's in these bars.
    let besides = match round.as_ref().filter(|round| round.by_itself) {
        // From its beginning it's all there.
        Some(_)
            if playing
                .as_ref()
                .is_some_and(|playing| playing.from > Ticks(0)) =>
        {
            feeds_back::heard_from_later(records, &every, f64::MAX, bars.0, !only_these)
        }
        Some(round) => {
            let says = round.automated;
            says.map_or_else(String::new, |says| says(&names, &every, bars.1))
        }
        None => {
            let starts = stage::time_map(records).seconds(from).0;
            feeds_back::heard_from_later(records, &every, starts, bars.0, !only_these)
        }
    };
    let only_two = only_these && tracks.len() == 2;
    // Where it is at a given moment is only told of one track that's named, over bars of the timeline.
    let parts = (only_these && tracks.len() == 1 && !by_itself && playing.is_none())
        .then(|| side::parts(records, names.bars(), to, bars));
    let listened = tracks.clone();
    let rendered = tracks.clone();
    let unmeasured = every.len() - tracks.len();
    // Without `what` all are measured, and fewer would leave time for more bars.
    let could_fit_more = matches!(listed, Listed::All) && !only_these;
    let mut measuring = Measuring::new(
        &names,
        tracks,
        only_these,
        (from, to),
        round.as_ref(),
        stretches.ends(),
    );
    // What's soloed is what's in the mix, whether it's measured by itself or not.
    if only_these && let ToHear::Now { only, .. } = &mut measuring.to_hear {
        *only = every;
    }
    let mut known = measuring.known;
    known.lacks(&not_loaded);
    // Bars of the timeline can end early, at a bar line. Part of what goes round, or of a push for an aim, says nothing.
    let mut among = measuring.among;
    let shorter = (round.is_none() && aimed.is_none() && last > one).then(|| {
        among.lines = (one + 1..=last.min(one + MOST_BARS - 1))
            .filter_map(|bar| names.bars().start_of(bar))
            .collect();
        early::Shorter {
            records: song.records.clone(),
            tracks: listened,
            every: every_called,
            could_fit_more,
            only_these,
            from,
            bars,
            asked: call_bars,
        }
    });
    let words = Words {
        first,
        master,
        listed,
        unmeasured,
        devices,
        compare,
        called: track_names,
        spelled: names.notes,
        bars: names.bars().clone(),
        playing,
        only_two,
        parts,
        stretches,
        not_loaded,
        besides,
    };
    let aim = aimed.as_ref().map(|aimed| (aimed.limiter, aimed.aim));
    // Only bars of the timeline can be rendered again node by node.
    let stutters = match round.is_none() {
        true => stutter::Stutters::of(&names, &rendered, (from, to)),
        false => stutter::Stutters::default(),
    };
    let measured = measured(
        dawai,
        song.records,
        measuring.to_hear,
        measuring.cut,
        Some(among),
        None,
        aim,
        reads,
        stutters,
        called,
    )?;
    Ok(Box::new(move |goes_on| {
        let heard = measured(goes_on, &|fits| {
            round_too_long
                .clone()
                .unwrap_or_else(|| too_long(bars, &ends, fits, aimed.as_ref()))
        })?;
        if let Some((Push::OutOfTime, _)) = &heard.push {
            return Err(busy());
        }
        let (mut words, mut known) = (words, known);
        if let Some((shorter, many)) = shorter.zip(heard.ended) {
            known = shorter.say(&mut words, many as i64);
        }
        Ok(words.reply(&known, &heard, aimed.as_ref()))
    }))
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
pub(crate) fn automated_by_the_timeline(names: &Names, heard: &[Id], last: i64) -> String {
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
            track.is_some_and(|on| on == Id::MAIN || heard.contains(&on))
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

/// For bars of the timeline while something else is what plays, or is heard. `without`: what to leave out to hear that.
fn elsewhere(stage: &Stage, without: &str) -> String {
    let but = match (away(stage).is_empty(), !stage.soloed().is_empty()) {
        (true, false) => return String::new(),
        (true, true) => "It's measured as if nothing were soloed.",
        (false, false) => "What's launched or stopped now isn't in it.",
        (false, true) => {
            "What's launched or stopped now isn't in it, and it's measured as if nothing were soloed."
        }
    };
    format!("\nThis is the song's timeline. {but} To hear what's playing now, leave out {without}.")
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

/// Whether a track is one of these, or its sound goes into one of them.
pub(crate) fn heard_in(records: &Records, track: Id, these: &[Id]) -> bool {
    let into = || reaches(records, &Reading::of(records), track);
    these.contains(&track) || into().iter().any(|to| these.contains(to))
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

/// What the words need besides what was measured, once the song has been let go.
struct Words {
    first: String,
    master: String,
    /// Which tracks get a line.
    listed: Listed,
    /// How many tracks play and aren't measured by themselves.
    unmeasured: usize,
    devices: Devices,
    /// The call that gives the same lines without the steps, or nothing.
    compare: String,
    /// What each track is called.
    called: Vec<String>,
    /// How the song's key spells their notes.
    spelled: NoteNames,
    bars: Bars,
    playing: Option<Arc<PlayingNow>>,
    /// Only two tracks were asked for, so there's no closer look to offer.
    only_two: bool,
    /// The parts that one track's place between left and right can be told for.
    parts: Option<side::Parts>,
    stretches: along::Stretches,
    not_loaded: Vec<NotLoaded>,
    /// What the tracks play besides what's in these bars.
    besides: String,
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
    let not_loaded = not_loaded(dawai, records, &[track]);
    let devices = Devices::of(&Whose {
        reading: &Reading::of(records),
        current: stage.song().records(),
        tracks: &[track],
        called: std::slice::from_ref(&name),
        listed: &Listed::All,
        is_named: true,
        master: Some(&master),
    });
    let reads = devices.reads();
    let mut why = Why::new(&names, track, Some((Ticks(0), note.length)));
    why.lacks(&not_loaded);
    let why_silent = why.says(&[note.pitch]);
    let is_automated = recordings::is_automated(&names, track);
    let goes_nowhere = records.goes_nowhere(track);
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
        reads,
        stutter::Stutters::default(),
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
            side: heard.sides.first().and_then(measure::Sides::side),
            by_part: None,
            is_fed: false,
            spelled,
            goes_nowhere,
        };
        let note = heard.note.unwrap_or_default();
        let shape = say::shape(&heard.last, ends, &note);
        let shape = shape.map(|shape| shape + &say::moves(&note, spelled));
        let mut after = devices.says(&heard.shown, spelled);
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
    reads: Vec<Id>,
    stutters: stutter::Stutters,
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
                sound.reads(&reads);
                in_time::all(sound, cut, among.as_ref(), held, called, MOST, times)
                    .map(|mut heard| {
                        heard.repeating = stutters.repeating(sound, &heard, called);
                        heard
                    })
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

/// `fits` is how many seconds of this there's time for, with an `aim` if there's one.
fn too_long(bars: (i64, i64), ends: &[f64], fits: f64, aim: Option<&Aimed>) -> Refusal {
    let once = if aim.is_some() {
        fits * AIM_TIMES
    } else {
        fits
    };
    // One bar can't be cut into parts.
    if bars.0 == bars.1 && ends.last().is_none_or(|end| *end > once) {
        return Refusal::new(
            format!("Bar {} would take too long", bars.0),
            "Try again when the Mac has less to do, or switch some tracks off in \"steps\"",
        );
    }
    let Some(aim) = aim else {
        let (what, can, part) = what_fits(bars, ends, fits);
        let next = next_part(bars, ends, fits);
        return Refusal::new(
            format!("{what} would take too long"),
            format!(
                r#"hear can do about {can} of this song at once. Measure it in parts: "bars": "{part}", then "{next}", and so on"#
            ),
        );
    };
    // Without `aim` they're played once, so `AIM_TIMES` as much of them fits.
    let (what, can, part) = what_fits(bars, ends, once);
    let Aimed {
        name,
        set,
        written: unit,
        aim,
        ..
    } = aim;
    let set = unit.write(*set);
    let by_hand = format!(r#"{{"set": {{"{name}": "… dB"}}}}"#);
    let change = format!("{name} is {set} now: change it by what's missing to {aim} LUFS");
    let fix = match ends.last().is_some_and(|end| *end <= once) {
        true => {
            let all = written(bars.0, bars.1);
            format!(
                r#"Find the push for all of them without "aim": hear them with "bars": "{all}" to get their loudness. {change}, try that with "steps": [{by_hand}], and again until it's near enough"#
            )
        }
        false => {
            let next = next_part(bars, ends, once);
            format!(
                r#"Even without "aim" only about {can} fit, and one part's push isn't the whole song's. Measure all of it in parts: "bars": "{part}", then "{next}", and so on. The page "loudness" says how to make one loudness of them. {change}, and try that on every part with "steps": [{by_hand}]"#
            )
        }
    };
    Refusal::new(format!(r#"{what} would take too long with "aim""#), fix)
}

/// The bars after those that [`what_fits`] names, as many or what's left.
fn next_part((first, last): (i64, i64), ends: &[f64], fits: f64) -> String {
    let many = how_many((first, last), ends, fits);
    written(first + many, last.min(first + 2 * many - 1))
}

/// How many of the bars there's time for: at least one, and never all of them, since it was too long.
fn how_many((first, last): (i64, i64), ends: &[f64], fits: f64) -> i64 {
    let many = ends.iter().take_while(|end| **end <= fits).count().max(1) as i64;
    many.min((last - first).max(1))
}

/// `Bars 1-128`, `40 bars` for how many there's time for, and those: `1-40`.
pub(crate) fn what_fits(
    (first, last): (i64, i64),
    ends: &[f64],
    fits: f64,
) -> (String, String, String) {
    let many = how_many((first, last), ends, fits);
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

/// A sample whose recording dawai hasn't got ready.
#[derive(Clone, Debug, PartialEq)]
pub struct NotLoaded {
    pub id: Id,
    pub name: String,
    /// Not known for one that isn't in the song, such as in a private try.
    pub why: Option<NotHere>,
}

impl NotLoaded {
    /// `is missing`
    pub fn is(&self) -> String {
        let why = self.why.as_ref();
        why.map_or("isn't loaded".into(), NotHere::is)
    }
}

/// The recordings these tracks use that dawai hasn't got ready. They're silent, and nothing in the song is wrong.
pub fn not_loaded(dawai: &dyn Dawai, records: &Records, tracks: &[Id]) -> Vec<NotLoaded> {
    let mut nodes = vec![];
    let mut holders = tracks.to_vec();
    while let Some(holder) = holders.pop() {
        let more: Vec<Id> = inside(records, holder, Kind::Node).collect();
        holders.extend(&more);
        nodes.extend(more);
    }
    let mut samples = BTreeSet::new();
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
                    samples.insert(sample);
                }
            }
        }
    }
    if samples.is_empty() {
        return vec![];
    }
    let known = dawai.not_loaded();
    let all = samples.into_iter().map(|id| NotLoaded {
        id,
        name: shown_name(records, id),
        why: { known.iter() }
            .find(|(sample, _)| *sample == id)
            .map(|(_, why)| why.clone()),
    });
    let mut all: Vec<NotLoaded> = all.collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// `Bars 17-24 of the song after #417. #415 and #417 haven't landed yet, and are in it.`
fn first_line(stage: &Stage, (first, last): (i64, i64), only: &[String]) -> String {
    let bars = called_bars((first, last));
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

/// `Bar 17` or `Bars 17-24`.
fn called_bars((first, last): (i64, i64)) -> String {
    match first == last {
        true => format!("Bar {first}"),
        false => format!("Bars {first}-{last}"),
    }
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

impl Words {
    /// `17|1`: where a tick is in the song.
    fn place(&self, at: Ticks) -> String {
        let playing = self.playing.as_ref();
        self.bars
            .place(playing.map_or(at, |playing| playing.place(at)))
    }

    fn reply(&self, known: &Known, heard: &Heard, aimed: Option<&Aimed>) -> String {
        let Some(found) = known.found(heard) else {
            return self.first.clone();
        };
        let each = known.tracks.iter().zip(&self.called);
        let each = each.zip(found.tracks.iter().zip(&heard.pitches));
        let each = each.zip(heard.sides.iter().map(Some).chain(std::iter::repeat(None)));
        let tracks = each.map(|(((track, name), (its, pitches)), sides)| say::Track {
            name: name.clone(),
            numbers: its.numbers,
            why_silent: match its.silent {
                None => String::new(),
                Some(Silence::Broke(_)) => broken_on(heard, its.id).unwrap_or_default(),
                Some(silence) => {
                    let mut repeating = heard.repeating.iter();
                    match repeating.find(|(track, _)| *track == its.id) {
                        Some((_, name)) if silence == Silence::Unclear => stutter::says(name),
                        _ => track.why.says(pitches),
                    }
                }
            },
            notes: its.notes,
            on_kick: its.on_kick,
            pieces: heard.pieces.clone().unwrap_or_default(),
            swing: heard.swings.and_then(|swings| swings.moves),
            brighter: heard.swings.and_then(|swings| swings.brighter),
            side: sides.and_then(measure::Sides::side),
            by_part: (self.parts.as_ref().zip(sides))
                .and_then(|(parts, sides)| side::by_part(parts, sides)),
            is_fed: track.is_fed,
            goes_nowhere: track.goes_nowhere,
            spelled: self.spelled,
        });
        let tracks: Vec<say::Track> = tracks.collect();
        let (mut shown, mut hidden) = (vec![], vec![]);
        for ((its, name), track) in found.tracks.iter().zip(&self.called).zip(tracks) {
            let one = listed::One {
                id: its.id,
                name,
                is_silent: its.numbers.silent,
                why: its.silent,
                goes_nowhere: its.goes_nowhere,
            };
            match self.listed.shows(&one) {
                true => shown.push(track),
                false => hidden.push(one),
            }
        }
        let mut rest = self.listed.rest(&hidden, &self.compare);
        rest += &listed::unmeasured(self.unmeasured);
        let mut after = say::broken(&found.broken) + &say::missing(&self.not_loaded);
        if let (Some(aimed), Some((push, broke))) = (aimed, &heard.push)
            && let Some(line) = say::push(aimed, found.mix.loudness, push, broke)
        {
            after = format!("\n\n{line}{after}");
        }
        let off_time = say::timing(&self.off_time(&found, heard));
        let devices = self.devices.says(&heard.shown, self.spelled);
        let after = off_time + &devices + &after + &self.besides;
        let clashes = self.clashes(known, &found);
        let along = along::says(&self.stretches, &heard.along);
        let (first, master) = (&self.first, &self.master);
        let lines = (&shown[..], &rest[..]);
        say::reply(first, master, &found.mix, lines, &clashes, &along, &after)
    }

    /// The lines about clashes, and about tracks with notes of their own that aren't compared.
    fn clashes(&self, known: &Known, found: &Found) -> String {
        let has_notes = |place: &&usize| {
            let track = found.tracks.get(**place);
            track.is_some_and(|track| track.notes.is_some())
        };
        let own = known.fed.iter().filter(has_notes);
        let own: Vec<&str> = own.map(|&at| &self.called[at][..]).collect();
        let names: Vec<&str> = self.called.iter().map(|name| &name[..]).collect();
        let place = |beat| self.place(known.at(beat));
        let clashes = found.clashes.as_ref().map_or_else(String::new, |worst| {
            say::clashes(worst, &names, &place, self.only_two)
        });
        clashes + &say::not_compared(&own)
    }

    /// The tracks that have notes that start late or make no sound, with the bars and beats of those. A track that's silent
    /// all through isn't one: its own line says why.
    fn off_time(&self, found: &Found, heard: &Heard) -> Vec<say::OffTime> {
        let off = heard.timing.iter().filter_map(|(place, timing)| {
            let track = found.tracks.get(*place)?;
            if track.numbers.silent || timing.late.is_empty() && timing.silent.is_empty() {
                return None;
            }
            let begins = in_time::begins(&heard.starts, track.id);
            let at = |note: usize| begins.get(note).map(|&at| self.place(at));
            let late = timing.late.iter();
            Some(say::OffTime {
                name: self.called[*place].clone(),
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
}

/// A better reason for silence than any that's in the song.
fn broken_on(heard: &Heard, track: Id) -> Option<String> {
    let mut broken = heard.broken.iter();
    let one = broken.find(|one| one.track == Some(track))?;
    Some(format!("silent. {} broke while this played", one.name))
}

#[cfg(test)]
mod tests;
