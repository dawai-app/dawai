//! A window, as far as a test needs one: it says things and hears what comes back.
#![allow(dead_code)] // each test file uses some of it
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::Duration;
use tungstenite::client::{IntoClientRequest, client_with_config};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

/// Only a fault takes this long.
const LONG: Duration = Duration::from_secs(20);

pub struct Window {
    socket: WebSocket<Patient>,
    asks: u64,
    /// Whether it hears of the song's versions. They come whenever the disk has been looked at, which can be between any two
    /// other messages, so a test that isn't about them passes them by.
    pub hears_versions: bool,
}

/// Goes on reading after an interruption, as a browser does.
struct Patient(TcpStream);

impl Read for Patient {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.0.read(to) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                read => return read,
            }
        }
    }
}

impl Write for Patient {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Window {
    /// Connects without saying anything. `page`: the address of the web page it says it is.
    pub fn at(port: u16, page: Option<&str>) -> Result<Window, String> {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("it listens");
        stream.set_read_timeout(Some(LONG)).unwrap();
        stream.set_nodelay(true).unwrap();
        let mut request = format!("ws://127.0.0.1:{port}/")
            .into_client_request()
            .unwrap();
        if let Some(page) = page {
            request
                .headers_mut()
                .insert("origin", page.parse().unwrap());
        }
        // As much at once as a browser takes.
        let config = WebSocketConfig::default()
            .max_message_size(None)
            .max_frame_size(None);
        let connected = client_with_config(request, Patient(stream), Some(config));
        let (socket, _) = connected.map_err(|e| e.to_string())?;
        Ok(Window {
            socket,
            asks: 0,
            hears_versions: false,
        })
    }

    pub fn say(&mut self, message: &Value) {
        self.say_text(&message.to_string());
    }

    pub fn say_text(&mut self, text: &str) {
        let _ = self.socket.send(Message::text(text)); // it may have been closed
    }

    /// A piece of a file.
    pub fn say_bytes(&mut self, bytes: &[u8]) {
        let _ = self.socket.send(Message::binary(bytes.to_vec())); // it may have been closed
    }

    /// Says goodbye, as a browser does when its page closes the connection.
    pub fn close(&mut self) {
        let _ = self.socket.close(None);
    }

    /// The text of the next message, or nothing once it's closed.
    pub fn text(&mut self) -> Option<String> {
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => return Some(text.to_string()),
                Ok(Message::Ping(_) | Message::Pong(_)) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    panic!("nothing came")
                }
                _ => return None,
            }
        }
    }

    pub fn hear(&mut self) -> Option<Value> {
        loop {
            let text = self.text()?;
            let next: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
            if self.hears_versions || next["is"] != "versions" {
                return Some(next);
            }
        }
    }

    /// The next message, which has to be this.
    pub fn hears(&mut self, is: &str) -> Value {
        let next = self.hear().unwrap_or_else(|| panic!("closed, and no {is}"));
        assert_eq!(next["is"], is, "{next}");
        next
    }

    /// Says hello, and hears everything that comes first. Gives `hello` and `whole`.
    pub fn greet(&mut self, secret: &str, back: Option<Value>) -> (Value, Value) {
        let mut hello = json!({"is": "hello", "version": 1, "secret": secret});
        if let Some(back) = back {
            hello["back"] = back;
        }
        self.say(&hello);
        let hello = self.hears("hello");
        self.hears("nodes");
        (hello, self.hears("whole"))
    }

    /// Asks for something, and gives the number it has.
    pub fn asks(&mut self, mut what: Value) -> u64 {
        self.asks += 1;
        what["ask"] = self.asks.into();
        self.say(&what);
        self.asks
    }

    /// Everything up to the answer to this, which is last.
    pub fn until(&mut self, ask: u64) -> Vec<Value> {
        let mut all = vec![];
        loop {
            let next = self.hear().expect("it's answered");
            let answers = next["ask"] == ask || next["answer"]["ask"] == ask;
            all.push(next);
            if answers {
                return all;
            }
        }
    }

    /// Up to the answer to this, what's said about playing. The next bars may come before it: they're news of their own.
    pub fn plays(&mut self, ask: u64) -> Value {
        let mut all = self.until(ask).into_iter();
        all.find(|one| one["is"] == "playback")
            .expect("it's about playing")
    }

    /// Sends a ping, and waits for its answer. Nothing else may be on its way.
    pub fn ping(&mut self) {
        self.socket.send(Message::Ping("hi".into())).unwrap();
        let answer = self.socket.read().expect("it's answered");
        assert_eq!(answer, Message::Pong("hi".into()));
    }

    pub fn stream(&mut self) -> &mut TcpStream {
        &mut self.socket.get_mut().0
    }
}
