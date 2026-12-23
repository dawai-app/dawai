//! The one thread that has the song. Whoever wants something of it asks here, and is answered in turn. So there's one
//! order for everything, and nothing to lock.
use crate::OpenSong;
use std::sync::mpsc::{Sender, channel};
use std::thread;

type Job = Box<dyn FnOnce(&mut OpenSong) + Send>;

/// Asks the thread that has the song. A clone asks the same one. The song is closed when the last of them is gone.
#[derive(Clone)]
pub struct Owner(Sender<Job>);

impl Owner {
    /// The song is put together on the thread that keeps it.
    pub fn start(make: impl FnOnce() -> OpenSong + Send + 'static) -> Result<Owner, String> {
        let (ask, asked) = channel::<Job>();
        let own = move || {
            let mut song = make();
            for job in asked {
                job(&mut song);
                // Whatever that was, this is the one place to look at what's new in the song and hand it on to be saved,
                // with `stage().song().since(number)` (#60).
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
}
