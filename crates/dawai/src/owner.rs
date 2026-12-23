//! The one thread that has the song. Whoever wants something of it asks here, and is answered in turn. So there's one
//! order for everything, and nothing to lock.
use crate::OpenSong;
use link::{Heard, Windows};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// What everyone is told once a fault in dawai has stopped it. What plays can go on without it.
const GONE: &str = "the song can't be changed any more, because of a fault in dawai";
const FIX: &str = "Any music goes on until you quit dawai. Then open it again";

/// How long windows have to hear that dawai is stopping.
const GOODBYE: Duration = Duration::from_millis(500);

type Job = Box<dyn FnOnce(&mut OpenSong) + Send>;

enum Work {
    Job(Job),
    Window(Heard),
    Stop(Sender<()>),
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
                // What's left of the song may be half changed, so nothing looks at it again. But it's kept until dawai
                // stops, because what plays belongs to it, and the music goes on.
                after_a_fault(&mut windows, &asked);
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

    /// Tells the windows that dawai is stopping, after everything asked before.
    pub fn stop(&self) {
        let (tell, told) = channel();
        if self.0.send(Work::Stop(tell)).is_ok() {
            // Something that takes long mustn't keep dawai from stopping.
            let _ = told.recv_timeout(2 * GOODBYE);
        }
    }
}

fn keep(song: &mut OpenSong, windows: &mut Windows, asked: &Receiver<Work>) {
    let mut place_at = Instant::now();
    loop {
        let tells = windows.want_places() && song.stage().is_playing();
        let work = if tells {
            asked.recv_timeout(place_at.saturating_duration_since(Instant::now()))
        } else {
            asked.recv().map_err(RecvTimeoutError::from)
        };
        if tells && place_at <= Instant::now() {
            windows.tell_place(song);
            place_at = Instant::now() + Windows::EVERY;
        }
        match work {
            Ok(Work::Job(job)) => job(song),
            Ok(Work::Window(heard)) => windows.heard(heard, song),
            Ok(Work::Stop(told)) => {
                windows.stop(GOODBYE);
                let _ = told.send(());
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Whatever that was, this is the one place to look at what's new in the song. Handing it on to be saved comes
        // here too, with `stage().song().since(number)` (#60).
        windows.look(song);
    }
}

/// Nobody is left waiting for an answer. A job that's dropped tells whoever asked for it.
fn after_a_fault(windows: &mut Windows, asked: &Receiver<Work>) {
    windows.fault(GONE, FIX);
    for work in asked {
        match work {
            Work::Job(_) => {}
            Work::Window(heard) => windows.heard_after_fault(heard, GONE, FIX),
            Work::Stop(told) => {
                windows.stop(GOODBYE);
                let _ = told.send(());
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
        owner.stop();
        window.hears("stopping");
    }
}
