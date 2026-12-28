//! How far a saved rack has to be turned down to be no louder than the sound whose place it takes. Nobody can tell that from their
//! settings, so both are played where nobody hears them: that track alone, with all that comes after it.
use super::OpenSong;
use crate::{RATE, Render, Renders, What};
use link::{BroughtRack, Cant, Instead, Not, NotAdded, NotTaken};
use song::saving::SavedRack;
use song::{Id, Kind, Records, Step};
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
/// How long all of it takes at most, once it's its turn. After that the quietest that was tried counts.
const MOST: Duration = Duration::from_secs(2);
/// How far sources can go down under a limiter and nothing is quieter: 24 dB of push and a ceiling at -24 dB.
const MOST_LOST: f64 = 48.0;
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
    /// [`MOST`], but for tests.
    most: Duration,
}

impl OpenSong {
    /// An error is why it can't be put there.
    pub(crate) fn to_compare(
        &mut self,
        number: u64,
        rack: &Arc<SavedRack>,
        track: Id,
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
            let (new, _) = link::add_saved(&mut draft, &one, Some(track))?;
            let all = stage::in_a_rack(draft.records(), new);
            Ok((all, draft.done().0))
        });
        let (all, steps) = made.map_err(|no: NotAdded| {
            let (wrong, fix) = match no {
                NotAdded::Song(no) => (no.wrong, no.fix),
                NotAdded::Here(Not { wrong, fix, .. }) => (wrong, fix.into()),
            };
            NotTaken::new(Cant::Failed, wrong, fix)
        })?;
        let not_done = |why| NotTaken::new(Cant::Failed, why, "Try again");
        let renders = self.renders().map_err(not_done)?;
        let song = self.stage.song().records().clone();
        let is_whole = tools::not_loaded(&*self, &song, &[track]).is_empty();
        let what = What::Now {
            playing: Arc::new(self.stage.playing_now(&song)),
            tracks: vec![],
            only: vec![track],
        };
        Ok(ToCompare {
            track,
            old: is_whole.then(|| self.to_hear_in(song, what)),
            steps,
            all,
            renders,
            most: MOST,
        })
    }
}

impl ToCompare {
    /// Waits for it. `new`: the rack's recordings.
    pub fn compares(mut self, new: &[Imported], is_wanted: &dyn Fn() -> bool) -> Instead {
        let track = self.track;
        let renders = self.renders.clone();
        let Some(mut old) = self.old.take() else {
            return Instead { track, lower: None };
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
                Err(_) => break None,
            }
        };
        drop(wanted);
        Instead { track, lower }
    }

    /// Nothing if the old one, or the new one, can't be measured.
    fn lower(&self, old: &Render, wanted: &Weak<AtomicBool>) -> Option<f64> {
        let until = Instant::now() + self.most;
        let goes_on = |_| wanted.strong_count() > 0 && Instant::now() < until;
        let was = without_the_others(&old.song, self.track)?;
        let new = was.clone().with(self.steps.clone()).ok()?;
        let note = What::Note {
            track: self.track,
            pitch: 60,
            velocity: 100,
            long: Ticks::from_quarters(2.0),
        };
        let room = stage::levels::room_of_ceiling(&new, &self.all);
        [old.what.clone(), note].into_iter().find_map(|what| {
            let render = Render {
                song: was.clone(),
                recordings: old.recordings.clone(),
                what,
                rate: RATE,
            };
            let loud = |song: Records| {
                let (loud, off) = render.loudness_of(song, &goes_on).ok()??;
                loud.filter(|_| off.is_empty())
            };
            finds(loud(was.clone())?, room, |by| {
                let steps = stage::levels::turned_down(&new, &self.all, by);
                loud(new.clone().with(steps).ok()?)
            })
        })
    }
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

/// By how many dB the new one goes down, in whole tenths, for it to be as loud as `old`. `new` says how loud it is then, and `room` how
/// far down a limiter's ceiling can go, if it has one that hides what its sources do.
fn finds(old: f64, room: Option<f64>, mut new: impl FnMut(f64) -> Option<f64>) -> Option<f64> {
    let first = new(0.0)?;
    if first <= old + NEAR {
        return Some(0.0);
    }
    // The furthest down that's still too loud, with how loud it is, and the least far down that isn't.
    let (mut loud, mut fine) = ((0.0, first), None);
    let mut by: f64 = first - old;
    for _ in 1..RENDERS {
        by = (by * 10.0 - 1e-6).ceil() / 10.0;
        let Some(heard) = new(by) else {
            // Too quiet to be measured, unless it was stopped.
            by = (loud.0 + by) / 2.0;
            continue;
        };
        if heard <= old + NEAR {
            fine = Some(by);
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
        by = match fine {
            Some(fine) => (by + fine) / 2.0,
            None if is_held => by + (heard - old) + (MOST_LOST - lost).max(0.0),
            None => by + (heard - old) / slope,
        };
    }
    Some(fine.unwrap_or(loud.0))
}

#[cfg(test)]
mod tests;
