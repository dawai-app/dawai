//! How loud each section of some bars is. `stretches` cuts the bars up and says what the song has in each, `Along` measures
//! the final mix stretch by stretch while it's rendered, and `says` puts both in words.
use super::in_time::{Fade, SHORTEST};
use super::say;
use super::silence::is_unheard;
use crate::about::{few, shortened, time_in, timeline};
use crate::names::Names;
use crate::places::Bars;
use measure::{Meter, Numbers, UnusableRate};
use song::{Id, Kind};
use time::Ticks;

/// The most lines there are.
const MOST_LINES: usize = 24;
/// Without sections, a line is for this many bars, or twice as many, and so on.
const BARS_EACH: i64 = 8;
/// With more tracks than this, only the first few are named.
const MOST_NAMED: usize = 6;
const FIRST_NAMED: usize = 3;
/// Longer names of sections and tracks are cut, so that all the lines fit in a reply.
const LONGEST_NAME: usize = 40;

/// Said under the numbers when there are these lines.
pub const MEANS: &str = "Each stretch is measured by itself, so together they don't add up to the number for all of it.";

/// The bars cut up. With none, there's nothing to say.
#[derive(Debug, Default)]
pub struct Stretches {
    each: Vec<Stretch>,
    /// What's said of the sections that don't get a line.
    more: String,
}

#[derive(Debug)]
struct Stretch {
    /// Such as `9-16, Build`.
    head: String,
    /// Such as `Clips of Pad and Bass`.
    clips: String,
    end: Ticks,
}

impl Stretches {
    /// Where each ends. The first begins with the bars, and each other one where the one before it ends.
    pub fn ends(&self) -> Vec<Ticks> {
        self.each.iter().map(|one| one.end).collect()
    }
}

/// `tracks` are those that are listened to, with their names, in the song's order. `only_these` if the agent named them in
/// `what`: then they're never said to be every track. Those that can't be heard aren't named.
pub fn stretches(
    names: &Names,
    tracks: &[(Id, &str)],
    only_these: bool,
    (from, to): (Ticks, Ticks),
    (first, last): (i64, i64),
) -> Stretches {
    let (records, bars) = (names.records, names.bars());
    let mut sections: Vec<(Ticks, Id)> = records
        .of(Kind::Section)
        .filter_map(|(id, _)| Some((time_in(records, id, "at")?, id)))
        .filter(|(at, _)| *at < to)
        .collect();
    sections.sort_by_key(|(at, id)| (*at, *id));
    let name = |id: Id| shortened(records.name(id).unwrap_or_default(), LONGEST_NAME);
    // Where each begins, and the section's name.
    let mut begins: Vec<(Ticks, Option<String>)> = vec![];
    if sections.is_empty() {
        let mut each = BARS_EACH;
        while (last - first + 1)
            .unsigned_abs()
            .div_ceil(each.unsigned_abs())
            > MOST_LINES as u64
        {
            each *= 2;
        }
        let starts = (first..=last).step_by(each as usize);
        begins.extend(starts.filter_map(|bar| Some((bars.start_of(bar)?, None))));
        // `to` is sooner than the end of `last` if there was no time for all of them.
        begins.retain(|(at, _)| *at < to);
    } else {
        // The last one that begins by `from` is the one the bars begin in.
        let before = sections.iter().take_while(|(at, _)| *at <= from).count();
        match before.checked_sub(1) {
            Some(within) => begins.push((from, Some(name(sections[within].1)))),
            None => begins.push((from, None)),
        }
        for &(at, id) in &sections[before..] {
            begins.push((at, Some(name(id))));
        }
        // Two at one place: the later of them has the stretch.
        begins.dedup_by(|next, one| {
            let same = next.0 == one.0;
            if same {
                one.1 = next.1.take();
            }
            same
        });
    }
    if begins.len() < 2 {
        return Stretches::default();
    }
    let more = match begins.get(MOST_LINES) {
        None => String::new(),
        Some((at, name)) => {
            let many = begins.len() - MOST_LINES;
            let sections = match many {
                1 => "section doesn't",
                _ => "sections don't",
            };
            let name = name.as_deref().unwrap_or_default();
            let place = written(bars, *at);
            format!(
                "\n{many} more {sections} fit here, from {name} at bar {place} on. Ask for those bars."
            )
        }
    };
    let clips: Vec<(&str, Vec<(Ticks, Ticks)>, bool)> = tracks
        .iter()
        .map(|&(track, name)| {
            let clips = timeline(records, track).into_iter();
            let spans = clips.filter_map(|clip| records.plays_at(clip));
            (name, spans.collect(), !is_unheard(names, track))
        })
        .collect();
    let ends = begins.iter().skip(1).map(|(at, _)| *at).chain([to]);
    let each = begins.iter().zip(ends).take(MOST_LINES);
    let each = each.map(|((start, name), end)| {
        // The last bar it reaches into.
        let ends_in = bars.bar(Ticks(end.0 - 1));
        let mut head = written(bars, *start);
        if ends_in > bars.bar(*start) {
            head += &format!("-{ends_in}");
        }
        if let Some(name) = name {
            head += &format!(", {name}");
        }
        let has_one =
            |spans: &[(Ticks, Ticks)]| spans.iter().any(|(at, over)| *at < end && *over > *start);
        let there = || clips.iter().filter(|(_, spans, _)| has_one(spans));
        let playing: Vec<String> = there()
            .filter(|(_, _, is_heard)| *is_heard)
            .map(|(name, ..)| shortened(name, LONGEST_NAME))
            .collect();
        let clips = match playing.is_empty() && there().next().is_some() {
            true => "No clips that can be heard".into(),
            false => clips_of(playing, (!only_these).then_some(tracks.len())),
        };
        Stretch { head, clips, end }
    });
    Stretches {
        each: each.collect(),
        more,
    }
}

/// `9`, or `9|3` if it isn't a bar line.
fn written(bars: &Bars, at: Ticks) -> String {
    let bar = bars.bar(at);
    match bars.start_of(bar) == Some(at) {
        true => bar.to_string(),
        false => bars.place(at),
    }
}

/// `every` is how many tracks the song has, if all of them are listened to.
fn clips_of(mut playing: Vec<String>, every: Option<usize>) -> String {
    if playing.is_empty() {
        return "No clips".into();
    }
    if every == Some(playing.len()) && playing.len() > 1 {
        return "Clips of every track".into();
    }
    if playing.len() > MOST_NAMED {
        let more = playing.len() - FIRST_NAMED;
        playing.truncate(FIRST_NAMED);
        playing.push(format!("{more} more"));
    }
    format!("Clips of {}", few(&playing))
}

/// One stretch of the final mix, as it was heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub numbers: Numbers,
    /// Too short for the standard's loudness.
    pub is_short: bool,
}

/// Measures one stretch after another. Each is cut out of the song as if it had been asked for by itself.
pub struct Along {
    rate: u32,
    /// Where each stretch ends, in samples from where the first begins.
    ends: Vec<usize>,
    /// Whether the first stretch begins in the middle of the song.
    cut_start: bool,
    /// Where the one that's being measured begins, and what has measured it so far.
    start: usize,
    meter: Meter,
    done: Vec<Measured>,
    faded: Vec<[f32; 2]>,
}

impl Along {
    /// Nothing if there are no stretches.
    pub fn new(
        rate: u32,
        ends: Vec<usize>,
        cut_start: bool,
    ) -> Result<Option<Along>, UnusableRate> {
        let meter = Meter::new(rate)?;
        Ok((!ends.is_empty()).then(|| Along {
            rate,
            ends,
            cut_start,
            start: 0,
            meter,
            done: vec![],
            faded: vec![],
        }))
    }

    /// The sound ends at this sample, sooner than was thought. It's called before the fade into that is added.
    pub fn ends_at(&mut self, end: usize) {
        self.ends.retain(|&one| one < end);
        self.ends.push(end);
    }

    /// The next piece of the final mix, `at` samples from the start.
    pub fn add(&mut self, mut at: usize, mut piece: &[[f32; 2]], fade: usize) {
        while let Some(&end) = self.ends.get(self.done.len()) {
            let many = end.saturating_sub(at).min(piece.len());
            let (now, rest) = piece.split_at(many);
            let fade = Fade::of_stretch(
                fade,
                end - self.start,
                self.cut_start || !self.done.is_empty(),
            );
            let from = at - self.start;
            match fade.reaches(from, many) {
                false => self.meter.add(now),
                true => {
                    self.faded.clear();
                    let each = now.iter().zip(from..);
                    self.faded
                        .extend(each.map(|(sample, at)| sample.map(|x| x * fade.at(at))));
                    self.meter.add(&self.faded);
                }
            }
            (at, piece) = (at + many, rest);
            if at < end {
                return;
            }
            self.finish_one();
        }
    }

    fn finish_one(&mut self) {
        let Some(&end) = self.ends.get(self.done.len()) else {
            return;
        };
        let new = Meter::new(self.rate).expect("it took this rate before");
        let meter = std::mem::replace(&mut self.meter, new);
        let shortest = (f64::from(self.rate) * SHORTEST).ceil() as usize;
        self.done.push(Measured {
            numbers: meter.finish(),
            is_short: end - self.start < shortest,
        });
        self.start = end;
    }

    /// Every stretch, also one the sound ended before.
    pub fn finish(mut self) -> Vec<Measured> {
        while self.done.len() < self.ends.len() {
            self.finish_one();
        }
        self.done
    }
}

/// The lines, or nothing.
pub fn says(stretches: &Stretches, measured: &[Measured]) -> String {
    if stretches.each.is_empty() {
        return String::new();
    }
    let mut lines = "\n\nAlong the bars:".to_string();
    for (stretch, measured) in stretches.each.iter().zip(measured) {
        let (head, clips) = (&stretch.head, &stretch.clips);
        lines += &format!("\n{head}: {}. {clips}", level(measured));
    }
    lines + &stretches.more
}

fn level(Measured { numbers, is_short }: &Measured) -> String {
    let Some(peak) = numbers.peak.filter(|_| !numbers.silent) else {
        return "silent".into();
    };
    let loudness = match numbers.loudness {
        _ if *is_short => "too short for a loudness".into(),
        Some(loudness) => format!("{} LUFS", say::tenths(loudness)),
        None => "too quiet for a loudness".into(),
    };
    let loudness_said = numbers.loudness.filter(|_| !*is_short);
    format!("{loudness}, {}", say::peak_beside(peak, loudness_said))
}

#[cfg(test)]
mod tests;
