//! How far up or down another sound goes to be as loud as the one whose place it takes: see [`Fits`]. Both are played where nobody
//! hears them, side by side on two threads that give way to the sound.
//!
//! What goes by loudness on the way out, such as a Compressor, is off for both at first: then one try says how far the new one has
//! to go. If there is any, it's listened to with everything on as well, and goes down for as long as it's louder there.
//!
//! In a row of swaps each goes by the sound that was there before the first: see [`rows`](super::rows).
use super::rows::{First, Rows, state};
use super::{NEAR, SILENT, TO_BE_SURE, by_itself};
use crate::open_song::OpenSong;
use crate::{RATE, Render, Rendering, Renders, What};
use measure::Meter;
use song::{Id, Kind, Part, Records, Step, Value};
use stage::levels::{self, Fits, Measuring, Tells, ToFit};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use time::Ticks;

/// How high the new one may get before its track's level, in dB, where the old one didn't get that far itself.
const HIGH: f64 = -6.0;
/// So much quieter than the old one is a sound that plays none of the track's notes, and so was measured on its own one: how those
/// two compare isn't as sure.
const ON_ITS_OWN: f64 = 1.0;
/// A limiter whose ceiling is so far off, in dB, holds nothing back.
const TO_SPARE: f64 = 0.5;
/// How often the new one is played at most with everything on, after the first time.
const TRIES: usize = 4;
/// Of each dB that a sound goes down, at least so much is heard at its end, or it's taken for that.
const LEAST_OF_EACH: f64 = 0.2;
/// As long as what's playing now is listened to, where it's some other place.
const FOUR_BARS: f64 = 16.0;
/// How many clips are looked at for one that plays anything.
const CLIPS: usize = 4;

impl OpenSong {
    /// Begins to measure by how much the new sound of this swap has to go up or down. It returns at once.
    pub(crate) fn fits(&mut self, of: ToFit, until: Instant) -> Measuring {
        #[cfg(test)]
        let until = self
            .times_to_compare
            .map_or(until, |[_, most]| Instant::now() + most);
        // Whenever `tells` goes without a word, it couldn't be measured.
        let (tells, measuring) = Measuring::new(until);
        if !tools::not_loaded(&*self, &of.old, &[of.track]).is_empty() {
            return measuring;
        }
        let (Ok(renders), Ok(beside)) = (self.renders(), self.works()) else {
            return measuring;
        };
        let playing = Arc::new(self.stage.playing_now(&of.old));
        let now = What::Now {
            playing,
            tracks: vec![of.track],
            only: vec![of.track],
        };
        let both = Both {
            render: self.to_hear_in(of.old.clone(), now),
            at: self.stage.now().song,
            of,
            beside,
            rows: self.rows.clone(),
            tells: Arc::new(tells),
        };
        renders.ask(move || {
            let by = both.by();
            both.tells
                .tell(by.map_or(Fits::Reckoned, |by| both.of.begins.with(by)));
        });
        measuring
    }
}

struct Both {
    of: ToFit,
    /// What the track plays now, with the old sound.
    render: Render,
    /// Where the song is.
    at: Ticks,
    /// For one of the two. This thread plays the other.
    beside: Renders,
    rows: Rows,
    tells: Arc<Tells>,
}

/// What came out.
#[derive(Clone, Copy)]
pub(super) struct Heard {
    /// In LUFS, at the end of the final mix.
    loud: f64,
    /// The highest sample there, in dB, and before the track's level.
    end: f64,
    high: f64,
}

/// One of the two songs, and what it plays.
struct Side {
    song: Records,
    what: What,
    /// It plays none of the track's notes, so it's given others.
    is_on_its_own: bool,
}

impl Both {
    /// Nothing if one of the two is silent or fails, or if it takes too long.
    fn by(&self) -> Option<f64> {
        let track = self.of.track;
        let was = alone(&self.of.old, track)?;
        let is = was.clone().with(self.of.steps.clone()).ok()?;
        let now = self.state(&self.of.old);
        let row = self.rows.goes_on(track, now);
        let (what, keys) = match &row {
            Some(first) => (first.what.clone(), first.keys.clone()),
            None => self.plays(&was)?,
        };
        let new = Side::new(is, track, &what, &keys)?;
        let without = |song: &Records, all: &[Id]| {
            let off = all.iter().map(|id| Step::set(*id, "on", false));
            song.clone().with(off.collect()).ok()
        };
        let holds = |all: &[Id], end: f64| -> bool { all.iter().any(|id| !self.is_idle(*id, end)) };
        let loose = levels::goes_by_loudness(&new.song, track);
        let quiet = without(&new.song, &loose)?;
        // The old one with everything on, if that's any different.
        let mut with_all = None;
        let (mut first, its) = match row {
            Some(first) => (first, self.hears(quiet, new.what.clone())?),
            None => {
                let old = Side::new(was, track, &what, &keys)?;
                let loose = levels::goes_by_loudness(&old.song, track);
                let its = self.beside(quiet, new.what.clone());
                let heard = self.hears(without(&old.song, &loose)?, old.what.clone())?;
                if holds(&loose, heard.end) {
                    with_all = Some(self.beside(old.song, old.what));
                }
                let first = First {
                    what,
                    keys,
                    is_on_its_own: old.is_on_its_own,
                    with_all: heard.loud,
                    heard,
                };
                (first, self.told(its)?)
            }
        };
        let less = match new.is_on_its_own && !first.is_on_its_own {
            true => ON_ITS_OWN,
            false => 0.0,
        };
        let by = (first.heard.loud - less - its.loud).min(first.heard.high.max(HIGH) - its.high);
        // No further than it's let go, or than its sources have room for.
        let by = self.of.begins.with(by).by();
        let (_, mut by) = levels::shifted(&new.song, track, by);

        if with_all.is_some()
            || holds(&loose, first.heard.end.max(its.end + by))
            || levels::goes_by_itself(&new.song, track)
        {
            // It's only ever to be quieter.
            let began = Instant::now();
            let loud = self.hears(at(&new.song, track, by)?, new.what.clone());
            let took = began.elapsed();
            if let Some(with_all) = with_all {
                first.with_all = self.told(with_all)?.loud;
            }
            // Where nothing is heard of it, its peaks may not open a Gate that the old one's did. Up it could be suddenly loud, so
            // it stays.
            match loud {
                Some(loud) => {
                    by -= self.lower(&new, by, first.with_all - less, (loud.loud, took))?
                }
                None if self.tells.goes_on() => {}
                None => return None,
            }
        }
        if self.of.begins.is_from_new() && self.tells.goes_on() {
            let song = self.of.old.clone().with(self.of.steps.clone()).ok()?;
            let (steps, _) = levels::shifted(&song, track, by);
            let after = self.state(&song.with(steps).ok()?);
            self.rows.keeps(track, [now, after], first);
        }
        Some(by)
    }

    /// By how many dB more the new one goes down from `by`, with everything on, until it's no louder than `old`. `first`: how loud it
    /// was there, and how long that took.
    fn lower(&self, new: &Side, by: f64, old: f64, first: (f64, Duration)) -> Option<f64> {
        let (loud, took) = first;
        let has_time = || Instant::now() + took * 2 < self.tells.until();
        goes_down(loud, old, has_time, |lower| {
            let song = at(&new.song, self.of.track, by - lower)?;
            match self.hears(song, new.what.clone()) {
                Some(heard) => Some(heard.loud),
                // It's too quiet to be measured.
                None => self.tells.goes_on().then_some(f64::NEG_INFINITY),
            }
        })
    }

    fn state(&self, song: &Records) -> u64 {
        let playing = match &self.render.what {
            What::Now { playing, .. } => Some(&playing.performed),
            _ => None,
        };
        state(song, self.of.track, playing)
    }

    /// What the track is played with, and which notes it plays there: what it plays next, or else one of its clips, or with no notes
    /// at all a middle C.
    fn plays(&self, was: &Records) -> Option<(What, Vec<u8>)> {
        let track = self.of.track;
        if !self.of.begins.is_from_new() {
            return Some((a_note(track, 60), vec![60]));
        }
        let mut all = vec![self.render.what.clone()];
        // In those there's nothing that a hand, a fade or a player has now.
        let performed = match &self.render.what {
            What::Now { playing, .. } => &playing.performed,
            _ => return None,
        };
        let is_had = |id: &Id| was.track_of(*id) == Some(track);
        if !performed.settings.keys().any(is_had) && !performed.players.contains_key(&track) {
            all.extend(clips(was, track, self.at));
        }
        all.into_iter().find_map(|what| {
            let render = self.render_of(was.clone(), what.clone());
            let notes = render.notes().ok()?;
            let keys: Vec<u8> = notes.first()?.iter().map(|note| note.key).collect();
            (!keys.is_empty()).then_some((what, keys))
        })
    }

    fn render_of(&self, song: Records, what: What) -> Render {
        Render {
            song,
            recordings: self.render.recordings.clone(),
            what,
            rate: RATE,
            before_levels: true,
        }
    }

    fn hears(&self, song: Records, what: What) -> Option<Heard> {
        listens(self.render_of(song, what), &self.tells)
    }

    /// The same on the other thread.
    fn beside(&self, song: Records, what: What) -> Receiver<Option<Heard>> {
        let (tell, told) = channel();
        let (render, tells) = (self.render_of(song, what), self.tells.clone());
        self.beside.ask(move || {
            let _ = tell.send(listens(render, &tells)); // the old one may have been silent
        });
        told
    }

    /// What came of that. It waits no longer than it's of any use: the other thread may be busy with a file, and whatever else is to
    /// be rendered waits for this one.
    fn told(&self, heard: Receiver<Option<Heard>>) -> Option<Heard> {
        let left = self.tells.until().saturating_duration_since(Instant::now());
        heard.recv_timeout(left).ok()?
    }

    /// Whether this is the limiter at the song's end, and nothing gets near its ceiling: `end` is the highest that comes there.
    fn is_idle(&self, effect: Id, end: f64) -> bool {
        let song = &self.of.old;
        let Some((limiter, push)) = song.final_mix_louder().filter(|(id, _)| *id == effect) else {
            return false;
        };
        let moves = [Kind::Curve, Kind::Player].into_iter();
        let is_moved = moves
            .flat_map(|kind| song.naming_of(limiter, kind))
            .next()
            .is_some()
            || song.naming_of(limiter, Kind::Cable).any(|cable| {
                let into = song.value(cable, "into");
                let into = into.as_ref().and_then(|into| into.text()).unwrap_or("");
                [push, "ceiling"].contains(&into)
            })
            || matches!(&self.render.what, What::Now { playing, .. }
                if playing.performed.settings.contains_key(&limiter));
        let set = |setting: &str| song.value(limiter, &format!("set.{setting}"))?.number();
        let (Some(push), Some(ceiling)) = (set(push), set("ceiling")) else {
            return false;
        };
        !is_moved && end + push <= ceiling - TO_SPARE
    }
}

impl Side {
    /// `keys`: the notes that the track plays. If this sound plays none of them, as a drum that only has its own, they all go to
    /// the nearest one that it has.
    fn new(song: Records, track: Id, what: &What, keys: &[u8]) -> Option<Side> {
        let plays = ranges(&song, track);
        let takes = |key: f64| {
            let mut all = plays.iter();
            all.any(|(lowest, highest)| (*lowest..=*highest).contains(&key))
        };
        // Outside a box it plays no notes, and sounds all the time.
        if plays.is_empty() && plays_by_itself(&song, track)
            || keys.iter().any(|key| takes(f64::from(*key)))
        {
            return Some(Side {
                song,
                what: what.clone(),
                is_on_its_own: false,
            });
        }
        let (lowest, highest) = plays.into_iter().next()?;
        let own = |pitch: f64| pitch.max(lowest).min(highest) as i64;
        if let What::Note { pitch, .. } = what {
            return Some(Side {
                song,
                what: a_note(track, own(*pitch as f64)),
                is_on_its_own: true,
            });
        }
        let clips = song.naming_of(track, Kind::Clip);
        let notes = clips.flat_map(|clip| song.naming_of(clip, Kind::Note));
        let steps = notes.filter_map(|note| {
            let pitch = number(&song.value(note, "pitch")?)?;
            Some(Step::set(note, "pitch", own(pitch)))
        });
        let steps = steps.collect();
        Some(Side {
            song: song.with(steps).ok()?,
            what: what.clone(),
            is_on_its_own: true,
        })
    }
}

/// By how many dB a sound that's `loud` goes down to be no louder than `old`. What comes after it can make less of each dB, as a
/// Compressor does, but it's the same for both: so it's near. `hears` says how loud it is then. Nothing if that fails.
fn goes_down(
    loud: f64,
    old: f64,
    has_time: impl Fn() -> bool,
    hears: impl Fn(f64) -> Option<f64>,
) -> Option<f64> {
    if loud <= old + NEAR {
        return Some(0.0);
    }
    let tenths = |by: f64| (by * 10.0 - 1e-6).ceil() / 10.0;
    // The furthest down that's still too loud, with how loud it is, and the least far down that isn't.
    let (mut least, mut fine) = ((0.0, loud), None);
    let mut by = tenths(loud - old);
    for _ in 0..TRIES {
        if !has_time() {
            break;
        }
        let heard = hears(by)?;
        if heard <= old + NEAR {
            fine = Some(by);
            if heard >= old - 2.0 * NEAR {
                break;
            }
        } else {
            let each = ((least.1 - heard) / (by - least.0)).clamp(LEAST_OF_EACH, 1.0);
            least = (by, heard);
            by += (heard - old) / each;
        }
        if let Some(fine) = fine {
            by = (least.0 + fine) / 2.0;
        }
        by = tenths(by);
    }
    // Nobody could try that, so it's rather too quiet.
    Some(fine.unwrap_or(by + TO_BE_SURE))
}

#[test]
fn it_goes_down_until_its_no_louder_however_much_holds_it() {
    let from = |loud: f64, each: f64, tries: usize| {
        let left = std::cell::Cell::new(tries);
        let has_time = || left.replace(left.get().saturating_sub(1)) > 0;
        let hears = |by: f64| loud - by * each;
        let by = goes_down(loud, -20.0, has_time, |by| Some(hears(by))).unwrap();
        (by, hears(by))
    };
    assert_eq!(from(-19.0, 1.0, 9), (0.0, -19.0));
    for each in [1.0, 0.5, 0.2, 0.1] {
        for loud in [-18.5, -14.0, -5.0] {
            let (by, is) = from(loud, each, 9);
            assert!(is <= -19.0, "{loud}, {each}: {by} dB down, {is}");
            assert!(is >= -26.0, "{loud}, {each}: {by} dB down, {is}");
        }
    }
    // Without time for even one try it's quieter than it would be at best.
    assert_eq!(from(-14.0, 1.0, 0), (9.0, -23.0));
    // It's not heard at all from some place on, as behind a Gate.
    let gate = |by: f64| Some(if by > 4.0 { f64::NEG_INFINITY } else { -14.0 });
    assert!(goes_down(-14.0, -20.0, || true, gate).unwrap() > 4.0);
    assert_eq!(goes_down(-14.0, -20.0, || true, |_| None), None);
}

/// The song with this track's sources so many dB up.
fn at(song: &Records, track: Id, by: f64) -> Option<Records> {
    let (steps, _) = levels::shifted(song, track, by);
    song.clone().with(steps).ok()
}

/// The song as [`by_itself`], and the track isn't muted.
fn alone(song: &Records, track: Id) -> Option<Records> {
    let song = by_itself(song, track)?;
    let mute = song.own_node(track, Part::Mute)?;
    song.with(vec![Step::set(mute, "set.mute", false)]).ok()
}

/// A pitch is a whole number in one place and not in another.
fn number(value: &Value) -> Option<f64> {
    value.number().or(value.whole().map(|whole| whole as f64))
}

/// Whether there's a sound on the track that can be heard and is in no box.
fn plays_by_itself(song: &Records, track: Id) -> bool {
    let mut all = song::heard_sources(song, track).into_iter();
    all.any(|source| song.get(source).and_then(|it| it.owner()) == Some(track))
}

/// From which note to which each box plays that has a sound that can be heard.
fn ranges(song: &Records, track: Id) -> Vec<(f64, f64)> {
    let boxes = song::heard_sources(song, track).into_iter();
    let boxes = boxes.filter_map(|source| song.get(source)?.owner());
    let mut boxes: Vec<Id> = boxes.filter(|on| on.kind() == Kind::Node).collect();
    boxes.dedup();
    let end = |id: Id, field: &str, start: f64| {
        let set = song.value(id, field);
        set.as_ref().and_then(number).unwrap_or(start)
    };
    let range = |id: Id| (end(id, "set.lowest", 0.0), end(id, "set.highest", 127.0));
    let all = boxes.into_iter().map(range);
    all.filter(|(lowest, highest)| lowest <= highest).collect()
}

fn a_note(track: Id, pitch: i64) -> What {
    What::Note {
        track,
        pitch,
        velocity: 100,
        long: Ticks::from_quarters(2.0),
    }
}

/// Where the track's clips begin: those on the timeline from `at` on first, then the ones before it, and then those in the grid.
fn clips(song: &Records, track: Id, at: Ticks) -> Vec<What> {
    let all = song.naming_of(track, Kind::Clip);
    let has_notes = |clip: &Id| song.naming_of(*clip, Kind::Note).next().is_some();
    let all: Vec<Id> = all.filter(has_notes).collect();
    let is_in_grid = |clip: &&Id| song.value(**clip, "row").is_some();
    let bars = |from: Ticks, launched: Vec<Id>| What::Bars {
        from,
        to: Ticks(from.0 + Ticks::from_quarters(FOUR_BARS).0),
        tracks: vec![track],
        only_these: true,
        launched,
        given: None,
    };
    let placed = all.iter().filter(|clip| !is_in_grid(clip));
    let mut placed: Vec<Ticks> = placed
        .filter_map(|clip| song.value(*clip, "at")?.time())
        .collect();
    placed.sort_unstable_by_key(|from| (*from < at, *from));
    let placed = placed.into_iter().map(|from| bars(from, vec![]));
    let in_grid = all.iter().filter(is_in_grid);
    let in_grid = in_grid.map(|clip| bars(Ticks(0), vec![*clip]));
    placed.chain(in_grid).take(CLIPS).collect()
}

/// Plays all of it. Nothing if it's too quiet to be measured, something in it fails, or nobody wants it any more.
fn listens(render: Render, tells: &Tells) -> Option<Heard> {
    let mut rendering: Rendering = render.begin().ok()?;
    let mut meter = Meter::new(RATE).ok()?;
    let mut high: f32 = 0.0;
    loop {
        if !tells.goes_on() {
            return None;
        }
        let Some(pieces) = rendering.next() else {
            break;
        };
        meter.add(&pieces[0]);
        let all = pieces.get(1)?.as_flattened().iter();
        high = all.fold(high, |high, sample| high.max(sample.abs()));
    }
    if !rendering.off().is_empty() {
        return None;
    }
    let numbers = meter.finish();
    Some(Heard {
        loud: numbers.loudness.filter(|loud| *loud > SILENT)?,
        end: numbers.peak?,
        high: 20.0 * f64::from(high).log10(),
    })
}
