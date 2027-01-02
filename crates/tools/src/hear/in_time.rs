//! Measures a sound while it's rendered: everything that's listened to at once, a short piece of each at a time.
use super::Sound;
use super::along::{Along, Measured};
use super::devices::Showed;
use super::push::Push;
use crate::names::Names;
use measure::{
    ClashMeter, Clashes, Meter, Note, NoteMeter, Numbers, PieceMeter, SideMeter, Sides, SwingMeter,
    Swings, Timing, TimingMeter, UnusableRate,
};
use song::{Id, Kind, Records};
use stage::PlayingNow;
use std::sync::Arc;
use std::time::{Duration, Instant};
use time::{TICKS_PER_QUARTER, Ticks, TimeMap};

/// A stretch that's cut out of a song begins and ends in the middle of its sound. That would be a click, with its own peak
/// and brightness, so this much of each end is faded. It's only in the numbers: what's rendered isn't changed.
const FADE: f64 = 0.001; // seconds

/// The standard's loudness needs this much sound. Less is given silence after it.
pub(super) const SHORTEST: f64 = 0.4; // seconds

/// How long it has to have worked before it's said how long all of it takes.
const TRIES: Duration = Duration::from_millis(1_500);

/// A Mac can become busier than it was, so not everything that would just fit is offered.
const SPARE: f64 = 0.8;
/// All the bars are only gone on with past the last good place to stop if they're expected within this much of the time.
/// There's no stopping in the middle of the last bar, and a song that takes nearly all of it was refused there.
const SURE: f64 = 0.95;
/// A sound that hasn't been heard for this long is over. The render counts it the same way.
const QUIET: f64 = 2.0; // seconds

#[derive(Debug, PartialEq)]
pub(crate) enum Stopped {
    /// Others were first, and what's left of the time isn't enough.
    Busy,
    /// Only about this many seconds of it can be done in one call.
    TooLong(f64),
    CantPlay(String),
}

/// Which ends of it are cut out of a longer sound.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub start: bool,
    pub end: bool,
}

#[derive(Debug, PartialEq)]
pub struct Heard {
    /// The final mix, and then each track.
    pub numbers: Vec<Numbers>,
    /// The final mix, a stretch at a time, if it's cut into any.
    pub along: Vec<Measured>,
    /// What each track plays.
    pub pitches: Vec<Vec<i64>>,
    /// Where every track's notes begin.
    pub starts: Vec<(Id, Vec<(Ticks, i64)>)>,
    /// Where each track is between left and right.
    pub sides: Vec<Sides>,
    /// How the last of those tracks comes and goes.
    pub last: Shape,
    /// Its pitch, and how its brightness moves, if this was one whole note.
    pub note: Option<Note>,
    /// Where each separate piece of a track begins and ends, in seconds. Only of some bars, if that's the only track.
    pub pieces: Option<Vec<(f64, f64)>>,
    /// How that track moves, or the one that plays a note. Nothing if other tracks go into it.
    pub swings: Option<Swings>,
    pub broken: Vec<Broken>,
    /// Where tracks clash. Nothing if it wasn't looked for.
    pub clashes: Option<Clashes>,
    /// Which notes start late or make no sound, for each track that's compared for clashes: its place among the tracks,
    /// from 0 for the first one after the final mix. The notes are counted as [`begins`] gives them.
    pub timing: Vec<(usize, Timing)>,
    /// How many bars were measured, if there was no time for all of them and it ended at a bar line.
    pub ended: Option<usize>,
    /// What was found for an `aim`, and the nodes that broke while it was tried. It's found after all the rest.
    pub push: Option<(Push, Vec<Broken>)>,
    /// What the nodes that were read showed.
    pub shown: Vec<Showed>,
    /// The tracks that are silent because a Stutter repeats silence, and its name.
    pub repeating: Vec<(Id, String)>,
}

/// Which tracks are compared for clashes and looked at for timing, and what says where the beats are.
pub struct Among {
    /// Every track that's listened to, in order.
    pub all: Vec<Id>,
    /// Which of the tracks, from 0 for the first one after the final mix.
    pub tracks: Vec<usize>,
    pub counts: Counts,
    pub from: Ticks,
    pub to: Ticks,
    /// The only track there is, if no other goes into it: then its own notes say when it could move.
    pub only: Option<Id>,
    /// Where each stretch of the final mix ends, if each is to be measured by itself.
    pub ends: Vec<Ticks>,
    /// Where it may end early, if there's no time for all of it: the end of each bar but the last, in order. Empty if it's
    /// all or nothing.
    pub lines: Vec<Ticks>,
}

/// What says on which sample a tick is, as the render counts them.
pub enum Counts {
    /// For bars of the song.
    Song(TimeMap),
    /// By the running clock, for what's playing now.
    Now(Arc<PlayingNow>),
}

impl Counts {
    /// Only the distance between two of these means something.
    fn sample(&self, at: Ticks, rate: u32) -> i64 {
        match self {
            Counts::Song(map) => map.seconds(at).nearest_sample(f64::from(rate)),
            Counts::Now(playing) => playing.sample(at, rate),
        }
    }
}

impl Among {
    /// The sample each of that track's notes begins at, and its pitch.
    fn notes(&self, rate: u32, starts: &[(Id, Vec<(Ticks, i64)>)]) -> Option<Vec<(u64, f64)>> {
        let (_, notes) = starts.iter().find(|(track, _)| Some(*track) == self.only)?;
        let sample = |at| self.counts.sample(at, rate);
        let first = sample(self.from);
        let notes = notes.iter();
        let notes = notes.filter_map(|(at, pitch)| {
            let at = u64::try_from(sample(*at) - first).ok()?;
            Some((at, *pitch as f64))
        });
        let mut notes: Vec<(u64, f64)> = notes.collect();
        notes.sort_unstable_by_key(|note| note.0);
        Some(notes)
    }

    /// The stretches, their ends counted as the render counts.
    fn along(&self, rate: u32, cut: Cut) -> Result<Option<Along>, UnusableRate> {
        let sample = |at| self.counts.sample(at, rate);
        let first = sample(self.from);
        let ends = self.ends.iter();
        let ends = ends.map(|&at| (sample(at) - first).max(0) as usize);
        Along::new(rate, ends.collect(), cut.start)
    }

    /// It's told the sample of every quarter note from `from` on, in every signature, counted as the render counts.
    fn meter(&self, rate: u32, samples: usize) -> Option<ClashMeter> {
        if self.tracks.len() < 2 {
            return None;
        }
        let sample = |at| self.counts.sample(at, rate);
        let first = sample(self.from);
        let quarters = (self.from.0..self.to.0).step_by(TICKS_PER_QUARTER as usize);
        let beats = quarters.map(|at| (sample(Ticks(at)) - first) as u64);
        let beats: Vec<u64> = beats.take_while(|&at| at < samples as u64).collect();
        ClashMeter::new(rate, self.tracks.len(), &beats, samples as u64).ok()
    }

    /// For each of the tracks, one that's told the sample of every note, counted as the render counts: by the tempo map,
    /// never by one tempo.
    fn timing(
        &self,
        rate: u32,
        samples: usize,
        starts: &[(Id, Vec<(Ticks, i64)>)],
    ) -> Vec<(usize, TimingMeter)> {
        let sample = |at| self.counts.sample(at, rate);
        let first = sample(self.from);
        let meters = self.tracks.iter().filter_map(|&place| {
            let notes = begins(starts, *self.all.get(place)?);
            let notes = notes
                .into_iter()
                .map(|at| (sample(at) - first).max(0) as u64);
            let notes: Vec<u64> = notes.collect();
            let from_silence = self.from == Ticks(0);
            let meter = TimingMeter::new(rate, &notes, samples as u64, from_silence).ok()?;
            Some((place, meter))
        });
        meters.collect()
    }
}

/// Where each note of this track begins, in order.
pub fn begins(starts: &[(Id, Vec<(Ticks, i64)>)], track: Id) -> Vec<Ticks> {
    let notes = starts.iter().filter(|(its, _)| *its == track);
    let mut begins: Vec<Ticks> = notes
        .flat_map(|(_, notes)| notes.iter().map(|&(at, _)| at))
        .collect();
    begins.sort_by_key(|at| at.0);
    begins
}

/// A node that broke while it was played, and was switched off from then on.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub node: Id,
    /// Nothing for one that's in the song itself.
    pub track: Option<Id>,
    /// Such as `Bass/Filter`.
    pub name: String,
}

pub(super) fn named(song: &Records, broken: Vec<Id>) -> Vec<Broken> {
    let names = Names::new(song);
    let named = broken.into_iter().map(|node| Broken {
        node,
        track: match node.kind() {
            Kind::Track => Some(node),
            _ => song.track_of(node),
        },
        name: names.name(node),
    });
    named.collect()
}

/// In seconds from the start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub loudest: f64,
    /// When it has died away. Nothing if it was never there.
    pub over: Option<f64>,
    /// It was stopped, and this track could still be heard. What else is listened to doesn't count.
    pub still_sounds: bool,
    pub all: f64,
}

/// How loud the whole of some bars is, which start at `from`. It's measured as `hear` measures it, faded ends and all, so
/// that two of these can be told apart only by what was played.
pub fn loudness(sound: &mut dyn Sound, from: Ticks) -> Result<Option<f64>, String> {
    let cut = Cut {
        start: from != Ticks(0),
        end: true,
    };
    let heard = all(sound, cut, None, None, Instant::now(), Duration::MAX, 1.0);
    match heard {
        Ok(heard) => Ok(heard.numbers.first().and_then(|mix| mix.loudness)),
        Err(Stopped::CantPlay(why)) => Err(why),
        Err(Stopped::Busy | Stopped::TooLong(_)) => unreachable!("it has all the time there is"),
    }
}

/// Measures all of it. `held` is how many seconds a note is held, if this is one by itself. `called` is when an agent asked,
/// and `most` how long that may take. `times` is how many times over as long as this one render the whole of it takes.
pub fn all(
    sound: &mut dyn Sound,
    cut: Cut,
    among: Option<&Among>,
    held: Option<f64>,
    called: Instant,
    most: Duration,
    times: f64,
) -> Result<Heard, Stopped> {
    let waited = called.elapsed();
    let began = Instant::now();
    if waited >= most {
        return Err(Stopped::Busy);
    }
    let rate = sound.rate();
    let pitches = sound.pitches();
    let starts = sound.starts();
    let mut meters: Vec<Meter> = vec![];
    let mut sides: Vec<SideMeter> = vec![];
    let new = || Meter::new(rate).map_err(|e| Stopped::CantPlay(e.to_string()));
    let fade = Fade {
        long: (f64::from(rate) * FADE) as usize,
        samples: sound.samples(),
        cut,
    };
    let mut clashes = among.and_then(|among| {
        let meter = among.meter(rate, fade.samples)?;
        Some((&among.tracks, meter))
    });
    let mut timing = among.map_or(vec![], |among| among.timing(rate, fade.samples, &starts));
    let along = among.map(|among| among.along(rate, cut)).transpose();
    let mut along = along
        .map_err(|e| Stopped::CantPlay(e.to_string()))?
        .flatten();
    let mut comes_and_goes = ComesAndGoes::default();
    let mut fade = fade;
    // The bar lines it may end at, as samples, and the first of them that the sound hasn't reached.
    let lines: Vec<usize> = among.map_or_else(Vec::new, |among| {
        let sample = |at| among.counts.sample(at, rate);
        let first = sample(among.from);
        let lines = among.lines.iter();
        lines
            .map(|&at| (sample(at) - first).max(0) as usize)
            .collect()
    });
    let (mut line, mut ended) = (0, None);
    let seconds = |at: usize| at as f64 / f64::from(rate);
    let note = held.map(|held| {
        let samples = (held * f64::from(rate)).round() as u64;
        Ok(NoteMeter::new(rate)?.held(samples))
    });
    let note: Result<Option<NoteMeter>, UnusableRate> = note.transpose();
    let mut note = note.map_err(|e| Stopped::CantPlay(e.to_string()))?;
    // Only some bars are compared for clashes, and there it's worth knowing how a track falls into pieces.
    let gaps = among.map(|_| PieceMeter::new(rate)).transpose();
    let mut gaps = gaps.map_err(|e| Stopped::CantPlay(e.to_string()))?;
    let notes = match among {
        Some(among) => among.notes(rate, &starts),
        // Its pitch only counts beside others.
        None => held.map(|_| vec![(0, 0.0)]),
    };
    let swings = notes.map(|notes| SwingMeter::new(rate, &notes)).transpose();
    let mut swings = swings.map_err(|e| Stopped::CantPlay(e.to_string()))?;
    let (mut done, mut faded) = (0, vec![]);
    loop {
        let said = sound.took();
        let Some(pieces) = sound.piece() else {
            break;
        };
        while meters.len() < pieces.len() {
            meters.push(new()?);
        }
        // The first place is the final mix, and it's only said of tracks.
        while sides.len() + 1 < pieces.len() {
            sides.push(SideMeter::new(rate).map_err(|e| Stopped::CantPlay(e.to_string()))?);
        }
        let mut long = pieces.first().map_or(0, Vec::len);
        // Whether to end at a bar line is settled before anything of the fade into it is measured.
        while ended.is_none()
            && let Some(&here) = lines.get(line)
            && here < done + long + fade.long
        {
            let next = lines.get(line + 1).copied().unwrap_or(fade.samples);
            let pace = Pace {
                done: seconds(done + long),
                all: seconds(fade.samples),
                took: said.unwrap_or_else(|| began.elapsed()),
                times,
            };
            if !pace.ends_here(seconds(next), waited, most) {
                line += 1;
                continue;
            }
            ended = Some(line);
            fade.samples = here;
            if let Some(along) = &mut along {
                along.ends_at(here);
            }
            for (_, meter) in &mut timing {
                meter.ends_at(here as u64);
            }
        }
        if ended.is_some() {
            long = long.min(fade.samples - done);
        }
        if let (Some(along), Some(mix)) = (&mut along, pieces.first()) {
            along.add(done, &mix[..long], fade.long);
        }
        for (place, (meter, piece)) in meters.iter_mut().zip(pieces).enumerate() {
            let piece = &piece[..long.min(piece.len())];
            let heard = match fade.reaches(done, long) {
                false => piece,
                true => {
                    faded.clear();
                    let each = piece.iter().zip(done..);
                    faded.extend(each.map(|(sample, at)| sample.map(|x| x * fade.at(at))));
                    &faded
                }
            };
            meter.add(heard);
            if let Some(sides) = place.checked_sub(1).and_then(|track| sides.get_mut(track)) {
                sides.add(heard);
            }
            // It gets the sound as it is: a faded cut would look like a beginning.
            if let Some((_, meter)) = timing.iter_mut().find(|(track, _)| *track + 1 == place) {
                meter.add(piece);
            }
            if let Some((tracks, meter)) = &mut clashes {
                // The first place is the final mix.
                if let Some(track) = tracks.iter().position(|&track| track + 1 == place) {
                    meter.add(track, heard);
                }
            }
        }
        if let Some(last) = pieces.last().map(|last| &last[..long.min(last.len())]) {
            comes_and_goes.add(done, last);
            // The first is the final mix, so with two there's one track.
            if let Some(gaps) = gaps.as_mut().filter(|_| pieces.len() == 2) {
                gaps.add(last);
            }
            if let Some(note) = &mut note {
                note.add(last);
            }
            if let Some(swings) = &mut swings {
                swings.add(last);
            }
        }
        done += long;
        if ended.is_some() {
            if done >= fade.samples {
                break;
            }
            continue;
        }
        // With a bar line ahead that it could end at, it only has to get that far.
        let next = lines.get(line).copied();
        let pace = Pace {
            done: seconds(done),
            all: seconds(next.unwrap_or_else(|| sound.samples())),
            took: said.unwrap_or_else(|| began.elapsed()),
            times,
        };
        pace.is_in_time(waited, most)?;
    }
    let short = (f64::from(rate) * SHORTEST).ceil() as usize;
    if done < short {
        let silence = vec![[0.0; 2]; short - done];
        meters.iter_mut().for_each(|meter| meter.add(&silence));
    }
    let one_track = meters.len() == 2;
    let broken = sound.broken();
    let over = comes_and_goes.over;
    // The render stops once nothing at all is heard for a while. Something else, such as a hiss on Master, can go on longer.
    let quiet = (f64::from(rate) * QUIET).ceil() as usize;
    let still_sounds = over > 0 && done - over < quiet && sound.still_sounding();
    // What's after the end isn't in it, so its notes aren't counted.
    let (mut pitches, mut starts) = (pitches, starts);
    if let (Some(at), Some(among)) = (ended, among) {
        let to = among.lines[at];
        for (_, notes) in &mut starts {
            notes.retain(|(at, _)| *at < to);
        }
        for (its, track) in pitches.iter_mut().zip(&among.all) {
            let notes = starts.iter().filter(|(of, _)| of == track);
            *its = notes
                .flat_map(|(_, notes)| notes.iter().map(|&(_, pitch)| pitch))
                .collect();
        }
    }
    Ok(Heard {
        ended: ended.map(|at| at + 1),
        numbers: meters.into_iter().map(Meter::finish).collect(),
        sides: sides.into_iter().map(SideMeter::finish).collect(),
        along: along.map_or(vec![], Along::finish),
        pitches,
        starts,
        note: note.map(NoteMeter::finish),
        pieces: gaps.filter(|_| one_track).map(PieceMeter::finish),
        swings: swings.map(SwingMeter::finish),
        clashes: clashes.map(|(_, meter)| meter.finish()),
        timing: timing
            .into_iter()
            .map(|(place, meter)| (place, meter.finish()))
            .collect(),
        last: Shape {
            loudest: seconds(comes_and_goes.loudest()),
            over: (over > 0).then(|| seconds(over)),
            still_sounds,
            all: seconds(done),
        },
        push: None,
        shown: sound.shown(),
        repeating: vec![],
        broken: match broken.is_empty() {
            true => vec![],
            false => named(sound.song(), broken),
        },
    })
}

/// What `measure` calls silent.
const SILENT: f32 = 0.001; // -60 dB

/// A steady tone reaches its peak again and again, never at quite the same height. The first that's this near it counts.
const NEARLY: f32 = 0.99;

#[derive(Default)]
struct ComesAndGoes {
    /// Every moment that was louder than all before it, and how loud.
    higher: Vec<(usize, f32)>,
    /// The first sample after the last one that's heard.
    over: usize,
}

impl ComesAndGoes {
    fn add(&mut self, from: usize, piece: &[[f32; 2]]) {
        for (at, sample) in (from..).zip(piece) {
            let loud = sample[0].abs().max(sample[1].abs());
            // A slow rise is higher all the time, so only what's clearly higher is kept.
            if loud > self.higher.last().map_or(0.0, |(_, most)| most * 1.001) {
                self.higher.push((at, loud));
            }
            if loud > SILENT {
                self.over = at + 1;
            }
        }
    }

    fn loudest(&self) -> usize {
        let most = self.higher.last().map_or(0.0, |(_, most)| *most);
        let mut near = self
            .higher
            .iter()
            .filter(|(_, loud)| *loud >= most * NEARLY);
        near.next().map_or(0, |(at, _)| *at)
    }
}

pub(super) struct Fade {
    long: usize,
    samples: usize,
    cut: Cut,
}

impl Fade {
    /// For a stretch of this many samples that's cut out before its end.
    pub(super) fn of_stretch(long: usize, samples: usize, cut_start: bool) -> Fade {
        let cut = Cut {
            start: cut_start,
            end: true,
        };
        Fade { long, samples, cut }
    }

    /// Whether any of these samples is faded.
    pub(super) fn reaches(&self, from: usize, many: usize) -> bool {
        let ends = from + many + self.long > self.samples;
        self.cut.start && from < self.long || self.cut.end && ends
    }

    pub(super) fn at(&self, at: usize) -> f32 {
        let start = if self.cut.start { at } else { self.long };
        let end = match self.cut.end {
            true => self.samples.saturating_sub(at + 1),
            false => self.long,
        };
        let near = start.min(end);
        (near as f32 / self.long as f32).min(1.0)
    }
}

/// How quickly it goes. This song on this Mac says best how long it takes: thirty tracks take far longer than three.
pub(crate) struct Pace {
    /// In seconds of sound.
    pub done: f64,
    pub all: f64,
    pub took: Duration,
    /// How many renders like this one there are to do.
    pub times: f64,
}

impl Pace {
    /// Whether to end at the bar line that's just ahead: all of it takes too long, or nearly so, and going on to the next
    /// line, `next` seconds in, would leave nothing to spare.
    fn ends_here(&self, next: f64, waited: Duration, most: Duration) -> bool {
        if self.took < TRIES {
            return false;
        }
        let (took, waited, most) = (
            self.took.as_secs_f64(),
            waited.as_secs_f64(),
            most.as_secs_f64(),
        );
        let until = |at: f64| waited + took * at / self.done * self.times;
        until(self.all) > most * SURE && until(next) > most * SPARE
    }

    pub fn is_in_time(&self, waited: Duration, most: Duration) -> Result<(), Stopped> {
        if self.took < TRIES || self.done >= self.all {
            return Ok(());
        }
        let (took, most) = (self.took.as_secs_f64(), most.as_secs_f64());
        let needs = took * self.all / self.done * self.times;
        if waited.as_secs_f64() + needs <= most {
            return Ok(());
        }
        // Even the first to ask has waited a moment. So it only blames the others if this would fit easily without them.
        let comfortable = most * SPARE;
        match needs > comfortable {
            true => Err(Stopped::TooLong(
                comfortable * self.done / took / self.times,
            )),
            false => Err(Stopped::Busy),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// The same sound in every place, in pieces of this size.
    struct Pretend {
        sound: Vec<[f32; 2]>,
        size: usize,
        done: usize,
        pieces: Vec<Vec<[f32; 2]>>,
    }

    impl Sound for Pretend {
        fn rate(&self) -> u32 {
            RATE
        }
        fn samples(&self) -> usize {
            self.sound.len()
        }
        fn still_sounding(&self) -> bool {
            true
        }
        fn broken(&mut self) -> Vec<Id> {
            vec![]
        }
        fn song(&self) -> &Records {
            unreachable!("nothing broke")
        }
        fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
            let end = (self.done + self.size).min(self.sound.len());
            let piece = &self.sound[self.done..end];
            self.pieces.fill(piece.to_vec());
            self.done = end;
            (!piece.is_empty()).then_some(&self.pieces)
        }
        fn pitches(&self) -> Vec<Vec<i64>> {
            vec![vec![36]]
        }
        fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)> {
            vec![]
        }
    }

    fn measured(sound: Vec<[f32; 2]>, size: usize, is_start: bool) -> Vec<Numbers> {
        let mut sound = Pretend {
            sound,
            size,
            done: 0,
            pieces: vec![vec![]; 2],
        };
        let most = Duration::from_secs(45);
        let cut = Cut {
            start: !is_start,
            end: true,
        };
        let heard = all(&mut sound, cut, None, None, Instant::now(), most, 1.0).unwrap();
        assert_eq!(heard.pitches, [[36]]);
        heard.numbers
    }

    const WHOLE: Cut = Cut {
        start: false,
        end: false,
    };

    /// How it comes and goes, and its peak.
    fn shape(sound: Vec<[f32; 2]>, size: usize) -> (Shape, f64) {
        let mut sound = Pretend {
            sound,
            size,
            done: 0,
            pieces: vec![vec![]; 2],
        };
        let heard = all(
            &mut sound,
            WHOLE,
            None,
            None,
            Instant::now(),
            Duration::from_secs(45),
            1.0,
        )
        .unwrap();
        (heard.last, heard.numbers[1].peak.unwrap_or(-1_000.0))
    }

    /// The render gives as many sounds as were asked for, and the final mix first.
    #[test]
    fn only_a_single_track_over_some_bars_falls_into_pieces() {
        let mut sound = tone(48_000);
        sound[20_000..30_000].fill([0.0; 2]);
        let (at, bpm) = (Ticks(0), 120.0);
        let (top, bottom, glides) = (4, 4, false);
        let map = TimeMap::new(
            &[time::SignatureChange { at, top, bottom }],
            &[time::TempoChange { at, bpm, glides }],
        )
        .unwrap();
        let heard = |sounds: usize, is_bars: bool| {
            let mut sound = Pretend {
                sound: sound.clone(),
                size: 512,
                done: 0,
                pieces: vec![vec![]; sounds],
            };
            let among = is_bars.then(|| Among {
                all: vec![],
                tracks: vec![],
                counts: Counts::Song(map.clone()),
                from: Ticks(0),
                to: Ticks(1),
                only: None,
                ends: vec![],
                lines: vec![],
            });
            let most = Duration::from_secs(45);
            let went = all(
                &mut sound,
                WHOLE,
                among.as_ref(),
                None,
                Instant::now(),
                most,
                1.0,
            );
            went.unwrap().pieces.map(|pieces| pieces.len())
        };
        assert_eq!(heard(2, true), Some(2));
        assert_eq!([heard(3, true), heard(1, true), heard(2, false)], [None; 3]);
    }

    /// A tone an octave and more up joins in after 0.6 s: the filter opened slowly.
    #[test]
    fn only_a_whole_note_has_a_pitch_and_says_when_its_brightest() {
        let mut sound = tone(48_000);
        for (at, sample) in sound.iter_mut().enumerate().skip(28_800) {
            let high = (at as f32 * 0.013 * 9.0).sin() * 0.5;
            *sample = sample.map(|x| x * 0.5 + high);
        }
        let heard = |held| {
            let mut sound = Pretend {
                sound: sound.clone(),
                size: 512,
                done: 0,
                pieces: vec![vec![]; 2],
            };
            all(
                &mut sound,
                WHOLE,
                None,
                held,
                Instant::now(),
                Duration::from_secs(45),
                1.0,
            )
            .unwrap()
        };
        let moves = heard(Some(1.0)).note.unwrap().brightness.unwrap();
        assert!((0.55..0.7).contains(&moves.top_at), "{moves:?}");
        assert!(moves.top > moves.start * 2.0, "{moves:?}");
        // Let go before that, it settles where it began.
        let moves = heard(Some(0.5)).note.unwrap().brightness.unwrap();
        assert!(moves.settled < moves.start * 1.1, "{moves:?}");
        assert_eq!(heard(None).note, None);
    }

    #[test]
    fn a_whole_note_says_when_its_loudest_and_when_its_over() {
        for size in [512, 37, 100_000] {
            // It rises for 10 ms, holds, and is gone after half a second.
            let mut sound = tone(48_000);
            for (at, sample) in sound.iter_mut().enumerate() {
                let loud = if at < 24_000 {
                    (at as f32 / 480.0).min(1.0)
                } else {
                    0.0009
                };
                *sample = [0.0, sample[1] * loud];
            }
            let (shape, _) = shape(sound, size);
            // About 99 Hz, so it's at its highest every 5 ms.
            assert!((0.009..0.016).contains(&shape.loudest), "{shape:?}");
            let over = shape.over.unwrap();
            assert!((0.498..=0.5).contains(&over), "{shape:?}");
            assert_eq!((shape.still_sounds, shape.all), (true, 1.0));
        }
        // Something else goes on, so it's still being listened to, but this one has been over for 3 seconds.
        let mut sound = tone(24_000);
        sound.resize(4 * 48_000, [0.0; 2]);
        let (long, _) = shape(sound, 512);
        assert_eq!((long.still_sounds, long.all), (false, 4.0));
        let (nothing, _) = shape(vec![[0.0005; 2]; 48_000], 512);
        assert_eq!((nothing.over, nothing.still_sounds), (None, false));
    }

    /// It creeps up by half a percent, which nobody hears.
    #[test]
    fn a_steady_tone_is_loudest_when_it_first_gets_there() {
        let mut sound = tone(48_000);
        for (at, sample) in sound.iter_mut().enumerate() {
            *sample = sample.map(|x| x * (1.0 + at as f32 / 48_000.0 * 0.005));
        }
        let (shape, _) = shape(sound, 512);
        assert!(shape.loudest < 0.011, "{shape:?}");
    }

    #[test]
    fn neither_end_of_a_whole_note_is_faded() {
        for at in [0, 47_999] {
            let mut sound = vec![[0.0; 2]; 48_000];
            sound[at] = [0.9; 2];
            let (shape, peak) = shape(sound, 512);
            assert_eq!(shape.loudest, at as f64 / 48_000.0);
            assert!(peak > -1.5, "{peak}");
        }
    }

    fn tone(samples: usize) -> Vec<[f32; 2]> {
        let at = |i: usize| (i as f32 * 0.013 + 1.5).sin() * 0.89;
        (0..samples).map(|i| [at(i); 2]).collect()
    }

    /// About 99 Hz at -1 dB, and it begins and ends near its highest.
    #[test]
    fn a_loud_tone_cut_out_of_a_song_reads_no_higher_than_it_is() {
        for size in [512, 48, 37, 100_000] {
            let [mix, track] = measured(tone(48_000), size, false)[..] else {
                panic!("both places are measured");
            };
            assert_eq!(mix, track);
            let peak = mix.peak.unwrap();
            assert!((-1.1..=-1.0).contains(&peak), "{peak} with {size}");
        }
        // Cut dead it reads higher: that's what the fade is for.
        let mut dead = Meter::new(RATE).unwrap();
        dead.add(&tone(48_000));
        assert!(dead.finish().peak.unwrap() > -0.9);
    }

    #[test]
    fn what_begins_with_the_song_keeps_its_first_hit() {
        let mut hit = vec![[0.0; 2]; 24_000];
        hit[..20].fill([0.9; 2]);
        let peak = |is_start| measured(hit.clone(), 512, is_start)[0].peak.unwrap();
        assert!(peak(true) > -2.0, "{}", peak(true));
        assert!(peak(false) < -6.0, "{}", peak(false));
    }

    /// Wherever it's cut from.
    #[test]
    fn the_end_is_always_faded() {
        for is_start in [true, false] {
            let mut hit = vec![[0.0; 2]; 24_000];
            hit[23_980..].fill([0.9; 2]);
            let peak = measured(hit, 512, is_start)[0].peak.unwrap();
            assert!(peak < -6.0, "{peak}");
        }
    }

    /// The tempo halves after the first bar, so the second stretch is twice as long. Then 0.3 s, and the rest silent.
    #[test]
    fn each_stretch_is_cut_at_its_sample_and_measured_by_itself() {
        let (top, bottom, glides) = (4, 4, false);
        let at = Ticks(0);
        let bar = |n: f64| Ticks::from_quarters(4.0 * n);
        let tempo = |at, bpm| time::TempoChange { at, bpm, glides };
        let map = TimeMap::new(
            &[time::SignatureChange { at, top, bottom }],
            &[tempo(at, 240.0), tempo(bar(1.0), 120.0)],
        )
        .unwrap();
        // Bar 1 is 1 s, bar 2 is 2 s, the short one 0.3 s (0.15 of a bar), and then 1 s of nothing.
        let ends = vec![bar(1.0), bar(2.0), bar(2.15), bar(2.65)];
        let mut sound = tone(206_400);
        sound[48_000..144_000]
            .iter_mut()
            .for_each(|x| *x = x.map(|x| x * 0.25));
        sound[158_400..].fill([0.0; 2]);
        for size in [512, 37, 1_000_000] {
            let mut played = Pretend {
                sound: sound.clone(),
                size,
                done: 0,
                pieces: vec![vec![]; 1],
            };
            let among = Among {
                all: vec![],
                tracks: vec![],
                counts: Counts::Song(map.clone()),
                from: Ticks(0),
                to: bar(2.65),
                only: None,
                ends: ends.clone(),
                lines: vec![],
            };
            let most = Duration::from_secs(45);
            let now = Instant::now();
            // Cut out of a longer song, so that the tone's first sample isn't a click.
            let cut = Cut {
                start: true,
                end: true,
            };
            let heard = all(&mut played, cut, Some(&among), None, now, most, 1.0).unwrap();
            let [loud, soft, short, nothing] = &heard.along[..] else {
                panic!("{:?}", heard.along);
            };
            // A quarter is 12 dB down. One sample of the loud bar in the soft one would show in its peak.
            let peaks = [loud, soft, short].map(|one| one.numbers.peak.unwrap());
            assert!((-1.1..=-1.0).contains(&peaks[0]), "{peaks:?}");
            assert!((-13.1..=-13.0).contains(&peaks[1]), "{peaks:?}");
            assert!((-1.1..=-1.0).contains(&peaks[2]), "{peaks:?}");
            let by = loud.numbers.loudness.unwrap() - soft.numbers.loudness.unwrap();
            assert!((11.9..12.2).contains(&by), "{by}");
            assert_eq!(
                [loud, soft, short, nothing].map(|one| one.is_short),
                [false, false, true, false]
            );
            assert!(nothing.numbers.silent);
        }
    }

    #[test]
    fn a_very_short_one_still_has_a_loudness() {
        for samples in [2_400, 19_199, 19_200] {
            assert!(measured(tone(samples), 512, false)[1].loudness.is_some());
        }
    }

    #[test]
    fn it_gives_up_as_soon_as_its_clear_it_wont_be_done_in_time() {
        let most = Duration::from_secs(45);
        let after = |waited, done, all, took| {
            let took = Duration::from_secs_f64(took);
            Pace {
                done,
                all,
                took,
                times: 1.0,
            }
            .is_in_time(Duration::from_secs_f64(waited), most)
        };
        // Ten times as quick as it's played.
        assert_eq!(after(0.0, 20.0, 400.0, 2.0), Ok(()));
        assert_eq!(after(0.0, 20.0, 500.0, 2.0), Err(Stopped::TooLong(360.0)));
        // It would fit, if others hadn't been first.
        assert_eq!(after(12.0, 20.0, 340.0, 2.0), Err(Stopped::Busy));
        assert_eq!(after(40.0, 20.0, 500.0, 2.0), Err(Stopped::TooLong(360.0)));
        // Nobody was first, and it turned out slower than it began: 44.95 s, after a tenth of a second.
        assert_eq!(after(0.1, 20.0, 449.5, 2.0), Err(Stopped::TooLong(360.0)));
        // The first moment says too little, and what's done is done.
        assert_eq!(after(0.0, 0.1, 500.0, 1.0), Ok(()));
        assert_eq!(after(40.0, 90.0, 90.0, 9.0), Ok(()));
    }

    #[test]
    fn if_the_time_was_up_before_it_began_nothing_is_rendered() {
        let mut sound = Pretend {
            sound: tone(100),
            size: 10,
            done: 0,
            pieces: vec![vec![]; 2],
        };
        let long_ago = Instant::now() - Duration::from_millis(5);
        let went = all(
            &mut sound,
            WHOLE,
            None,
            None,
            long_ago,
            Duration::from_millis(1),
            1.0,
        );
        assert_eq!(went.unwrap_err(), Stopped::Busy);
        assert_eq!(sound.done, 0);
    }
}
