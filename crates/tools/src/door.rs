//! Where agents' apps connect: `http://127.0.0.1:<port>/mcp/<key>`. It only listens on this Mac, lets in whoever has the
//! key, and refuses web pages: a page that's open in a browser on this Mac can reach it too.
//! Only `GET /SKILL.md`, the instructions, needs no key: they're public, and say nothing about this Mac or the song.
//!
//! It's as much of HTTP as that needs: one request after another on a connection, each with its length given.
use crate::mcp::{Answer, Desk, Head};
use crate::{Agents, Ask, Bell, Lock, SKILL};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The most of each. A second is a long time on one computer.
const HEAD: usize = 16 << 10;
const BODY: usize = 4 << 20;
const HEADERS: usize = 100;
const CONNECTIONS: usize = 64;
const WRITE_WITHIN: Duration = Duration::from_secs(10);
/// How long a connection stays open with nothing on it.
const QUIET: Duration = Duration::from_secs(60);

pub struct Door {
    /// It can be given another key at any time.
    pub lock: Lock,
    pub agents: Agents,
    /// Has something done on the thread that has the song.
    pub ask: Ask,
    /// Whoever has the song rings it for each new change.
    pub bell: Bell,
    pub within: Within,
}

/// How long it waits for all of a request's head, and then for its message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Within {
    pub head: Duration,
    pub body: Duration,
}

impl Default for Within {
    fn default() -> Within {
        Within {
            head: Duration::from_secs(5),
            body: Duration::from_secs(10),
        }
    }
}

/// Starts letting agents in.
pub fn open(listener: TcpListener, door: Door) -> io::Result<()> {
    let room = Arc::new(Room {
        port: listener.local_addr()?.port(),
        lock: door.lock,
        desk: Desk {
            agents: door.agents,
            ask: door.ask,
            bell: door.bell,
        },
        within: door.within,
    });
    let let_in = move || {
        // Each connection has one of these while it lasts.
        let here = Arc::new(());
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Such as too many open files. Trying again at once would only keep the Mac busy.
                thread::sleep(Duration::from_millis(100));
                continue;
            };
            let (room, one) = (room.clone(), here.clone());
            let is_full = Arc::strong_count(&here) > CONNECTIONS + 1;
            if is_full {
                // Not on this thread for longer than it takes to hand over a few words.
                let _ = stream.set_nonblocking(true);
                let _ = write(
                    &stream,
                    &plain(503, "Too many connections at once. Try again."),
                    true,
                );
                continue;
            }
            let talk = move || {
                let _one = one;
                let _ = room.talk(stream); // an error only means that it's over
            };
            let _ = thread::Builder::new().name("agent".into()).spawn(talk);
        }
    };
    let thread = thread::Builder::new().name("agents".into());
    thread.spawn(let_in).map(drop)
}

struct Room {
    port: u16,
    lock: Lock,
    desk: Desk,
    within: Within,
}

/// The head of a request.
struct Request {
    method: String,
    path: String,
    /// In small letters.
    headers: Vec<(String, String)>,
}

/// What's sent back.
struct Reply {
    status: u16,
    is_json: bool,
    text: String,
}

impl Room {
    /// One connection, from beginning to end.
    fn talk(&self, stream: TcpStream) -> io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(WRITE_WITHIN))?;
        let mut reads = Reads {
            stream: &stream,
            read: vec![],
            within: self.within,
        };
        loop {
            // Nothing is said about a connection that closes between requests, or goes quiet.
            if reads.read.is_empty() && !reads.more(Instant::now() + QUIET)? {
                return Ok(());
            }
            // Until its reply is out.
            let busy = self.desk.bell.busy();
            let answer = self.next(&mut reads);
            let (reply, is_last) = match answer {
                Ok((reply, is_last)) => (reply, is_last),
                // What comes after it can't be told apart any more.
                Err(Stopped::Refused(reply)) => (reply, true),
                Err(Stopped::Gone) => return Ok(()),
            };
            write(&stream, &reply, is_last)?;
            drop(busy);
            if is_last {
                return finish(&stream);
            }
        }
    }

    /// Reads one request and works out the reply, and whether the connection ends after that.
    fn next(&self, reads: &mut Reads) -> Result<(Reply, bool), Stopped> {
        let request = reads.head()?;
        self.is_from_this_mac(&request)?;
        if request.method == "GET" && request.path == "/SKILL.md" {
            request.isnt_for_a_page()?;
            let reply = Reply {
                status: 200,
                is_json: false,
                text: SKILL.into(),
            };
            // The last, so nothing that came with it is taken for another request.
            return Ok((reply, true));
        }
        self.has_the_key(&request)?;
        if request.method != "POST" {
            // A `GET` would be for messages from dawai, and it has none.
            return Err(refused(405, "Only POST is answered here."));
        }
        let length = request.length()?;
        if request
            .one("expect")?
            .is_some_and(|expect| expect.eq_ignore_ascii_case("100-continue"))
        {
            let _ = (&mut &*reads.stream).write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        let body = reads.body(length)?;
        let header = |name| request.one(name).map(|value| value.map(String::from));
        let head = Head {
            version: header("mcp-protocol-version")?,
            method: header("mcp-method")?,
            name: header("mcp-name")?,
        };
        let Answer { status, body } = self.desk.answer(&head, &body, &|| is_there(reads.stream));
        let reply = Reply {
            status,
            is_json: body.is_some(),
            text: body.map(|body| body.to_string()).unwrap_or_default(),
        };
        let closes = |value: &str| {
            value
                .split(',')
                .any(|word| word.trim().eq_ignore_ascii_case("close"))
        };
        Ok((reply, request.all("connection").any(closes)))
    }

    /// Before anything it asks is read.
    fn is_from_this_mac(&self, request: &Request) -> Result<(), Stopped> {
        // A browser says which page a request is from. No agent's app has a page.
        if request.all("origin").next().is_some() {
            return Err(refused(403, "dawai doesn't answer web pages."));
        }
        // A page can also give a name of its own the address of this Mac. Its requests then have that name.
        let host = request.one("host")?.unwrap_or_default();
        let ours = ["127.0.0.1", "localhost"].map(|name| format!("{name}:{}", self.port));
        if !ours.iter().any(|name| host.eq_ignore_ascii_case(name)) {
            return Err(refused(
                403,
                "dawai only answers at 127.0.0.1, with its own port.",
            ));
        }
        Ok(())
    }

    fn has_the_key(&self, request: &Request) -> Result<(), Stopped> {
        let Some(key) = request.path.strip_prefix("/mcp/") else {
            return Err(refused(
                404,
                "Nothing is here. dawai's address for agents has /mcp/ and a key in it.",
            ));
        };
        // Not 401 or 403, which make some apps ask the person to sign in.
        if !self.lock.opens_for(key) {
            let text = "This isn't dawai's address any more, or it was copied wrong. Ask the person for the new one: it's under \"Connect an agent\" in dawai.";
            return Err(refused(410, text));
        }
        Ok(())
    }
}

/// Whether the other end is still there, for a request that takes long. One that has closed never reads its reply.
fn is_there(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return false;
    }
    let next = stream.peek(&mut [0]);
    let blocks = stream.set_nonblocking(false);
    let is_open = match next {
        Ok(many) => many > 0,
        Err(e) => matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
    };
    is_open && blocks.is_ok()
}

/// Why a request isn't answered by the tools.
enum Stopped {
    Refused(Reply),
    /// Nobody is there to tell.
    Gone,
}

fn refused(status: u16, text: &str) -> Stopped {
    Stopped::Refused(plain(status, text))
}

fn plain(status: u16, text: &str) -> Reply {
    Reply {
        status,
        is_json: false,
        text: format!("{text}\n"),
    }
}

impl Request {
    fn all<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> {
        self.headers
            .iter()
            .filter(move |(is, _)| is == name)
            .map(|(_, value)| value.as_str())
    }

    /// A page can ask for a picture or a script without an `Origin`. Browsers still say that a page wants it. `none` is a person
    /// who typed the address.
    fn isnt_for_a_page(&self) -> Result<(), Stopped> {
        match self.all("sec-fetch-site").all(|site| site == "none") {
            true => Ok(()),
            false => Err(refused(403, "dawai doesn't answer web pages.")),
        }
    }

    /// Two that differ could mean one thing here and another elsewhere.
    fn one<'a>(&'a self, name: &str) -> Result<Option<&'a str>, Stopped> {
        let mut all = self.all(name);
        let first = all.next();
        match all.next() {
            Some(_) => Err(refused(400, "A header is there twice.")),
            None => Ok(first),
        }
    }

    fn length(&self) -> Result<usize, Stopped> {
        if self.all("transfer-encoding").next().is_some() {
            return Err(refused(
                411,
                "Send the message whole, with its Content-Length.",
            ));
        }
        let Some(length) = self.one("content-length")? else {
            return Err(refused(411, "The Content-Length is missing."));
        };
        // `parse` would take a plus sign too.
        if length.is_empty() || !length.bytes().all(|c| c.is_ascii_digit()) {
            return Err(refused(400, "The Content-Length isn't a number."));
        }
        match length.parse() {
            Ok(length) if length <= BODY => Ok(length),
            _ => Err(refused(413, "The message is too long. The most is 4 MB.")),
        }
    }
}

/// What has come in on a connection, and isn't used yet.
struct Reads<'a> {
    stream: &'a TcpStream,
    read: Vec<u8>,
    within: Within,
}

impl Reads<'_> {
    /// Waits for more. False if none comes: it's closed, or it's too late.
    fn more(&mut self, until: Instant) -> io::Result<bool> {
        let mut piece = [0; 16 << 10];
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            self.stream.set_read_timeout(Some(left))?;
            match (&mut &*self.stream).read(&mut piece) {
                Ok(many) => {
                    self.read.extend_from_slice(&piece[..many]);
                    return Ok(many > 0);
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Ok(false);
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn head(&mut self) -> Result<Request, Stopped> {
        let until = Instant::now() + self.within.head;
        loop {
            if let Some((request, length)) = parsed(&self.read)? {
                self.read.drain(..length);
                return Ok(request);
            }
            if self.read.len() > HEAD {
                return Err(refused(431, "The head of the request is too long."));
            }
            self.wait(until)?;
        }
    }

    fn body(&mut self, length: usize) -> Result<Vec<u8>, Stopped> {
        let until = Instant::now() + self.within.body;
        while self.read.len() < length {
            self.wait(until)?;
        }
        let rest = self.read.split_off(length);
        Ok(std::mem::replace(&mut self.read, rest))
    }

    /// For more of a request that has begun.
    fn wait(&mut self, until: Instant) -> Result<(), Stopped> {
        match self.more(until) {
            Ok(true) => Ok(()),
            Ok(false) if Instant::now() >= until => {
                Err(refused(408, "The rest of the request didn't come."))
            }
            Ok(false) | Err(_) => Err(Stopped::Gone),
        }
    }
}

/// The head, and how long it is. Nothing if there's more to come.
fn parsed(read: &[u8]) -> Result<Option<(Request, usize)>, Stopped> {
    let mut headers = [httparse::EMPTY_HEADER; HEADERS];
    let mut request = httparse::Request::new(&mut headers);
    let wrong = || refused(400, "This isn't an HTTP request.");
    let length = match request.parse(read) {
        Ok(httparse::Status::Complete(length)) if length <= HEAD => length,
        Ok(httparse::Status::Complete(_)) => {
            return Err(refused(431, "The head of the request is too long."));
        }
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(httparse::Error::TooManyHeaders) => {
            return Err(refused(431, "The request has too many headers."));
        }
        Err(_) => return Err(wrong()),
    };
    let headers = request.headers.iter().map(|header| {
        let value = std::str::from_utf8(header.value).map_err(|_| wrong())?;
        Ok((header.name.to_ascii_lowercase(), value.trim().to_string()))
    });
    let headers = headers.collect::<Result<_, Stopped>>()?;
    let request = Request {
        method: request.method.unwrap_or_default().into(),
        path: request.path.unwrap_or_default().into(),
        headers,
    };
    Ok(Some((request, length)))
}

fn write(mut stream: &TcpStream, reply: &Reply, is_last: bool) -> io::Result<()> {
    let Reply {
        status,
        is_json,
        text,
    } = reply;
    let mut head = format!("HTTP/1.1 {status} {}\r\n", words_for(*status));
    if *status == 405 {
        head += "Allow: POST\r\n";
    }
    if !text.is_empty() {
        let is = if *is_json {
            "application/json"
        } else {
            "text/plain; charset=utf-8"
        };
        head += &format!("Content-Type: {is}\r\n");
    }
    head += &format!("Content-Length: {}\r\n", text.len());
    if is_last {
        head += "Connection: close\r\n";
    }
    // In one piece, so that the other end doesn't wait for the second.
    stream.write_all((head + "\r\n" + text).as_bytes())
}

fn words_for(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        410 => "Gone",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Service Unavailable",
    }
}

/// Closing while more is coming would throw away the reply before the other end has read it. So it's told that this is
/// the end, and what still comes is thrown away for a moment.
fn finish(mut stream: &TcpStream) -> io::Result<()> {
    stream.shutdown(Shutdown::Write)?;
    let until = Instant::now() + Duration::from_secs(1);
    let mut piece = [0; 16 << 10];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        stream.set_read_timeout(Some(left))?;
        if stream.read(&mut piece)? == 0 {
            return Ok(());
        }
    }
}
