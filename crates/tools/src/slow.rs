//! Slow work in the middle of a tool that changes the song, such as finding the hits in a recording.
//!
//! The tool runs on the song's thread until it needs something that takes a while. Then it leaves everything as it was, and
//! says what it waits for. That's worked out where the program has room for it, and the call waits on its own thread, so
//! music and everyone's edits go on. Then the tool runs again from the start, with what was found. Whichever run needs
//! nothing more is the one that changes the song, so everything is checked afresh.
use crate::edit::{Found, nothing_changed};
use crate::{Call, Refusal};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The longest a call takes, so that its reply is there within the 50 seconds an agent waits.
pub(crate) const MOST: Duration = Duration::from_secs(49);
/// How often it looks whether there's still someone to do it for.
const LOOKS: Duration = Duration::from_millis(250);

/// Where a tool is after a run.
pub(crate) enum Turn {
    Done(String),
    Waits(Waits),
}

/// What a tool waits for.
pub(crate) struct Waits {
    told: Receiver<Result<Found, Refusal>>,
    /// What was found before.
    found: Vec<Found>,
    /// What to say if it takes too long.
    busy: Refusal,
    /// Once this is gone, nobody wants it any more.
    _wanted: Arc<()>,
}

/// Has something worked out, after what was asked for before. It isn't begun if nobody waits for it by then.
pub(crate) fn work(
    call: &mut Call,
    found: Vec<Found>,
    busy: Refusal,
    work: impl FnOnce() -> Result<Found, Refusal> + Send + 'static,
) -> Result<Waits, Refusal> {
    let (tell, told) = channel();
    let wanted = Arc::new(());
    let is_wanted = Arc::downgrade(&wanted);
    let job = move || {
        if is_wanted.strong_count() > 0 {
            let _ = tell.send(work()); // whoever asked can be gone
        }
    };
    let asked = call.dawai.works(Box::new(job));
    asked.map_err(|why| Refusal::new(why, "Ask the person to quit dawai and open it again"))?;
    Ok(Waits {
        told,
        found,
        busy,
        _wanted: wanted,
    })
}

impl Waits {
    /// Until it's there, and gives all that was found so far. `goes_on` says why there's nobody to do it for any more. It's
    /// asked again at the end, so that nothing changes for an agent that wouldn't know.
    pub fn wait(
        mut self,
        until: Instant,
        goes_on: impl Fn() -> Result<(), Refusal>,
    ) -> Result<Vec<Found>, Refusal> {
        let one = self.one(until, &goes_on).map_err(nothing_changed)?;
        self.found.push(one);
        Ok(self.found)
    }

    fn one(
        &self,
        until: Instant,
        goes_on: &impl Fn() -> Result<(), Refusal>,
    ) -> Result<Found, Refusal> {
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
            busy: no("dawai was busy"),
            _wanted: Arc::new(()),
        };
        let now = Instant::now();
        tell.send(Err(no("There are none"))).unwrap();
        let waits = waits();
        let first = waits.one(now, &|| Ok(())).err().unwrap();
        assert_eq!(first.wrong, "There are none");
        let gone = waits.one(now, &|| Err(no("gone"))).err().unwrap();
        assert_eq!(gone.wrong, "gone");
        let late = waits.wait(now, || Ok(())).err().unwrap();
        assert_eq!(late, edit::nothing_changed(no("dawai was busy")));
    }
}
