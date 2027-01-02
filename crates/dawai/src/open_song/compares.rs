//! How far a saved rack has to be turned down to be no louder than the sound whose place it takes, and how much the effects in an
//! old sound's Notes boxes took away, for any other new sound: see [`taken`]. Nobody can tell that of a rack from the
//! settings, so both are played where nobody hears them: that track alone, with all that comes after it. What other tracks send into
//! it is left out of both: nothing that's done to the new one makes that any quieter.
use super::OpenSong;
use crate::{RATE, Render, Renders, What};
use link::{BroughtRack, Cant, Instead, Not, NotAdded, NotTaken};
use song::saving::SavedRack;
use song::{Id, Kind, Records, Step};
use stage::levels::{self, Measuring, Tells};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use time::Ticks;
use tools::Imported;

/// So much louder, in LU, is near enough.
const NEAR: f64 = 1.0;
/// How often the new one is played at most.
const RENDERS: usize = 4;
/// After so long, from when it's its turn, no more of those begin, unless it's only the second. And after so long nothing comes in.
const TIMES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(10)];
/// How much further it goes down where nothing was quiet enough and nobody could try on.
const TO_BE_SURE: f64 = 3.0;
/// How far sources can go down under a limiter and nothing is quieter: 24 dB of push and a ceiling at -24 dB.
const MOST_LOST: f64 = 48.0;
/// What's quieter than this, in LUFS, isn't measured.
const SILENT: f64 = -70.0;
/// How often it looks whether the window still wants it.
const LOOKS: Duration = Duration::from_millis(50);

/// What it takes from the song for that. The rest is done on the thread for renders, which gives way to the sound.
pub(crate) struct ToCompare {
    track: Id,
    /// With the old sound. Nothing if some of that isn't loaded, and so isn't as loud as it will be.
    old: Option<Render>,
    /// What puts the new one there, and the devices in it then.
    steps: Vec<Step>,
    all: Vec<Id>,
    renders: Renders,
    /// [`TIMES`], but for tests.
    times: [Duration; 2],
}

/// Why it can't be told how loud something is: what's wrong, and what to do.
type Unknown = (&'static str, &'static str);
const TOO_LONG: Unknown = (
    "It took too long to compare how loud this rack is",
    "Try again",
);
const FAILS: Unknown = (
    "A device in this rack failed, so nobody can tell how loud it is",
    "Add it to a new track",
);

impl OpenSong {
    /// `before` is done to the song first: the steps of an edit that this one follows. An error is why it can't be put there.
    pub(crate) fn to_compare(
        &mut self,
        number: u64,
        rack: &Arc<SavedRack>,
        track: Id,
        before: &[Step],
    ) -> Result<ToCompare, NotTaken> {
        let one = BroughtRack {
            number,
            rack: rack.clone(),
            instead: Some(Instead {
                track,
                lower: Some(0.0),
            }),
        };
        let made = self.make_steps(|song| {
            let mut draft = song.draft();
            for step in before {
                draft.step(step.clone()).map_err(NotAdded::Song)?;
            }
            let (song, done) = (draft.records().clone(), draft.steps().len());
            let (new, _) = link::add_saved(&mut draft, &one, Some(track))?;
            let all = stage::in_a_rack(draft.records(), new);
            Ok((song, all, draft.steps()[done..].to_vec()))
        });
        let (song, all, steps) = made.map_err(|no: NotAdded| {
            let (wrong, fix) = match no {
                NotAdded::Song(no) => (no.wrong, no.fix),
                NotAdded::Here(Not { wrong, fix, .. }) => (wrong, fix.into()),
            };
            NotTaken::new(Cant::Failed, wrong, fix)
        })?;
        let not_done = |why| NotTaken::new(Cant::Failed, why, "Try again");
        let renders = self.renders().map_err(not_done)?;
        let is_whole = tools::not_loaded(&*self, &song, &[track]).is_empty();
        let what = What::Now {
            playing: Arc::new(self.stage.playing_now(&song)),
            tracks: vec![],
            only: vec![track],
        };
        let times = TIMES;
        #[cfg(test)]
        let times = self.times_to_compare.unwrap_or(times);
        Ok(ToCompare {
            track,
            old: is_whole.then(|| self.to_hear_in(song, what)),
            steps,
            all,
            renders,
            times,
        })
    }

    /// Measures by how much what sounds on this track is quieter for the effects in its Notes boxes that don't tell it themselves,
    /// for what comes in its place. `before` is done to the song first, as in [`to_compare`](Self::to_compare). Nothing if there
    /// are no such effects, and then nothing is played.
    pub(crate) fn measures_old(
        &mut self,
        track: Id,
        before: &[Step],
        until: Instant,
    ) -> Option<Measuring> {
        let song = self.make_steps(|song| {
            let mut draft = song.draft();
            let mut steps = before.iter();
            let goes = steps.all(|step| draft.step(step.clone()).is_ok());
            goes.then(|| draft.records().clone())
        })?;
        let of = levels::untold(&song, track);
        if of.is_empty() {
            return None;
        }
        #[cfg(test)]
        let until = self
            .times_to_compare
            .map_or(until, |[_, most]| Instant::now() + most);
        // Whenever `tells` goes without a word, it couldn't be measured.
        let (tells, measuring) = Measuring::new(of.clone(), until);
        if tools::not_loaded(&*self, &song, &[track]).is_empty()
            && let Ok(renders) = self.renders()
        {
            let what = What::Now {
                playing: Arc::new(self.stage.playing_now(&song)),
                tracks: vec![],
                only: vec![track],
            };
            let render = self.to_hear_in(song, what);
            renders.ask(move || {
                let taken = taken(&render, track, &of, &tells);
                tells.tell(taken);
            });
        }
        Some(measuring)
    }
}

/// By how many dB this track is quieter with the effects `of`, alone and with what it plays next, or else with middle C. Nothing if
/// that's silent too, fails or takes too long. What [reacts to loudness](levels::reacts_to_loudness) on the way out is off for both:
/// a Compressor would hold back only the louder one, and so hide some of it.
fn taken(render: &Render, track: Id, of: &[Id], tells: &Tells) -> Option<f64> {
    let switched_off = |song: Records, all: &[Id]| {
        let off = all.iter().map(|id| Step::set(*id, "on", false));
        song.with(off.collect()).ok()
    };
    let with = by_itself(&render.song, track)?;
    let reacts = levels::reacts_to_loudness(&with);
    let with = switched_off(with, &reacts)?;
    let without = switched_off(with.clone(), of)?;
    for what in [render.what.clone(), middle_c(track)] {
        let render = Render {
            song: with.clone(),
            recordings: render.recordings.clone(),
            what,
            rate: RATE,
        };
        let loud = |song: &Records| loudness(&render, song.clone(), &|_| tells.goes_on()).ok();
        let Some(with) = loud(&with)? else { continue };
        let Some(without) = loud(&without)? else {
            continue;
        };
        return Some(without - with);
    }
    None
}

fn middle_c(track: Id) -> What {
    What::Note {
        track,
        pitch: 60,
        velocity: 100,
        long: Ticks::from_quarters(2.0),
    }
}

/// How loud that is in this song, or nothing if it's silent.
fn loudness(
    render: &Render,
    song: Records,
    goes_on: &dyn Fn(f64) -> bool,
) -> Result<Option<f64>, Unknown> {
    let measured = render.loudness_of(song, goes_on).map_err(|_| FAILS)?;
    let (loud, off) = measured.ok_or(TOO_LONG)?;
    off.is_empty().then_some(loud).ok_or(FAILS)
}

impl ToCompare {
    /// Waits for it. `new`: the rack's recordings. An error is why nothing can come in.
    pub fn compares(
        mut self,
        new: &[Imported],
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<Instead, NotTaken> {
        let track = self.track;
        let renders = self.renders.clone();
        let Some(mut old) = self.old.take() else {
            return Ok(Instead { track, lower: None });
        };
        for one in new {
            let (file, its) = (&one.new.file, &one.new.recording);
            old.recordings.add(file, its.rate, its.sound.clone());
        }
        let wanted = Arc::new(AtomicBool::new(true));
        let ((tells, told), looks) = (channel(), Arc::downgrade(&wanted));
        renders.ask(move || {
            // Nobody may be waiting any more.
            let _ = tells.send(self.lower(&old, &looks));
        });
        let lower = loop {
            match told.recv_timeout(LOOKS) {
                Ok(lower) => break lower,
                Err(RecvTimeoutError::Timeout) if is_wanted() => {}
                // Without this it stops within a moment.
                Err(RecvTimeoutError::Timeout) => break Ok(None),
                Err(RecvTimeoutError::Disconnected) => break Err(FAILS),
            }
        };
        drop(wanted);
        let lower = lower.map_err(|(wrong, fix)| NotTaken::new(Cant::Failed, wrong, fix))?;
        Ok(Instead { track, lower })
    }

    /// Nothing if the old one, or the new one, is silent.
    fn lower(&self, old: &Render, wanted: &Weak<AtomicBool>) -> Result<Option<f64>, Unknown> {
        let [begins, until] = self.times.map(|time| Instant::now() + time);
        let goes_on = |_| wanted.strong_count() > 0 && Instant::now() < until;
        let was = by_itself(&old.song, self.track).ok_or(FAILS)?;
        let new = was.clone().with(self.steps.clone());
        let new = new.map_err(|_| FAILS)?;
        let room = stage::levels::room(&new, &self.all);
        for what in [old.what.clone(), middle_c(self.track)] {
            let render = Render {
                song: was.clone(),
                recordings: old.recordings.clone(),
                what,
                rate: RATE,
            };
            let loud = |song: Records| loudness(&render, song, &goes_on);
            // What fails in the old one goes with it.
            let was = match loud(was.clone()) {
                Err(FAILS) | Ok(None) => continue,
                was => was?,
            };
            let Some(was) = was else { continue };
            let found = finds(
                was,
                room,
                || Instant::now() < begins,
                |by| {
                    let steps = stage::levels::turned_down(&new, &self.all, by);
                    loud(new.clone().with(steps).map_err(|_| FAILS)?)
                },
            )?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }
}

/// The song as [`without_the_others`], and without the sound that others send into this track. What they trigger there stays.
fn by_itself(song: &Records, track: Id) -> Option<Records> {
    let cables = translator::sound_into(song, track).into_iter();
    let song = song.clone().with(cables.map(Step::Remove).collect()).ok()?;
    without_the_others(&song, track)
}

/// The song with everything off on the tracks that make no difference to how this one sounds. Playing them takes most of the time.
fn without_the_others(song: &Records, track: Id) -> Option<Records> {
    let mut steps = vec![];
    for other in translator::idle_but(song, &[track]) {
        let all = song.naming_of(other, Kind::Node);
        let all = all.filter(|id| {
            let node = song.get(*id);
            node.is_some_and(|node| node.owner() == Some(other) && node.get("own").is_none())
        });
        steps.extend(all.map(|id| Step::set(id, "on", false)));
    }
    song.clone().with(steps).ok()
}

/// By how many dB the new one goes down, in whole tenths, for it to be as loud as `old`. `new` says how loud it is then, or nothing
/// if it's too quiet to be measured. `room` is how far down the level or the ceiling at its end can go: after that its sources do.
/// Nothing if it's silent as it is.
fn finds(
    old: f64,
    room: Option<f64>,
    has_time: impl Fn() -> bool,
    mut new: impl FnMut(f64) -> Result<Option<f64>, Unknown>,
) -> Result<Option<f64>, Unknown> {
    let Some(first) = new(0.0)? else {
        return Ok(None);
    };
    if first <= old + NEAR {
        return Ok(Some(0.0));
    }
    let tenths = |by: f64| (by * 10.0 - 1e-6).ceil() / 10.0;
    // The furthest down that's still too loud, with how loud it is, and the least far down that isn't, or that nobody can measure.
    let (mut loud, mut fine, mut silent) = ((0.0, first), None, None);
    let mut by: f64 = first - old;
    for tried in 1..RENDERS {
        if tried > 1 && !has_time() {
            break;
        }
        by = tenths(by);
        let measured = new(by)?;
        let heard = measured.unwrap_or(SILENT);
        if measured.is_none() || heard <= old + NEAR {
            match measured {
                Some(_) => fine = Some(by),
                None => silent = Some(by),
            }
            if heard >= old - NEAR {
                break;
            }
            // Down there little holds it back any more, and where something does it only gets louder by less.
            by = match by - (old - heard) {
                less if less > loud.0 => less,
                _ => (loud.0 + by) / 2.0,
            };
            continue;
        }
        // What it went down by without being quieter, and how much each of the last dB did.
        let lost = by - (first - heard);
        let slope = (loud.1 - heard) / (by - loud.0);
        let is_held =
            slope < 0.5 || lost > 0.4 * by || (lost > 0.5 && room.is_some_and(|room| by > room));
        loud = (by, heard);
        by = match fine.or(silent) {
            Some(fine) => (by + fine) / 2.0,
            None if is_held => {
                let left = heard - old;
                by + (left / slope.max(0.5)).max(left + MOST_LOST - lost)
            }
            None => by + (heard - old) / slope,
        };
    }
    let guess = || {
        let by = by + TO_BE_SURE;
        // Nobody knows yet what's hidden down there.
        let is_new = room.is_some_and(|room| by > room && loud.0 <= room);
        tenths(if is_new { by + MOST_LOST } else { by })
    };
    Ok(Some(fine.or(silent).unwrap_or_else(guess)))
}

#[cfg(test)]
mod tests;
