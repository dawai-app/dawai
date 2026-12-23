//! The one thread that has the song. Whoever wants something of it asks here, and is answered in turn. So there's one
//! order for everything, and nothing to lock. When nobody asks anything, it works out what held edits wait for.
use crate::OpenSong;
use link::{Heard, Windows};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

/// What everyone is told once a fault in dawai has stopped it. What plays can go on without it.
const GONE: &str = "the song can't be changed any more, because of a fault in dawai";
const FIX: &str = "Any music goes on until you quit dawai. Then open it again";

/// How long windows have to hear that dawai is stopping.
const GOODBYE: Duration = Duration::from_millis(500);

/// How often it looks how far the sound has got, while a song plays.
const WAKES: Duration = Duration::from_millis(10);

/// How long the disk has for what's left when dawai stops.
const LAST_SAVE: Duration = Duration::from_secs(20);

/// Saving can begin to fail with nobody doing anything, so that's looked at this often too.
const LOOKS: Duration = Duration::from_secs(1);

type Job = Box<dyn FnOnce(&mut OpenSong) + Send>;

enum Work {
    Job(Job),
    Window(Heard),
    Stop(Sender<Result<(), String>>),
}

/// What was asked next, or `Some(None)` if that's nothing and there's `more` to do meanwhile. `None` once nobody is left to
/// ask.
///
/// It waits no longer than [`LOOKS`], or [`WAKES`] while the song's clock `moves` by itself.
fn next(asked: &Receiver<Work>, more: bool, moves: bool) -> Option<Option<Work>> {
    if !more {
        let long = if moves { WAKES } else { LOOKS };
        return match asked.recv_timeout(long) {
            Ok(work) => Some(Some(work)),
            Err(RecvTimeoutError::Timeout) => Some(None),
            Err(RecvTimeoutError::Disconnected) => None,
        };
    }
    match asked.try_recv() {
        Ok(work) => Some(Some(work)),
        Err(TryRecvError::Empty) => Some(None),
        Err(TryRecvError::Disconnected) => None,
    }
}

/// Asks the thread that has the song. A clone asks the same one. The song is closed when the last of them is gone.
#[derive(Clone)]
pub struct Owner(Sender<Work>);

impl Owner {
    /// The song is put together on the thread that keeps it. `windows` is there too, and hears of everything that's done.
    pub fn start(
        mut windows: Windows,
        make: impl FnOnce() -> OpenSong + Send + 'static,
    ) -> Result<Owner, String> {
        let (ask, asked) = channel::<Work>();
        let own = move || {
            let mut song = make();
            let went = catch_unwind(AssertUnwindSafe(|| {
                keep(&mut song, &mut windows, &asked);
            }));
            if went.is_err() {
                // What's left of the song may be half changed, so only its speakers are used again, to
                // close them. It's kept until dawai stops, because what plays belongs to it, and the music goes on.
                windows.fault(GONE, FIX);
                song.save_no_more();
                after_a_fault(&mut song, &mut windows, &asked);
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
        self.0.send(Work::Job(job)).map_err(|_| GONE)?;
        Ok(told.recv().map_err(|_| GONE)?)
    }

    /// Passes on what a window says, and doesn't wait.
    pub fn window(&self, heard: Heard) {
        let _ = self.0.send(Work::Window(heard)); // without the thread, dawai is stopping
    }

    /// After everything asked before, saves the song and lets go of it, fades out what plays, and tells the windows that
    /// dawai is stopping. If something couldn't be saved, this says what and why.
    pub fn stop(&self) -> Result<(), String> {
        let (tell, told) = channel();
        if self.0.send(Work::Stop(tell)).is_err() {
            return Ok(()); // it has stopped already
        }
        // A disk that never answers mustn't keep dawai from stopping.
        match told.recv_timeout(LAST_SAVE) {
            Ok(went) => went,
            Err(RecvTimeoutError::Disconnected) => Ok(()),
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "the disk didn't answer for {} seconds, so the last changes may not be saved",
                LAST_SAVE.as_secs()
            )),
        }
    }
}

fn keep(song: &mut OpenSong, windows: &mut Windows, asked: &Receiver<Work>) {
    let mut more = true;
    let mut saving = song.saving();
    while let Some(work) = next(asked, more, song.moves_by_itself()) {
        // Whatever is due on the song's clock goes first, here and before the piece below. Each of the two can take some
        // 20 ms.
        let mut news = song.wake() || work.is_some();
        match work {
            None => {}
            Some(Work::Job(job)) => job(song),
            Some(Work::Window(heard)) => windows.heard(heard, song),
            Some(Work::Stop(told)) => return stop(song, windows, &told),
        }
        news |= song.wake();
        // Whatever that was, this is the one place to look at what's new in the song. So nobody has to say what they did,
        // to have it saved or to have the windows told. Mostly it only woke up and nothing is new, and then it doesn't look
        // for the windows: with many edits waiting, that takes a while.
        song.hand_over();
        let before = std::mem::replace(&mut saving, song.saving());
        news |= saving != before;
        if news {
            windows.look(song);
        }
        // One piece after every request, even if the next is there already. Or while they never stop, there would never
        // be a whole list.
        let had_more = std::mem::replace(&mut more, song.work_on_the_list());
        if had_more && !more {
            windows.look(song); // the list is whole
        }
    }
}

/// The disk gets the last changes first, and writes them while what plays fades out. Only then this waits for it, so a slow
/// disk doesn't keep the music going. Windows hear how it went before they hear that dawai stops, because after that they
/// only have what they were told to go by.
fn stop(song: &mut OpenSong, windows: &mut Windows, told: &Sender<Result<(), String>>) {
    song.hand_over();
    song.close_speakers();
    let went = song.close();
    windows.look(song);
    windows.stop(GOODBYE);
    let _ = told.send(went); // whoever asked can have given up
}

/// Nobody is left waiting for an answer. A job that's dropped tells whoever asked for it. Nothing is saved here any more,
/// and nobody looks at the song.
fn after_a_fault(song: &mut OpenSong, windows: &mut Windows, asked: &Receiver<Work>) {
    for work in asked {
        match work {
            Work::Job(_) => {}
            Work::Window(heard) => windows.heard_after_fault(heard, GONE, FIX),
            Work::Stop(told) => {
                song.close_speakers();
                windows.stop(GOODBYE);
                let _ = told.send(Ok(())); // whoever asked can have given up
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../link/tests/common/window.rs"]
mod window;

#[cfg(test)]
mod tests {
    use super::window::Window;
    use super::*;
    use crate::{Moves, test_song};
    use link::Door;
    use serde_json::json;
    use song::{By, Id, Step, Who};
    use stage::Ask;
    use std::net::{Ipv4Addr, TcpListener};

    #[test]
    fn windows_hear_of_a_fault_and_are_still_answered() {
        let song = test_song(1).unwrap();
        let make = || OpenSong::new(song, Moves::Steps);
        let owner = Owner::start(crate::windows("run".into()), make).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (secret, pages) = ("secret".to_string(), vec![]);
        let hears = owner.clone();
        link::open(listener, Door { secret, pages }, move |heard| {
            hears.window(heard)
        })
        .unwrap();
        let mut window = Window::at(port, None).unwrap();
        window.greet("secret", None);
        // It hears of what others do, although it asked for nothing.
        let title = Step::set(Id::SONG, "name", "Rain");
        let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1));
        let edit = move |song: &mut OpenSong| song.edit(vec![title], agent).is_ok();
        assert_eq!(owner.ask(edit), Ok(true));
        assert_eq!(window.hears("change")["change"]["who"], "a1");

        let fault = owner.ask(|_| -> () { panic!("a fault, for a test") });
        assert_eq!(fault, Err(GONE.into()));
        let example = include_str!("../../link/messages/dawai-fault.json");
        let example: serde_json::Value = serde_json::from_str(example).unwrap();
        assert_eq!(window.hears("fault"), example);
        let ask = window.asks(json!({"is": "play"}));
        assert_eq!(window.hears("refused")["ask"], ask);
        assert_eq!(owner.stop(), Ok(()));
        window.hears("stopping");
    }
}

#[cfg(test)]
mod in_turn {
    use super::*;
    use crate::{Moves, RATE, test_song};
    use song::{By, Kind, Step, Value, Who};
    use stage::{Ask, When};

    const HELD: usize = 5;

    /// The song's thread, right after the bar came for some edits whose recordings aren't loaded.
    fn with_held_edits() -> Owner {
        let owner = Owner::start(crate::windows("run".into()), || {
            OpenSong::new(test_song(1).unwrap(), Moves::Steps)
        })
        .unwrap();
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
        owner.0.send(Work::Job(first)).unwrap();
        let (tell, told) = channel();
        for _ in 0..HELD + 4 {
            let tell = tell.clone();
            let look: Job = Box::new(move |song| tell.send(has_a_whole_list(song)).unwrap());
            owner.0.send(Work::Job(look)).unwrap();
        }
        go.send(()).unwrap();
        drop(tell);
        assert_eq!(told.iter().last(), Some(true));
    }

    #[test]
    fn it_ends_when_nobody_is_left_even_with_more_to_do() {
        let (ask, asked) = channel::<Work>();
        assert!(matches!(next(&asked, true, false), Some(None)));
        drop(ask);
        assert!(next(&asked, true, false).is_none());
        assert!(next(&asked, false, false).is_none());
        assert!(next(&asked, false, true).is_none());
    }
}
