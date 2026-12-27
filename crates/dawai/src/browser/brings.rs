//! A sound in a picked folder, on its way into a song. The library's thread opens the original and reads it, and nothing else
//! ever does. What it has read goes over a channel to the connection of the window that wants it, a piece whenever that asks for
//! one. From there it's a dropped file like any other: see [`from_window`](crate::from_window). For an agent's edit it's
//! the same, on the thread that reads files for those: see [`for_agents`](super::for_agents).
//!
//! So whatever that disk does, the thread that may hang in it has nothing of the song: no file, no lock and no room.
use super::{Browser, what_helps};
use crate::library::{Asked, Open, Sound, State, Why};
use link::{BringsSound, Cant, Coming, NotTaken};
use std::sync::Weak;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// How much is read at a time. A slow disk has to give a sign of itself well within the time after which it counts as hanging.
const PIECE: usize = 128 << 10;
/// How often the reading thread looks whether it's still wanted while nobody asks for the next piece.
const LOOKS: Duration = Duration::from_millis(250);

pub(super) struct Brings {
    browser: Weak<Browser>,
    /// The picked one's number.
    folder: u64,
    sound: Sound,
    going: Option<Going>,
}

/// Why nothing more of it comes.
pub(super) enum No {
    /// Its folder isn't in the list any more.
    NotListed,
    Cant(Why),
}

struct Going {
    asked: Asked,
    comes: Receiver<Result<Coming, Why>>,
    more: Sender<()>,
}

impl Brings {
    pub fn new(browser: Weak<Browser>, folder: u64, sound: Sound) -> Brings {
        Brings {
            browser,
            folder,
            sound,
            going: None,
        }
    }

    /// Whether the folder is still in the list. Once a person has taken it out, nothing in it is read any more.
    fn is_listed(&self) -> bool {
        let browser = self.browser.upgrade();
        browser.is_some_and(|browser| browser.all().folders.contains_key(&self.folder))
    }

    fn begins(&self) -> Result<Going, Why> {
        let browser = self.browser.upgrade().ok_or(Why::Gone)?;
        let ((tells, comes), (more, wanted)) = (channel(), channel());
        let asked = browser.library.bring(&self.sound, move |open| {
            let went = open.and_then(|open| hands_over(open, &tells, &wanted));
            if let Err(why) = went {
                let _ = tells.send(Err(why)); // nobody may want it any more
            }
        });
        // The first piece can come at once.
        let _ = more.send(());
        Ok(Going { asked, comes, more })
    }

    /// Waits for the next of it, but no longer than this. The first time it's opened.
    pub fn goes_on(&mut self, within: Duration) -> Result<Coming, No> {
        if !self.is_listed() {
            self.going = None;
            return Err(No::NotListed);
        }
        let going = match self.going.take() {
            Some(going) => going,
            None => self.begins().map_err(No::Cant)?,
        };
        let came = match going.comes.recv_timeout(within) {
            Ok(came) => came,
            Err(RecvTimeoutError::Timeout) => match going.asked.state() {
                State::NotAnswering | State::OthersHang => Err(Why::NotAnswering),
                _ => Ok(Coming::Waits),
            },
            // Only a fault ends it without a word.
            Err(RecvTimeoutError::Disconnected) => Err(Why::Failed),
        };
        let came = came.map_err(No::Cant)?;
        if matches!(came, Coming::Piece(_)) {
            let _ = going.more.send(()); // it can have ended just now
        }
        self.going = Some(going);
        Ok(came)
    }

    fn no(&self, why: Why) -> NotTaken {
        let (is, wrong) = match why {
            Why::Gone => (Cant::Gone, "It isn't there now"),
            Why::NotAllowed => (Cant::NotAllowed, "The Mac doesn't let dawai read it"),
            Why::OnlyOnline => (Cant::OnlyOnline, "It's only online, not on this Mac yet"),
            Why::NotAnswering => (Cant::NotAnswering, "Its disk isn't answering"),
            Why::NotSafe | Why::MayNot(_) | Why::Failed => (Cant::Failed, "It can't be read"),
        };
        NotTaken::new(
            is,
            format!("{}: {wrong}", self.sound.name()),
            what_helps(why),
        )
    }
}

impl BringsSound for Brings {
    fn name(&self) -> String {
        self.sound.name()
    }

    fn next(&mut self, within: Duration) -> Result<Coming, NotTaken> {
        self.goes_on(within).map_err(|no| match no {
            No::NotListed => {
                let wrong = format!("{}: Its folder isn't in the browser any more", self.name());
                NotTaken::new(Cant::Gone, wrong, "Add the folder again")
            }
            No::Cant(why) => self.no(why),
        })
    }
}

/// On the library's thread, until all of it is read or nobody wants it any more.
fn hands_over(
    mut open: Open<'_>,
    tells: &Sender<Result<Coming, Why>>,
    wanted: &Receiver<()>,
) -> Result<(), Why> {
    let _ = tells.send(Ok(Coming::Begins(open.bytes()?)));
    loop {
        // While it waits here it also says that the disk isn't what it waits for.
        while let Err(why) = wanted.recv_timeout(LOOKS) {
            if why == RecvTimeoutError::Disconnected || !open.goes_on() {
                return Ok(());
            }
        }
        if !open.goes_on() {
            return Ok(());
        }
        let mut piece = vec![0; PIECE];
        let has = open.read(&mut piece)?;
        piece.truncate(has);
        let is_over = has == 0;
        let comes = if is_over {
            Coming::End
        } else {
            Coming::Piece(piece)
        };
        if tells.send(Ok(comes)).is_err() || is_over {
            return Ok(());
        }
    }
}
