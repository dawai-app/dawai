//! `hear`: plays some bars where nobody hears it, and measures them.
//!
//! - `asked` reads what an agent wants to hear.
//! - `measure` takes the sound as it's rendered, and gives up in time if it takes too long.
//! - `silence` knows why a track is silent, and `say` puts it all in words.
//!
//! The song is only needed for a moment. The rest happens where the program renders, and whoever asked waits for it on a
//! thread of its own.
use crate::about::{few, in_order};
use crate::names::Names;
use crate::{Answer, Call, Refusal};
use asked::written;
use measure::Numbers;
use song::{Id, Kind, Song};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use time::Ticks;

mod asked;
mod measure_it;
mod say;
mod silence;

/// Some bars of the timeline, with every edit in them, also those that wait to land.
#[derive(Clone, Debug, PartialEq)]
pub struct ToHear {
    pub from: Ticks,
    pub to: Ticks,
    /// Each of these is listened to by itself too, after its level.
    pub tracks: Vec<Id>,
    /// Only these are in the final mix. The others play too, so that a bass still ducks, but nobody hears them.
    pub only_these: bool,
}

/// What's rendered, a piece at a time.
pub trait Sound {
    /// Samples a second.
    fn rate(&self) -> u32;
    /// How many there will be.
    fn samples(&self) -> usize;
    /// The next piece: the final mix, and then each track that was asked for. They're equally long. Nothing once it's over.
    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]>;
    /// The pitch of every note each of those tracks plays in there.
    fn pitches(&self) -> Vec<Vec<i64>>;
}

/// Is given the sound once it's there, or why it can't be played. It takes as long as it takes, so not on the thread that
/// has the song.
pub type Listens = Box<dyn FnOnce(Result<&mut dyn Sound, String>) + Send>;

/// The longest a whole call takes, so that it's under the 50 seconds an agent waits.
const MOST: Duration = Duration::from_secs(45);
/// If nothing has come by then, nothing will in time.
const GIVES_UP: Duration = Duration::from_secs(48);

/// What's known of a track before it's heard.
struct Track {
    name: String,
    /// Why it's silent, if it is: with no notes in those bars, and with some.
    why: [String; 2],
    goes_nowhere: bool,
}

pub fn hear(call: &mut Call) -> Result<Answer, Refusal> {
    let called = Instant::now();
    let stage = call.dawai.stage();
    let song = stage.song();
    let records = song.records();
    let names = Names::new(records);
    let asked = asked::read(&names, call.fields)?;
    let only_these = !asked.tracks.is_empty();
    let tracks = match only_these {
        true => asked.tracks.clone(),
        false => {
            let mut all = in_order(records, Kind::Track);
            all.retain(|id| *id != Id::MAIN);
            all
        }
    };
    let (from, to) = (asked.from, asked.to);
    let known: Vec<Track> = tracks
        .iter()
        .map(|&track| Track {
            name: names.name(track),
            why: [0, 1].map(|notes| silence::why(&names, track, (from, to), notes)),
            goes_nowhere: records.goes_nowhere(track),
        })
        .collect();
    let waiting = stage.waiting().into_iter().filter(|one| !one.is_cue);
    let waiting = waiting.map(|one| one.number).collect();
    let heard: Vec<String> = match only_these {
        true => known.iter().map(|track| track.name.clone()).collect(),
        false => vec![],
    };
    let first = first_line(song, asked.bars, &heard, waiting);
    let master = names.name(Id::MAIN);
    // Where each of the bars ends, in seconds after the first begins: for how many there's time for.
    let map = stage.time_map();
    let second = |at: Ticks| map.seconds(at).0;
    let (one, last) = asked.bars;
    let ends = (one..=last.min(one + MOST_BARS)).filter_map(|bar| {
        let end = names.bars.start_of(bar + 1)?;
        Some(second(end) - second(from))
    });
    let ends: Vec<f64> = ends.collect();
    let is_start = from == Ticks(0);

    let (tell, told) = channel();
    let listens: Listens = Box::new(move |sound| {
        let measured = match sound {
            Ok(sound) => measure_it::all(sound, is_start, called, MOST),
            Err(why) => Err(measure_it::Stopped::CantPlay(why)),
        };
        let _ = tell.send(measured); // whoever asked can be gone
    });
    let to_hear = ToHear {
        from,
        to,
        tracks,
        only_these,
    };
    let asked_for = call.dawai.render(to_hear, listens);
    asked_for.map_err(cant_play)?;
    let bars = asked.bars;
    Ok(Box::new(move || {
        let left = GIVES_UP.saturating_sub(called.elapsed());
        let measured = told.recv_timeout(left).map_err(|gone| match gone {
            RecvTimeoutError::Timeout => busy(),
            RecvTimeoutError::Disconnected => cant_play("there was a fault in dawai".into()),
        })?;
        let (numbers, pitches) = measured.map_err(|stopped| match stopped {
            measure_it::Stopped::Busy => busy(),
            measure_it::Stopped::CantPlay(why) => cant_play(why),
            measure_it::Stopped::TooLong(fits) => too_long(bars, &ends, fits),
        })?;
        Ok(reply(&first, &master, known, &numbers, &pitches))
    }))
}

/// For how many bars it's worked out where they end. More never fit.
const MOST_BARS: i64 = 2_000;

fn cant_play(why: String) -> Refusal {
    let wrong = format!("dawai couldn't play that: {why}");
    Refusal::new(wrong, "Try other bars, or ask the person to look at dawai")
}

fn busy() -> Refusal {
    let wrong = "dawai is still busy with something else it has to render";
    Refusal::new(wrong, "Try again in a moment")
}

/// `fits` is how many seconds of this there's time for.
fn too_long((first, last): (i64, i64), ends: &[f64], fits: f64) -> Refusal {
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
    Refusal::new(
        format!("{what} would take too long"),
        format!("hear can do about {can} of this song at once. Use \"bars\": \"{bars}\""),
    )
}

/// `Bars 17-24 of the song after #417. #415 and #417 haven't landed yet, and are in it.`
fn first_line(
    song: &Song,
    (first, last): (i64, i64),
    only: &[String],
    mut waiting: Vec<u64>,
) -> String {
    let bars = match first == last {
        true => format!("Bar {first}"),
        false => format!("Bars {first}-{last}"),
    };
    let of = match only {
        [] => "the song".into(),
        some => few(some),
    };
    let last = song.since(0).next_back();
    let after = last.map_or(String::new(), |change| format!(" after #{}", change.number));
    let mut line = format!("{bars} of {of}{after}.");
    if !only.is_empty() {
        line += " The other tracks played too, unheard.";
    }
    waiting.sort_unstable();
    let numbers: Vec<String> = waiting.iter().map(|number| format!("#{number}")).collect();
    match &numbers[..] {
        [] => {}
        [one] => line += &format!(" {one} hasn't landed yet, and is in it."),
        some => line += &format!(" {} haven't landed yet, and are in it.", few(some)),
    }
    line
}

/// `numbers` has the final mix first, and then each track.
fn reply(
    first: &str,
    master: &str,
    known: Vec<Track>,
    numbers: &[Numbers],
    pitches: &[Vec<i64>],
) -> String {
    let [together, each @ ..] = numbers else {
        return first.into();
    };
    let tracks = known.into_iter().zip(each).zip(pitches);
    let tracks: Vec<say::Track> = tracks
        .map(|((track, numbers), pitches)| {
            let range = pitches.iter().min().zip(pitches.iter().max());
            let [without, with] = track.why;
            say::Track {
                name: track.name,
                numbers: *numbers,
                why_silent: if pitches.is_empty() { without } else { with },
                notes: range.map(|(low, high)| (pitches.len(), *low, *high)),
                goes_nowhere: track.goes_nowhere,
            }
        })
        .collect();
    say::reply(first, master, together, &tracks)
}

#[cfg(test)]
mod tests;
