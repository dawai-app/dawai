//! The one thread that has the song. Whoever wants something of it asks here, and is answered in turn. So there's one
//! order for everything, and nothing to lock. When nobody asks anything, it works out what held edits wait for.
use crate::OpenSong;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

/// How often it looks how far the sound has got, while a song plays.
const WAKES: Duration = Duration::from_millis(10);

/// How long stopping waits for the song's thread at most.
const STOPS: Duration = Duration::from_secs(2);

type Job = Box<dyn FnOnce(&mut OpenSong) + Send>;

/// What was asked next, or `Some(None)` if that's nothing and there's `more` to do meanwhile. `None` once nobody is left to
/// ask.
///
/// While the song's clock `moves` by itself, it waits no longer than [`WAKES`].
fn next(asked: &Receiver<Job>, more: bool, moves: bool) -> Option<Option<Job>> {
    if !more && moves {
        return match asked.recv_timeout(WAKES) {
            Ok(job) => Some(Some(job)),
            Err(RecvTimeoutError::Timeout) => Some(None),
            Err(RecvTimeoutError::Disconnected) => None,
        };
    }
    if !more {
        return asked.recv().ok().map(Some);
    }
    match asked.try_recv() {
        Ok(job) => Some(Some(job)),
        Err(TryRecvError::Empty) => Some(None),
        Err(TryRecvError::Disconnected) => None,
    }
}

/// Asks the thread that has the song. A clone asks the same one. The song is closed when the last of them is gone.
#[derive(Clone)]
pub struct Owner(Sender<Job>);

impl Owner {
    /// The song is put together on the thread that keeps it.
    pub fn start(make: impl FnOnce() -> OpenSong + Send + 'static) -> Result<Owner, String> {
        let (ask, asked) = channel::<Job>();
        let own = move || {
            let mut song = make();
            let mut more = true;
            while let Some(job) = next(&asked, more, song.moves_by_itself()) {
                // Whatever is due on the song's clock goes first, here and before the piece below. Each of the two can take
                // some 20 ms.
                song.wake();
                if let Some(job) = job {
                    job(&mut song);
                    // Whatever that was, this is the one place to look at what's new in the song and hand it on to be
                    // saved, with `stage().song().since(number)` (#60).
                }
                song.wake();
                // One piece after every request, even if the next is there already. Or while they never stop, there would
                // never be a whole list.
                more = song.work_on_the_list();
            }
        };
        let thread = thread::Builder::new().name("song".into());
        let started = thread.spawn(own);
        started.map_err(|e| format!("it couldn't start the thread for the song: {e}"))?;
        Ok(Owner(ask))
    }

    /// Has something done to the song, once everything asked before is done, and waits for the answer.
    pub fn ask<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut OpenSong) -> T + Send + 'static,
    ) -> Result<T, String> {
        let (tell, told) = channel();
        let job: Job = Box::new(move |song| {
            let _ = tell.send(job(song)); // whoever asked can be gone
        });
        let gone = "the song has stopped because of a fault in dawai";
        self.0.send(job).map_err(|_| gone)?;
        Ok(told.recv().map_err(|_| gone)?)
    }

    /// For when dawai stops: what plays fades out, once everything asked before is done. Something that hangs mustn't keep
    /// dawai from stopping, so it doesn't wait for ever.
    pub fn stop(&self) {
        let (tell, told) = channel();
        let close: Job = Box::new(move |song| {
            song.close_speakers();
            let _ = tell.send(());
        });
        if self.0.send(close).is_ok() {
            let _ = told.recv_timeout(STOPS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Moves, RATE, test_song};
    use song::{By, Kind, Step, Value, Who};
    use stage::{Ask, When};

    const HELD: usize = 5;

    /// The song's thread, right after the bar came for some edits whose recordings aren't loaded.
    fn with_held_edits() -> Owner {
        let owner = Owner::start(|| OpenSong::new(test_song(1).unwrap(), Moves::Steps)).unwrap();
        let hold = |open: &mut OpenSong| {
            open.play().unwrap();
            open.go_on(100, |_| {}).unwrap();
            // A recording that nobody hears yet wouldn't wait for the bar, so each changes the tempo too.
            let tempo = open
                .stage()
                .song()
                .records()
                .of(Kind::Tempo)
                .next()
                .unwrap()
                .0;
            for n in 0..HELD {
                let sample = open.make_steps(|song| song.new_id(Kind::Sample));
                let fields: [(&str, Value); 5] = [
                    ("name", "Kick".into()),
                    ("file", format!("{n}.wav").as_str().into()),
                    ("rate", 48_000i64.into()),
                    ("frames", 100i64.into()),
                    ("channels", 1i64.into()),
                ];
                let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(2));
                let faster = Step::set(tempo, "bpm", 130.0 + n as f64);
                open.edit(vec![Step::make(sample, fields), faster], ask)
                    .unwrap();
            }
            assert_eq!(open.stage().lists(), 0);
            open.go_on(4 * RATE as usize, |_| {}).unwrap();
            let waiting = open.stage().waiting();
            assert_eq!(waiting.len(), HELD);
            assert!(
                waiting.iter().all(|line| line.held && !line.worked_out),
                "{waiting:?}"
            );
        };
        owner.ask(hold).unwrap();
        owner
    }

    /// Whether every held edit now says what it waits for.
    fn has_a_whole_list(open: &mut OpenSong) -> bool {
        let waiting = open.stage().waiting();
        waiting
            .iter()
            .all(|line| line.worked_out && !line.loading.is_empty())
    }

    #[test]
    fn it_works_out_what_edits_wait_for_while_nobody_asks() {
        // A busy Mac can need longer than the first time, but it's only asked once each time.
        let waits = [30, 300, 3_000].map(Duration::from_millis);
        let whole = waits.into_iter().any(|wait| {
            let owner = with_held_edits();
            thread::sleep(wait);
            owner.ask(has_a_whole_list).unwrap()
        });
        assert!(whole, "nobody asked, and still there's no list");
    }

    #[test]
    fn requests_that_never_stop_dont_hold_the_list_up() {
        let owner = with_held_edits();
        // All of them are there before the first is looked at, so it's never idle in between.
        let (go, wait) = channel::<()>();
        let first: Job = Box::new(move |_| wait.recv().unwrap());
        owner.0.send(first).unwrap();
        let (tell, told) = channel();
        for _ in 0..HELD + 4 {
            let tell = tell.clone();
            let look: Job = Box::new(move |song| tell.send(has_a_whole_list(song)).unwrap());
            owner.0.send(look).unwrap();
        }
        go.send(()).unwrap();
        drop(tell);
        assert_eq!(told.iter().last(), Some(true));
    }

    #[test]
    fn it_ends_when_nobody_is_left_even_with_more_to_do() {
        let (ask, asked) = channel::<Job>();
        assert!(matches!(next(&asked, true, false), Some(None)));
        drop(ask);
        assert!(next(&asked, true, false).is_none());
        assert!(next(&asked, false, false).is_none());
        assert!(next(&asked, false, true).is_none());
    }
}
