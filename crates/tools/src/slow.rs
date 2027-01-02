//! Slow work in the middle of a tool that changes the song, such as finding the hits in a recording.
//!
//! The tool runs on the song's thread until it needs something that takes a while. Then it leaves everything as it was, and
//! says what it waits for. That's worked out where the program has room for it, and the call waits on its own thread, so
//! music and everyone's edits go on. Then the tool runs again from the start, with what was found. Whichever run needs
//! nothing more is the one that changes the song, so everything is checked afresh.
use crate::again::Leaves;
use crate::edit::{Found, not_done};
use crate::{Call, Listens, Refusal, Sound, ToHear};
use stage::levels::{Fits, Measuring};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// The longest a call takes, so that its reply is there within the 50 seconds an agent waits.
pub(crate) const MOST: Duration = Duration::from_secs(49);
/// How often it looks whether there's still someone to do it for.
const LOOKS: Duration = Duration::from_millis(250);

/// Where a tool is after a run.
pub(crate) enum Turn {
    Done(String),
    Waits(Waits),
    /// An edit with a `try` that's refused only for some of its steps.
    Leaves(Refusal, Leaves),
}

type IsFound = Box<dyn FnOnce(Fits) -> Found + Send>;

/// What a tool waits for.
pub(crate) struct Waits {
    told: Receiver<Result<Found, Refusal>>,
    /// What was found before.
    found: Vec<Found>,
    /// Or how loud a new sound has to be. It has a time of its own, and nothing is refused for it.
    measures: Option<(Measuring, IsFound)>,
    /// What to say if it takes too long.
    busy: Refusal,
    /// Once this is gone, nobody wants it any more.
    _wanted: Arc<()>,
}

/// Has something worked out, after what was asked for before. It isn't begun if nobody waits for it by then, and it can ask
/// all along whether anybody still does.
pub(crate) fn work(
    call: &mut Call,
    found: Vec<Found>,
    busy: Refusal,
    work: impl FnOnce(&dyn Fn() -> bool) -> Result<Found, Refusal> + Send + 'static,
) -> Result<Waits, Refusal> {
    let (job, waits) = job(found, busy, work);
    call.dawai.works(job).map_err(cant_begin)?;
    Ok(waits)
}

/// The same for what reads a person's own files. That can wait for the person, and then only other files wait with it.
pub(crate) fn read_files(
    call: &mut Call,
    found: Vec<Found>,
    busy: Refusal,
    work: impl FnOnce(&dyn Fn() -> bool) -> Result<Found, Refusal> + Send + 'static,
) -> Result<Waits, Refusal> {
    let (job, waits) = job(found, busy, work);
    call.dawai.reads_files(job).map_err(cant_begin)?;
    Ok(waits)
}

fn job(
    found: Vec<Found>,
    busy: Refusal,
    work: impl FnOnce(&dyn Fn() -> bool) -> Result<Found, Refusal> + Send + 'static,
) -> (Box<dyn FnOnce() + Send>, Waits) {
    let (tell, waits) = waits(found, busy);
    let is_wanted = Arc::downgrade(&waits._wanted);
    let job = move || {
        let is_wanted = || is_wanted.strong_count() > 0;
        if is_wanted() {
            let _ = tell.send(work(&is_wanted)); // whoever asked can be gone
        }
    };
    (Box::new(job), waits)
}

/// The same with some of the song, rendered. It can ask all along whether anybody still waits for it.
pub(crate) fn render(
    call: &mut Call,
    found: Vec<Found>,
    busy: Refusal,
    what: ToHear,
    work: impl FnOnce(Result<&mut dyn Sound, String>, &dyn Fn() -> bool) -> Result<Found, Refusal>
    + Send
    + 'static,
) -> Result<Waits, Refusal> {
    let (tell, waits) = waits(found, busy);
    let is_wanted = Arc::downgrade(&waits._wanted);
    let listens: Listens = Box::new(move |sound| {
        let is_wanted = || is_wanted.strong_count() > 0;
        if is_wanted() {
            // If whoever asked is gone, what was made goes with this.
            let _ = tell.send(work(sound, &is_wanted));
        }
    });
    // With every edit in it, also those that are still waiting to land.
    let song = call.dawai.stage().song().records().clone();
    let asked = call.dawai.render(song, what, listens);
    asked.map_err(cant_begin)?;
    Ok(waits)
}

/// The same with loops of a player.
pub(crate) fn try_players(
    call: &mut Call,
    found: Vec<Found>,
    busy: Refusal,
    loops: Vec<stage::ToRun>,
    work: impl FnOnce(Vec<Result<stage::Gave, stage::Stopped>>) -> Result<Found, Refusal>
    + Send
    + 'static,
) -> Result<Waits, Refusal> {
    let (tell, waits) = waits(found, busy);
    let told = Box::new(move |went| {
        let _ = tell.send(work(went)); // whoever asked can be gone
    });
    call.dawai.tries_players(loops, told).map_err(cant_begin)?;
    Ok(waits)
}

/// The same with how loud a new sound has to be, which is being measured already. `is_found` makes of it what's found.
pub(crate) fn measures(
    found: Vec<Found>,
    measuring: Measuring,
    is_found: impl FnOnce(Fits) -> Found + Send + 'static,
) -> Waits {
    let (_, waits) = waits(found, Refusal::new("dawai was busy", "Try again"));
    Waits {
        measures: Some((measuring, Box::new(is_found))),
        ..waits
    }
}

fn waits(found: Vec<Found>, busy: Refusal) -> (Sender<Result<Found, Refusal>>, Waits) {
    let (tell, told) = channel();
    let waits = Waits {
        told,
        found,
        measures: None,
        busy,
        _wanted: Arc::new(()),
    };
    (tell, waits)
}

pub(crate) fn cant_begin(why: String) -> Refusal {
    Refusal::new(why, "Ask the person to quit dawai and open it again")
}

impl Waits {
    /// Until it's there, and gives all that was found so far. `goes_on` says why there's nobody to do it for any more. It's
    /// asked again at the end, so that nothing changes for an agent that wouldn't know.
    pub fn wait(
        mut self,
        until: Instant,
        goes_on: impl Fn() -> Result<(), Refusal>,
    ) -> Result<Vec<Found>, Refusal> {
        let one = self.one(until, &goes_on);
        let one = one.map_err(|no| not_done(no, &self.found))?;
        self.found.push(one);
        Ok(self.found)
    }

    fn one(
        &mut self,
        until: Instant,
        goes_on: &impl Fn() -> Result<(), Refusal>,
    ) -> Result<Found, Refusal> {
        if let Some((measuring, is_found)) = self.measures.take() {
            loop {
                let fits = measuring.waits(LOOKS);
                goes_on()?;
                if let Some(fits) = fits {
                    return Ok(is_found(fits));
                }
            }
        }
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let told = self.told.recv_timeout(left.min(LOOKS));
            goes_on()?;
            match told {
                Err(RecvTimeoutError::Disconnected) => {
                    let wrong = "There was a fault in dawai";
                    return Err(Refusal::new(wrong, "Try it another way"));
                }
                // What a recording has none of is worth saying however late it is.
                Ok(Err(no)) => return Err(no),
                _ if Instant::now() >= until => return Err(self.busy.clone()),
                Ok(Ok(one)) => return Ok(one),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit;

    #[test]
    fn too_late_says_so_and_what_was_wrong_comes_first() {
        let no = |wrong: &str| Refusal::new(wrong, "Try again");
        let (tell, told) = channel();
        let waits = || Waits {
            told,
            found: vec![],
            measures: None,
            busy: no("dawai was busy"),
            _wanted: Arc::new(()),
        };
        let now = Instant::now();
        tell.send(Err(no("There are none"))).unwrap();
        let mut waits = waits();
        let first = waits.one(now, &|| Ok(())).err().unwrap();
        assert_eq!(first.wrong, "There are none");
        let gone = waits.one(now, &|| Err(no("gone"))).err().unwrap();
        assert_eq!(gone.wrong, "gone");
        let late = waits.wait(now, || Ok(())).err().unwrap();
        assert_eq!(late, edit::not_done(no("dawai was busy"), &[]));
    }
}
