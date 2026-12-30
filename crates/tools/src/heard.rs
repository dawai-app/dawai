//! When a change is heard, for every tool that makes one: what an agent asks for, and the first line it reads back.
use crate::names::{Names, grid_clip};
use crate::performed::{covered, is_or_will_be, moved, recording};
use crate::{Call, Dawai, Refusal, tempo};
use song::{By, Fact, Id, Record, Records};
use stage::{Ask, Asked, Place, Stage, When, bars_in_words};
use std::time::{SystemTime, UNIX_EPOCH};
use time::BarBeat;

#[cfg(test)]
mod tests;

/// Whether what lands is heard while the song plays. If that's ever taken away again, this becomes `false`, and the words
/// in tools.json change with it: a test says which.
pub const WHILE_PLAYING: bool = true;

const LONGEST_TITLE: usize = 200;

/// `#417 lands at bar 13, in 1.42 s.`
pub fn first_line(dawai: &dyn Dawai, asked: &Asked) -> String {
    line(dawai, asked, WHILE_PLAYING)
}

fn line(dawai: &dyn Dawai, asked: &Asked, while_playing: bool) -> String {
    let number = asked.number;
    if !dawai.playback().is_playing {
        // What's paused lands at once, unless it needs something else first.
        return format!("{} Nothing is playing.", landing(dawai, asked));
    }
    if while_playing {
        return landing(dawai, asked);
    }
    let song = dawai.stage().song();
    let facts = song.change(number).map(|change| change.facts.as_slice());
    if is_unheard(dawai.stage(), facts.unwrap_or_default()) {
        return format!("#{number} is in the song.");
    }
    format!("#{number} is in the song. It's heard the next time Play is pressed.")
}

/// Whether all of it is in clips that nobody can hear, so that the next Play makes no difference.
fn is_unheard(stage: &Stage, facts: &[Fact]) -> bool {
    let records: &Records = stage.song().records();
    let gone = |id: Id| -> Option<&Record> {
        facts.iter().find_map(|fact| match fact {
            Fact::Gone(gone, record) if *gone == id => Some(record),
            _ => None,
        })
    };
    let record = |id: Id| records.get(id).or_else(|| gone(id));
    // One that was put there from the timeline isn't heard where it was.
    let moved = |fact: &Fact| matches!(fact, Fact::Set { field, .. } if field.to_string() == "row");
    let mut facts = facts.iter().peekable();
    facts.peek().is_some()
        && facts.all(|fact| {
            let clip = grid_clip(record, fact.id()).filter(|clip| !is_or_will_be(stage, *clip));
            !moved(fact) && clip.is_some()
        })
}

/// What a change is about that nobody hears yet, a line for each reason.
pub fn silent(call: &Call, number: u64) -> Vec<String> {
    let stage = call.dawai.stage();
    let mut lines = covered(stage, number);
    lines.extend(moved(stage, number, call.by, &|who| call.name_of(who)));
    lines.extend(tempo::unheard(stage, number, call.by, &|who| {
        call.name_of(who)
    }));
    lines.extend(silent_clips(&*call.dawai, number));
    lines
}

/// The clips in the grid that a change is about and that aren't playing, or about to. One line, however many there are. One that's gone
/// since isn't in it.
fn silent_clips(dawai: &dyn Dawai, number: u64) -> Option<String> {
    let song = dawai.stage().song();
    let records = song.records();
    let mut clips: Vec<Id> = vec![];
    for fact in &song.change(number)?.facts {
        let clip = grid_clip(|id| records.get(id), fact.id());
        let clip = clip.filter(|clip| !is_or_will_be(dawai.stage(), *clip));
        clips.extend(clip.filter(|clip| !clips.contains(clip)));
    }
    let names = Names::new(records);
    let first = names.name(*clips.first()?);
    Some(match clips.len() - 1 {
        0 => {
            let place = names.clip_place(clips[0]);
            format!("{first} is {place}, so it isn't heard until it's launched")
        }
        more => format!(
            "{first} and {more} more are in the grid, so they aren't heard until they're launched"
        ),
    })
}

/// `#417 lands at bar 13, in 1.42 s.`, whether it's heard then or not.
pub fn landing(dawai: &dyn Dawai, asked: &Asked) -> String {
    let number = asked.number;
    let Some(waiting) = &asked.waiting else {
        return format!("#{number} is in the song now.");
    };
    if let Some(place) = waiting.lands {
        let stage = dawai.stage();
        let at = place_words(stage, place);
        let seconds = stage.seconds_until(place).max(0.0);
        let seconds = (seconds * 100.0).round() / 100.0;
        // A bar that has gone by comes again while some bars go round.
        let goes_round = stage.course().goes_round().is_some();
        let comes_again = goes_round
            && matches!(waiting.asked, When::AtBar(_))
            && place.song <= stage.now().song
            && place.running > stage.now().running;
        let again = if comes_again {
            " the next time round"
        } else {
            ""
        };
        return format!("#{number} lands at {at}{again}, in {seconds} s.");
    }
    if let Some(end) = waiting.ends_first {
        let end = bar_words(dawai.stage().time_map().bar_beat(end));
        return format!(
            "#{number} waits for {}. The song ends before that, at {end}.",
            waiting.asked
        );
    }
    if !waiting.held {
        return match while_looping(dawai.stage()) {
            Some(bars) => format!(
                "#{number} waits for {}. The song doesn't get there {bars}.",
                waiting.asked
            ),
            None => format!("#{number} waits for {}.", waiting.asked),
        };
    }
    let changes = waiting.needs.iter().map(|number| format!("#{number}"));
    let files = waiting.loading.iter();
    let records = dawai.stage().song().records();
    let files = files.map(|file| format!("{} to load", recording(records, file)));
    let all: Vec<String> = changes.chain(files).collect();
    format!("#{number} waits for {}.", all.join(" and "))
}

/// `bar 9`, or `9|3` in the middle of one.
pub(crate) fn place_words(stage: &Stage, place: Place) -> String {
    bar_words(stage.time_map().bar_beat(place.song))
}

pub(crate) fn bar_words(at: BarBeat) -> String {
    match at.beat {
        1.0 => format!("bar {}", at.bar),
        beat => format!("{}|{}", at.bar, (beat * 1000.0).round() / 1000.0),
    }
}

/// `while bars 17-20 loop`, if the song goes round some bars, or comes to them.
pub fn while_looping(stage: &Stage) -> Option<String> {
    let bars = bars_in_words(stage.time_map(), stage.course().goes_round()?);
    let loops = if bars.starts_with("bars") {
        "loop"
    } else {
        "loops"
    };
    Some(format!("while {bars} {loops}"))
}

/// What the stage is asked, for the agent that calls. `title` is what it says it did, if it said.
pub fn ask(call: &Call, title: Option<&str>) -> Result<Ask, Refusal> {
    let when = call.fields.get("when").and_then(|when| when.as_str());
    let when = moment(when)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let date = now.map_or(0, |now| now.as_millis() as i64);
    let at = call.dawai.playback().at;
    let bar = call.dawai.stage().time_map().bar_beat(at).bar;
    let by = By {
        title: title.map(titled).transpose()?.flatten(),
        ..By::new(call.by, date, bar)
    };
    let ask = Ask::agent(by);
    Ok(match when {
        Some(when) => ask.at(when),
        None => ask,
    })
}

/// What an agent says it did, as others can read it: on one line, or it could pass for several, and as long as dawai's own
/// titles are at most. Without a word in it dawai's own is better.
fn titled(said: &str) -> Result<Option<String>, Refusal> {
    let is_space = |c: char| c.is_whitespace() || c.is_control();
    let words = said.split(is_space).filter(|word| !word.is_empty());
    let line = words.collect::<Vec<_>>().join(" ");
    let length = line.chars().count();
    if length > LONGEST_TITLE {
        let wrong = format!("`say` has {length} characters");
        let fix = format!("Say it in a few words, {LONGEST_TITLE} characters at most");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(Some(line).filter(|line| !line.is_empty()))
}

pub(crate) fn moment(when: Option<&str>) -> Result<Option<When>, Refusal> {
    let Some(when) = when else {
        return Ok(None);
    };
    let read = when.parse();
    read.map(Some).map_err(|_| {
        let fix = "Use now, beat, bar, 4 bars, loop or bar 33";
        Refusal::new(format!("\"{when}\" isn't a moment"), fix)
    })
}
