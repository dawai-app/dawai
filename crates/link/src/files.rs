//! A sound file that comes from a window, over a connection of its own: one file each. The connection's thread writes the
//! pieces down and has them read, so nothing of it waits on the thread with the song. That one only says whether a file may
//! come, and what came of it. An ordinary edit then uses it, with `add_sample`.
//!
//! A sound in a folder that a person picked comes in the same way. Only its number is said then, and dawai reads it itself: see
//! [`BringsSound`].
//!
//! So does a rack that was saved for every song, by its number: see [`BringsRack`]. Its recordings are copied by dawai too.
//!
//! The connection closing is what stops it, whoever closes it and wherever it is.
use crate::browse::{BringsSound, Browses, Coming};
use crate::door::{Heard, Reads};
use crate::line::Text;
use crate::racks::{BringsRack, BroughtRack};
use crate::{Line, messages};
use serde_json::{Map, Value};
use song::{AddSample, Id};
use std::cell::{Cell, RefCell};
use std::error::Error;
use std::io::ErrorKind;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

/// The longest piece.
const PIECE: usize = 1 << 20;
/// How long the next one may take.
const PIECE_WITHIN: Duration = Duration::from_secs(60);
/// While a file is read: how often it's looked whether the window has gone, and how long each look may wait. It can't be told to
/// wait for nothing without the writing side being told that too.
const LOOKS: Duration = Duration::from_millis(50);
const LOOK: Duration = Duration::from_millis(1);
const IS_WRITTEN: &str = "Wait until whatever is writing it has finished, and then try again";

/// What a window can tell apart, of why a file didn't come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cant {
    NotSound,
    /// Sound, but not a kind that dawai reads, or far more in the file than sound.
    Unsupported,
    Damaged,
    /// There's no room for it in memory.
    Memory,
    /// There's no room on the disk, or it couldn't be written there.
    Disk,
    Stopped,
    /// The window's last one is still there.
    Busy,
    /// This song can't take any.
    NoFolder,
    /// This and the next ones are only about a sound in a folder that a person picked. It isn't there now, or not listed.
    Gone,
    NotAllowed,
    OnlyOnline,
    /// Its disk isn't.
    NotAnswering,
    /// It can't be read, and it's none of those.
    Failed,
}

impl Cant {
    /// As messages.ts has them.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Cant::NotSound => "not_sound",
            Cant::Unsupported => "unsupported",
            Cant::Damaged => "damaged",
            Cant::Memory => "memory",
            Cant::Disk => "disk",
            Cant::Stopped => "stopped",
            Cant::Busy => "busy",
            Cant::NoFolder => "no_folder",
            Cant::Gone => "gone",
            Cant::NotAllowed => "not_allowed",
            Cant::OnlyOnline => "only_online",
            Cant::NotAnswering => "not_answering",
            Cant::Failed => "failed",
        }
    }
}

/// Why a file didn't come in, for a person. There's no path in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotTaken {
    pub why: Cant,
    pub wrong: String,
    pub fix: String,
}

impl NotTaken {
    pub fn new(why: Cant, wrong: impl Into<String>, fix: impl Into<String>) -> NotTaken {
        NotTaken {
            why,
            wrong: wrong.into(),
            fix: fix.into(),
        }
    }
}

/// Takes one file in, on the thread of its connection. What it has written down is gone when this is.
pub trait TakesFile: Send {
    /// Looks whether there's room for so many bytes.
    fn begins(&mut self, bytes: u64) -> Result<(), NotTaken>;
    fn piece(&mut self, piece: &[u8]) -> Result<(), NotTaken>;
    /// All of it is here. Once this is done, [`Dawai::brought`](crate::Dawai::brought) has it. It asks now and then whether
    /// it's still wanted.
    fn read(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken>;
}

/// What has come over such a connection, for an edit to use.
#[derive(Clone)]
pub enum Brought {
    /// What a sample of the file would be.
    File(AddSample),
    Rack(BroughtRack),
}

/// What a window says of a file when it says hello.
pub(crate) struct Announced {
    window: String,
    /// As the window has it. It never becomes part of a path.
    name: String,
    from: Source,
}

/// Where what's in it comes from.
enum Source {
    /// The window sends so many bytes.
    Window(u64),
    /// dawai reads it itself, in a folder that a person picked.
    Folder(Box<dyn BringsSound>),
}

impl Announced {
    /// Nothing if this connection isn't for a file. An error if it is, and doesn't say what's needed.
    pub fn read(hello: &Map<String, Value>) -> Option<Result<Announced, &'static str>> {
        let file = hello.get("file")?;
        let word = |value: Option<&Value>| value.and_then(Value::as_str).map(String::from);
        let bytes = file.get("bytes").and_then(Value::as_u64);
        let whole = word(hello.get("window")).zip(word(file.get("name")));
        let whole = whole.zip(bytes);
        let whole = whole.map(|((window, name), bytes)| Announced {
            window,
            name,
            from: Source::Window(bytes),
        });
        Some(whole.ok_or("it doesn't say which file"))
    }
}

/// The rest of a connection for a sound in a folder that a person picked. All a window can say of it is its number.
pub(crate) fn talk_of_sound(
    socket: WebSocket<Reads>,
    to: &Line,
    line: u64,
    hello: &Map<String, Value>,
    browses: &dyn Browses,
    tell: &(dyn Fn(Heard) + Send + Sync),
) -> Result<(), Box<dyn Error>> {
    let window = hello.get("window").and_then(Value::as_str);
    let number = hello.get("sound").and_then(Value::as_u64);
    let Some((window, number)) = window.zip(number) else {
        to.cut();
        return Err("it doesn't say which sound".into());
    };
    let Some(sound) = browses.sound(number) else {
        let wrong = "That sound isn't in the browser any more";
        let no = NotTaken::new(Cant::Gone, wrong, "Look for it in the browser again");
        to.begin(Text::new(messages::no_file(&no).into()));
        to.end();
        return Ok(());
    };
    let file = Announced {
        window: window.into(),
        name: sound.name(),
        from: Source::Folder(sound),
    };
    talk(socket, to, line, file, tell)
}

enum Ended {
    No(NotTaken),
    /// The connection has gone, or something was said on it that no window of ours says.
    Gone,
}

impl From<NotTaken> for Ended {
    fn from(no: NotTaken) -> Ended {
        Ended::No(no)
    }
}

/// Says that the connection is over, however this thread ends.
struct Leaves<'a> {
    line: u64,
    to: &'a Line,
    tell: &'a (dyn Fn(Heard) + Send + Sync),
}

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        (self.tell)(Heard::Gone { line: self.line });
        // A fault while it read a strange file. The window mustn't wait for ever.
        if thread::panicking() {
            self.to.cut();
        }
    }
}

/// The rest of a connection for a file, once it has said hello with the right secret.
pub(crate) fn talk(
    mut socket: WebSocket<Reads>,
    to: &Line,
    line: u64,
    file: Announced,
    tell: &(dyn Fn(Heard) + Send + Sync),
) -> Result<(), Box<dyn Error>> {
    socket.set_config(|config| {
        config.max_message_size = Some(PIECE);
        config.max_frame_size = Some(PIECE);
    });
    let _leaves = Leaves { line, to, tell };
    let (takes, taken) = channel();
    tell(Heard::CameWithFile {
        line,
        to: to.clone(),
        window: file.window,
        name: file.name,
        takes,
    });
    let Ok(mut takes) = taken.recv() else {
        to.end(); // it has been told why
        return Ok(());
    };
    let went = match file.from {
        Source::Window(bytes) => take_in(&mut socket, to, bytes, &mut *takes),
        Source::Folder(sound) => take_from_folder(&mut socket, to, sound, &mut *takes),
    };
    drop(takes);
    stays(socket, to, line, went, tell)
}

/// The rest of a connection for a saved rack. dawai has all of it already, and copies what's to be in the song.
pub(crate) fn talk_of_rack(
    mut socket: WebSocket<Reads>,
    to: &Line,
    line: u64,
    hello: &Map<String, Value>,
    tell: &(dyn Fn(Heard) + Send + Sync),
) -> Result<(), Box<dyn Error>> {
    let window = hello.get("window").and_then(Value::as_str);
    let saved = hello.get("saved").and_then(Value::as_u64);
    let instead: Option<Option<Id>> = hello
        .get("instead")
        .map(|track| track.as_str().and_then(|id| id.parse().ok()));
    let (Some(window), Some(saved), None | Some(Some(_))) = (window, saved, instead) else {
        to.cut();
        return Err("it doesn't say which rack".into());
    };
    let _leaves = Leaves { line, to, tell };
    let (takes, taken) = channel::<Box<dyn BringsRack>>();
    tell(Heard::CameForRack {
        line,
        to: to.clone(),
        window: window.into(),
        saved,
        instead: instead.flatten(),
        takes,
    });
    let Ok(mut takes) = taken.recv() else {
        to.end(); // it has been told why
        return Ok(());
    };
    let went =
        Watches::of(&mut socket).and_then(|its| its.over(|is_there| Ok(takes.brings(is_there)?)));
    drop(takes);
    stays(socket, to, line, went, tell)
}

/// Says what came of it. What was read is held for as long as the connection is open.
fn stays(
    mut socket: WebSocket<Reads>,
    to: &Line,
    line: u64,
    went: Result<(), Ended>,
    tell: &(dyn Fn(Heard) + Send + Sync),
) -> Result<(), Box<dyn Error>> {
    match went {
        Ok(()) => {}
        Err(Ended::No(no)) => {
            to.begin(Text::new(messages::no_file(&no).into()));
            to.end();
            return Ok(());
        }
        Err(Ended::Gone) => {
            to.cut();
            return Ok(());
        }
    }
    // The song's thread knows what else it's to be told, such as whether the song has that recording already.
    tell(Heard::HasRead { line });
    socket.get_mut().from.set_read_timeout(None)?;
    while let Ok(Message::Ping(_) | Message::Pong(_)) = socket.read() {}
    to.cut();
    Ok(())
}

fn take_in(
    socket: &mut WebSocket<Reads>,
    to: &Line,
    bytes: u64,
    takes: &mut dyn TakesFile,
) -> Result<(), Ended> {
    takes.begins(bytes)?;
    to.begin(Text::new(messages::ready(None).into()));
    waits(socket, PIECE_WITHIN)?;
    let mut has = 0;
    while has < bytes {
        let piece = match socket.read() {
            Ok(Message::Binary(piece)) => piece,
            Ok(Message::Ping(_) | Message::Pong(_)) => continue,
            Err(e) if is_late(&e) => {
                let wrong = "Nothing more of the file came for a minute";
                return Err(NotTaken::new(Cant::Stopped, wrong, "Try again").into());
            }
            _ => return Err(Ended::Gone),
        };
        has += piece.len() as u64;
        if has > bytes {
            let wrong = "The file has more in it than it had at first";
            return Err(NotTaken::new(Cant::Damaged, wrong, IS_WRITTEN).into());
        }
        takes.piece(&piece)?;
        to.begin(Text::new(messages::took(has).into()));
    }
    Watches::of(socket)?.over(|is_there| Ok(takes.read(is_there)?))
}

/// The same with a sound that dawai reads itself. Another thread does that, because its disk may hang, and only hands over what
/// it has read. So this one goes on seeing whether the window is there, and nothing of the song waits for that disk.
fn take_from_folder(
    socket: &mut WebSocket<Reads>,
    to: &Line,
    mut sound: Box<dyn BringsSound>,
    takes: &mut dyn TakesFile,
) -> Result<(), Ended> {
    Watches::of(socket)?.over(|is_there| {
        let name = sound.name();
        let (mut bytes, mut has) = (0, 0);
        // Not after each piece: nobody waits for that here, and there can be thousands.
        let mut said = Instant::now();
        let says = |has| to.begin(Text::new(messages::took(has).into()));
        while is_there() {
            match sound.next(LOOKS)? {
                Coming::Waits => {}
                Coming::Begins(long) => {
                    takes.begins(long)?;
                    bytes = long;
                    to.begin(Text::new(messages::ready(Some(long)).into()));
                }
                Coming::Piece(piece) => {
                    has += piece.len() as u64;
                    if has > bytes {
                        return Err(has_changed(&name).into());
                    }
                    takes.piece(&piece)?;
                    if has < bytes && said.elapsed() >= LOOKS {
                        says(has);
                        said = Instant::now();
                    }
                }
                Coming::End if has < bytes => return Err(has_changed(&name).into()),
                Coming::End => {
                    says(has);
                    // The original is let go of before the copy is read.
                    drop(sound);
                    return Ok(takes.read(is_there)?);
                }
            }
        }
        Err(Ended::Gone)
    })
}

/// As much has to come as there was at first.
fn has_changed(name: &str) -> NotTaken {
    let wrong = format!("{name}: The file changed while dawai read it");
    NotTaken::new(Cant::Failed, wrong, IS_WRITTEN)
}

/// How long the next look at what the window says may wait.
fn waits(socket: &mut WebSocket<Reads>, long: Duration) -> Result<(), Ended> {
    let set = socket.get_mut().from.set_read_timeout(Some(long));
    set.map_err(|_| Ended::Gone)
}

/// Nothing came in time.
fn is_late(e: &tungstenite::Error) -> bool {
    let kinds = [ErrorKind::WouldBlock, ErrorKind::TimedOut];
    matches!(e, tungstenite::Error::Io(e) if kinds.contains(&e.kind()))
}

/// Looks whether the window is still there while this thread is busy. All it can say now is goodbye.
struct Watches<'a> {
    socket: RefCell<&'a mut WebSocket<Reads>>,
    looked: Cell<Option<Instant>>,
    is_there: Cell<bool>,
}

impl<'a> Watches<'a> {
    fn of(socket: &'a mut WebSocket<Reads>) -> Result<Watches<'a>, Ended> {
        waits(socket, LOOK)?;
        Ok(Watches {
            socket: RefCell::new(socket),
            looked: Cell::new(None),
            is_there: Cell::new(true),
        })
    }

    /// Does this, which asks now and then whether the window is there. If it has gone, whatever came of it doesn't count.
    fn over(self, does: impl FnOnce(&dyn Fn() -> bool) -> Result<(), Ended>) -> Result<(), Ended> {
        let went = does(&|| self.is_there());
        match self.is_there.get() {
            true => went,
            false => Err(Ended::Gone),
        }
    }

    fn is_there(&self) -> bool {
        let lately = |at: Instant| at.elapsed() < LOOKS;
        if self.is_there.get() && !self.looked.get().is_some_and(lately) {
            // Not only at what has yet to arrive: a goodbye can have come together with the last piece.
            let is_there = match self.socket.borrow_mut().read() {
                Ok(Message::Ping(_) | Message::Pong(_)) => true,
                Err(e) => is_late(&e),
                Ok(_) => false,
            };
            self.is_there.set(is_there);
            self.looked.set(Some(Instant::now()));
        }
        self.is_there.get()
    }
}
