//! What waits to be sent to one window. The thread with the song puts messages in and never waits for a slow one.
use std::collections::VecDeque;
use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tungstenite::protocol::frame::FrameHeader;
use tungstenite::protocol::frame::coding::{Control, Data, OpCode};

/// How much can wait behind a whole song. A window that's further behind than this gets the whole song again.
const MOST: usize = 8 << 20;

/// One message. Most of it is the same for every window, and is only made once. It doesn't print itself, because the
/// address for agents can be in it.
#[derive(Clone)]
pub struct Text {
    shared: Arc<Vec<u8>>,
    own: Vec<u8>,
    /// The first request it answers, if it answers any.
    answers: Option<u64>,
    is_whole: bool,
}

impl Text {
    pub fn new(shared: Arc<Vec<u8>>) -> Text {
        Text {
            shared,
            own: vec![],
            answers: None,
            is_whole: false,
        }
    }

    /// With an end that's only for this window.
    pub fn ending(self, own: Vec<u8>) -> Text {
        Text { own, ..self }
    }

    pub fn answering(self, ask: Option<u64>) -> Text {
        Text {
            answers: ask,
            ..self
        }
    }

    fn len(&self) -> usize {
        self.shared.len() + self.own.len()
    }
}

/// The way to one window. A clone is the same one.
#[derive(Clone)]
pub struct Line {
    waits: Arc<(Mutex<Waits>, Condvar)>,
    to: Arc<TcpStream>,
}

#[derive(Default)]
struct Waits {
    /// The start of the conversation, which a whole song doesn't take the place of.
    first: VecDeque<Text>,
    all: VecDeque<Text>,
    /// How long all of that is, but for whole songs: a large one mustn't throw itself away.
    behind: usize,
    /// What only counts until there's a newer one. It goes last, and is never waited for.
    newest: Option<Text>,
    /// Finished frames that aren't messages, such as the answer to a ping.
    other: VecDeque<Vec<u8>>,
    /// Nothing more is taken. What's there is still sent.
    ends: bool,
    over: bool,
}

/// It fell so far behind that sending all of it makes no sense.
#[derive(Debug, PartialEq)]
pub struct TooMuch;

impl Line {
    pub fn new(to: TcpStream) -> Line {
        Line {
            waits: Arc::default(),
            to: Arc::new(to),
        }
    }

    fn waits(&self) -> MutexGuard<'_, Waits> {
        // Nothing in here can be left half done.
        let waits = self.waits.0.lock();
        waits.unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, put: impl FnOnce(&mut Waits)) {
        let mut waits = self.waits();
        if !waits.ends {
            put(&mut waits);
        }
        drop(waits);
        self.waits.1.notify_all();
    }

    /// Before the first whole song.
    pub fn begin(&self, text: Text) {
        self.put(|waits| waits.first.push_back(text));
    }

    pub fn say(&self, text: Text) -> Result<(), TooMuch> {
        let mut fits = Ok(());
        self.put(|waits| {
            waits.behind += text.len();
            if waits.behind > MOST {
                fits = Err(TooMuch);
            }
            waits.all.push_back(text);
        });
        fits
    }

    /// Throws away what hasn't been sent. Gives the first request whose answer was in there, since the window still
    /// has to hear that. The whole song has to come next.
    pub fn forget(&self) -> Option<u64> {
        let mut first = None;
        self.put(|waits| {
            first = waits.all.iter().filter_map(|text| text.answers).min();
            waits.all.clear();
            waits.behind = 0;
        });
        first
    }

    pub fn whole(&self, text: Text) {
        let text = Text {
            is_whole: true,
            ..text
        };
        self.put(|waits| waits.all.push_back(text));
    }

    /// Takes the place of the one before, if that hasn't been sent. A slow window gets fewer, and never old ones.
    pub fn newest(&self, text: Text) {
        self.put(|waits| waits.newest = Some(text));
    }

    pub(crate) fn other(&self, frame: Vec<u8>) {
        self.put(|waits| waits.other.push_back(frame));
    }

    /// Sends what's still there, and then closes.
    pub fn end(&self) {
        self.put(|waits| waits.ends = true);
    }

    /// Closes at once. Nothing more arrives either.
    pub fn cut(&self) {
        {
            let mut waits = self.waits();
            waits.first.clear();
            waits.all.clear();
            waits.other.clear();
            waits.newest = None;
            waits.ends = true;
            waits.over = true;
        }
        self.waits.1.notify_all();
        let _ = self.to.shutdown(Shutdown::Both);
    }

    /// Waits until everything has been sent and the line is closed, but not for long.
    pub fn is_over(&self, within: Duration) -> bool {
        let goes_on = |waits: &mut Waits| !waits.over;
        let waited = (self.waits.1).wait_timeout_while(self.waits(), within, goes_on);
        waited.unwrap_or_else(PoisonError::into_inner).0.over
    }

    /// The writing thread. It ends when the line does.
    pub(crate) fn send_all(&self) {
        while let Some(next) = self.next() {
            if self.send(&next).is_err() {
                return self.cut();
            }
        }
        let _ = (&*self.to).write_all(&goodbye());
        self.cut();
    }

    fn next(&self) -> Option<Next> {
        let mut waits = self.waits();
        loop {
            if let Some(frame) = waits.other.pop_front() {
                return Some(Next::Frame(frame));
            }
            let first = waits.first.pop_front();
            if first.is_some() {
                return first.map(Next::Text);
            }
            if let Some(text) = waits.all.pop_front() {
                if !text.is_whole {
                    waits.behind -= text.len();
                }
                return Some(Next::Text(text));
            }
            if let Some(text) = waits.newest.take() {
                return Some(Next::Text(text));
            }
            if waits.ends {
                return None;
            }
            let woken = self.waits.1.wait(waits);
            waits = woken.unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn send(&self, next: &Next) -> io::Result<()> {
        let mut to = &*self.to;
        match next {
            Next::Frame(frame) => to.write_all(frame),
            Next::Text(text) => {
                to.write_all(&start(OpCode::Data(Data::Text), text.len()))?;
                to.write_all(&text.shared)?;
                to.write_all(&text.own)
            }
        }
    }
}

enum Next {
    Frame(Vec<u8>),
    Text(Text),
}

/// What comes before a message of this length.
fn start(code: OpCode, long: usize) -> Vec<u8> {
    let header = FrameHeader {
        opcode: code,
        ..FrameHeader::default()
    };
    let mut start = vec![];
    let written = header.format(long as u64, &mut start);
    written.expect("memory takes everything");
    start
}

/// The end of the conversation, as a WebSocket says it.
fn goodbye() -> Vec<u8> {
    start(OpCode::Control(Control::Close), 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A line that nobody reads from, and that nothing is sent on.
    fn unread() -> Line {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        Line::new(TcpStream::connect(listener.local_addr().unwrap()).unwrap())
    }

    fn long(bytes: usize) -> Text {
        Text::new(Arc::new(vec![b'x'; bytes]))
    }

    #[test]
    fn so_much_can_wait_and_no_more() {
        let line = unread();
        line.begin(long(MOST)); // the first things and whole songs don't count
        line.whole(long(2 * MOST));
        for _ in 0..8 {
            assert_eq!(line.say(long(MOST / 8)), Ok(()));
        }
        assert_eq!(line.say(long(1)), Err(TooMuch));
        // All of it goes but the first things, and then there's room again.
        assert_eq!(line.forget(), None);
        assert!(matches!(line.next(), Some(Next::Text(text)) if text.len() == MOST));
        line.whole(long(1));
        assert_eq!(line.say(long(MOST)), Ok(()));
        // What has been taken to be sent doesn't wait any more.
        assert!(matches!(line.next(), Some(Next::Text(text)) if text.is_whole));
        assert!(line.next().is_some());
        assert_eq!(line.say(long(MOST)), Ok(()));
    }

    #[test]
    fn it_says_which_answers_were_thrown_away() {
        let line = unread();
        line.whole(long(1).answering(Some(7)));
        line.say(long(1)).unwrap();
        line.say(long(1).answering(Some(9))).unwrap();
        assert_eq!(line.forget(), Some(7));
        assert_eq!(line.forget(), None);
    }

    #[test]
    fn only_the_newest_place_waits() {
        let line = unread();
        line.newest(long(1));
        line.newest(long(2));
        assert!(matches!(line.next(), Some(Next::Text(text)) if text.len() == 2));
        line.end();
        assert!(line.next().is_none());
    }

    #[test]
    fn once_its_cut_it_keeps_nothing() {
        let line = unread();
        line.say(long(1)).unwrap();
        line.cut();
        line.begin(long(1));
        line.say(long(1)).unwrap();
        assert!(line.next().is_none());
        assert!(line.is_over(Duration::ZERO));
    }
}
