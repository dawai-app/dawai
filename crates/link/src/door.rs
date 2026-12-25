//! Lets windows in. It only listens on this Mac, and only lets in who says the secret. A web page also has to be one that
//! dawai was started with.
use crate::files::{self, Announced, TakesFile};
use crate::line::Text;
use crate::{Line, VERSION, messages};
use serde_json::{Map, Value};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

/// How long somebody has to say hello.
const HELLO_WITHIN: Duration = Duration::from_secs(5);
/// The longest message, before the secret and after it. The second has room for tens of thousands of notes at once.
const FIRST: usize = 4 << 10;
const MOST: usize = 32 << 20;

/// Who's let in.
pub struct Door {
    /// New each time dawai starts.
    pub secret: String,
    /// The addresses of the web pages that may connect, such as `dawai://window`. See [`Door::allows`].
    pub pages: Vec<String>,
}

/// What comes in, for the thread that has the song. `line` says which connection it's from: a number that's never used
/// again.
pub enum Heard {
    /// Somebody said hello, with the right secret.
    Came {
        line: u64,
        to: Line,
        hello: Map<String, Value>,
    },
    /// The same, for the connection with what can be dropped.
    CameForPlaces {
        line: u64,
        to: Line,
        window: String,
    },
    /// The same, for a connection that brings a sound file. If it may come, what takes it in goes to `takes`. Otherwise `to` is
    /// told why not, and `takes` is dropped.
    CameWithFile {
        line: u64,
        to: Line,
        window: String,
        name: String,
        takes: Sender<Box<dyn TakesFile>>,
    },
    /// That file is in, and an edit can use it.
    HasRead {
        line: u64,
    },
    Asked {
        line: u64,
        ask: Map<String, Value>,
    },
    Gone {
        line: u64,
    },
}

impl Heard {
    /// Whether it's a person who wants the music to stop.
    pub fn wants_quiet(&self) -> bool {
        matches!(self, Heard::Asked { ask, .. } if wants_quiet(ask))
    }

    /// The emergency stop, which can't wait for anything. A Pause isn't: it never cuts what rings.
    pub fn is_emergency(&self) -> bool {
        matches!(self, Heard::Asked { ask, .. } if ask.get("is").is_some_and(|is| is == "silence"))
    }
}

pub(crate) fn wants_quiet(ask: &Map<String, Value>) -> bool {
    matches!(
        ask.get("is").and_then(Value::as_str),
        Some("silence" | "pause")
    )
}

impl Door {
    /// Whether an address can be one of `pages`. Any page can come as `null`, and any file as `file://`, so those can
    /// never be told apart from somebody else's.
    pub fn allows(page: &str) -> Result<(), String> {
        let name = page.split_once("://").map(|(_, name)| name);
        if name.is_none_or(|name| name.is_empty() || name.contains('/')) {
            return Err(format!(
                "\"{page}\" can't be a page's address. Give one such as dawai://window or http://127.0.0.1:5000"
            ));
        }
        Ok(())
    }

    fn lets_in(&self, request: &Request) -> bool {
        // Programs that aren't a browser don't say. They still need the secret.
        let mut pages = request.headers().get_all("origin").iter();
        pages.all(|page| self.pages.iter().any(|known| page == known.as_str()))
    }

    /// How long it takes says nothing about how much of it was right.
    fn knows(&self, secret: &str) -> bool {
        let (ours, theirs) = (self.secret.as_bytes(), secret.as_bytes());
        let differs = |all, (a, b): (&u8, &u8)| all | (a ^ b);
        !ours.is_empty()
            && ours.len() == theirs.len()
            && ours.iter().zip(theirs).fold(0, differs) == 0
    }
}

/// Starts letting windows in. What they say goes to `tell`, which returns at once and is called from several threads.
pub fn open(
    listener: TcpListener,
    door: Door,
    tell: impl Fn(Heard) + Send + Sync + 'static,
) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let (door, tell) = (Arc::new(door), Arc::new(tell));
    let let_in = move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Such as too many open files. Trying again at once would only keep the Mac busy.
                thread::sleep(Duration::from_millis(100));
                continue;
            };
            let (door, tell) = (door.clone(), tell.clone());
            let line = NEXT.fetch_add(1, Ordering::Relaxed);
            let talk = move || drop(talk(stream, line, &door, &*tell));
            // Without a thread it can't be answered, so it's closed. The window tries again.
            let _ = thread::Builder::new().name("window".into()).spawn(talk);
        }
    };
    let thread = thread::Builder::new().name("windows".into());
    thread.spawn(let_in).map(drop)
}

/// One connection, from beginning to end. An error only means that it's over.
fn talk(
    stream: TcpStream,
    line: u64,
    door: &Door,
    tell: &(dyn Fn(Heard) + Send + Sync),
) -> Result<(), Box<dyn std::error::Error>> {
    stream.set_read_timeout(Some(HELLO_WITHIN))?;
    stream.set_write_timeout(Some(HELLO_WITHIN))?;
    stream.set_nodelay(true)?;
    let to = Line::new(stream.try_clone()?);
    let reads = Reads {
        from: stream,
        line: None,
    };
    let check = |request: &Request, response: Response| {
        if door.lets_in(request) {
            return Ok(response);
        }
        let mut refused = ErrorResponse::new(Some("This page isn't dawai's window.\n".into()));
        *refused.status_mut() = StatusCode::FORBIDDEN;
        Err(refused)
    };
    let config = WebSocketConfig::default()
        .max_message_size(Some(FIRST))
        .max_frame_size(Some(FIRST));
    let mut socket = tungstenite::accept_hdr_with_config(reads, check, Some(config))
        .map_err(|e| e.to_string())?;

    let hello = next(&mut socket)?;
    let writes = to.clone();
    let writing = thread::Builder::new().name("to a window".into());
    writing.spawn(move || writes.send_all())?;
    let secret = hello.get("secret").and_then(Value::as_str);
    let says_hello = hello.get("is").and_then(Value::as_str) == Some("hello");
    let same = hello.get("version").and_then(Value::as_u64) == Some(VERSION);
    if !says_hello || !same || !secret.is_some_and(|secret| door.knows(secret)) {
        to.begin(Text::new(messages::no(says_hello && !same).into()));
        to.end();
        return Ok(());
    }
    // From here on, the one who writes is the other thread.
    socket.get_mut().line = Some(to.clone());
    // A window can be busy for a while. If it falls too far behind, the line sees to that.
    socket.get_mut().from.set_read_timeout(None)?;
    socket.get_mut().from.set_write_timeout(None)?;
    if let Some(file) = Announced::read(&hello) {
        match file {
            Ok(file) => return files::talk(socket, &to, line, file, tell),
            Err(why) => {
                to.cut();
                return Err(why.into());
            }
        }
    }
    socket.set_config(|config| {
        config.max_message_size = Some(MOST);
        config.max_frame_size = Some(MOST);
    });
    match hello.get("window").and_then(Value::as_str) {
        Some(window) => tell(Heard::CameForPlaces {
            line,
            to: to.clone(),
            window: window.into(),
        }),
        None => tell(Heard::Came {
            line,
            to: to.clone(),
            hello,
        }),
    }
    while let Ok(ask) = next(&mut socket) {
        tell(Heard::Asked { line, ask });
    }
    tell(Heard::Gone { line });
    to.cut();
    Ok(())
}

/// The next message. Whatever isn't one JSON object ends the connection: no window of ours says that.
fn next(socket: &mut WebSocket<Reads>) -> Result<Map<String, Value>, Box<dyn std::error::Error>> {
    loop {
        match socket.read()? {
            Message::Text(text) => return Ok(serde_json::from_str(&text)?),
            Message::Ping(_) | Message::Pong(_) => {}
            _ => return Err("it isn't a message".into()),
        }
    }
}

/// The reading side. What a WebSocket answers by itself, such as to a ping, goes through the line like everything else,
/// so that it's never in the middle of another message.
pub(crate) struct Reads {
    pub from: TcpStream,
    line: Option<Line>,
}

impl Read for Reads {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.from.read(to) {
                // Nothing is wrong. It happens on a socket with a time limit, such as when the computer sleeps.
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                read => return read,
            }
        }
    }
}

impl Write for Reads {
    fn write(&mut self, frames: &[u8]) -> io::Result<usize> {
        match &self.line {
            Some(line) => line.other(frames.into()),
            None => return self.from.write(frames),
        }
        Ok(frames.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.from.flush()
    }
}
