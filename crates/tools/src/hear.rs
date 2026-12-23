//! `hear`: plays some bars where nobody hears it, and measures them.
//!
//! - `asked` reads what an agent wants to hear.
//! - `in_time` measures the sound while it's rendered, and gives up early if it takes too long.
//! - `silence` knows why a track is silent, and `say` puts it all in words.
//!
//! The song is only needed for a moment. The rest happens where the program renders, and whoever asked waits for it on a
//! thread of its own.
use crate::about::{few, in_order, info, inside, shown_name};
use crate::names::Names;
use crate::{Call, Dawai, Later, Refusal};
use asked::written;
use measure::Numbers;
use song::{Hold, Id, Kind, Records, Song, Value};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use time::Ticks;

mod asked;
mod in_time;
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

pub fn hear(call: &mut Call) -> Result<Later, Refusal> {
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
    let not_loaded = not_loaded(call.dawai, records, &tracks);
    // Where each of the bars ends, in seconds after the first begins: for how many there's time for.
    let map = stage.time_map();
    let second = |at: Ticks| map.seconds(at).0;
    let (one, last) = asked.bars;
    let ends = (one..=last.min(one + MOST_BARS)).filter_map(|bar| {
        let end = names.bars().start_of(bar + 1)?;
        Some(second(end) - second(from))
    });
    let ends: Vec<f64> = ends.collect();
    let is_start = from == Ticks(0);

    let (tell, told) = channel();
    let listens: Listens = Box::new(move |sound| {
        let measured = match sound {
            Ok(sound) => in_time::all(sound, is_start, called, MOST),
            Err(why) => Err(in_time::Stopped::CantPlay(why)),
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
            in_time::Stopped::Busy => busy(),
            in_time::Stopped::CantPlay(why) => cant_play(why),
            in_time::Stopped::TooLong(fits) => too_long(bars, &ends, fits),
        })?;
        Ok(reply(
            &first,
            &master,
            known,
            &numbers,
            &pitches,
            &not_loaded,
        ))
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

/// The recordings these tracks use that dawai hasn't got ready. They're silent, and nothing in the song is wrong.
fn not_loaded(dawai: &dyn Dawai, records: &Records, tracks: &[Id]) -> Vec<String> {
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
    not_loaded: &[String],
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
    say::reply(first, master, together, &tracks, not_loaded)
}

#[cfg(test)]
mod tests;
