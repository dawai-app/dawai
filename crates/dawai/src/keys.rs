//! The key that lets agents in, as dawai keeps it, and a new one in its place when the person asks for that.
//!
//! The file has the key in its first line. If that's not the first one there was, a second line says why: `made` and when,
//! in milliseconds since 1970, or `damaged`. They're in one file so that a crash can't leave one without the other.
use crate::folder::Folder;
use crate::kept::Kept;
use link::Address;
use std::io;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use tools::{Key, Lock};

/// The file. The key stays the same until a person wants another, so that an agent's app has to be told only once.
pub const KEY: &str = "agents-key";

/// Makes and saves keys. Whoever has the song keeps it for the windows.
#[derive(Debug)]
pub struct Keys {
    kept: Kept,
    lock: Lock,
    port: u16,
    /// Two at once could leave one key on the disk and the other in the door.
    turn: Mutex<()>,
}

/// It never prints the key, because [`Key`] doesn't.
#[derive(Debug)]
struct Saved {
    key: Key,
    replaced: Option<Replaced>,
}

/// Why agents that knew the key before this one can't come in any more.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Replaced {
    Damaged,
    /// The person wanted another, then.
    Made(i64),
}

impl Saved {
    fn read(text: &str) -> Option<Saved> {
        let (key, more) = text.split_once('\n').unwrap_or((text, ""));
        let made = |text: &str| text.strip_prefix("made ")?.parse().ok();
        Some(Saved {
            key: Key::saved(key)?,
            replaced: match more.trim() {
                "damaged" => Some(Replaced::Damaged),
                more => made(more).map(Replaced::Made),
            },
        })
    }

    fn text(&self) -> String {
        let key = self.key.secret();
        match self.replaced {
            None => format!("{key}\n"),
            Some(Replaced::Damaged) => format!("{key}\ndamaged\n"),
            Some(Replaced::Made(at)) => format!("{key}\nmade {at}\n"),
        }
    }

    fn address(&self, port: u16) -> Address {
        let key = self.key.secret();
        Address {
            address: format!("http://127.0.0.1:{port}/mcp/{key}"),
            key: key.into(),
            was_damaged: self.replaced == Some(Replaced::Damaged),
            made: match self.replaced {
                Some(Replaced::Made(at)) => Some(at),
                _ => None,
            },
            instructions: tools::instructions(),
        }
    }
}

/// The key that's kept, or a new one if there's none that can be read. `port` is where agents connect. Also gives whether it had
/// to be made just now because the old one was damaged.
pub(crate) fn open(folder: &Folder, port: u16) -> Result<(Keys, Address, bool), String> {
    let couldnt = |what: &str, e: io::Error| format!("it couldn't {what}: {e}");
    let kept = folder.keeps(KEY);
    let there = kept
        .read()
        .map_err(|e| couldnt("read the key for agents", e))?;
    let is_there = there.is_some();
    let text = there.and_then(|there| String::from_utf8(there).ok());
    let (saved, is_damaged) = match text.as_deref().and_then(Saved::read) {
        Some(saved) => (saved, false),
        None => {
            let new = Saved {
                key: Key::new().map_err(|e| couldnt("make a key for agents", e))?,
                replaced: is_there.then_some(Replaced::Damaged),
            };
            kept.write(&new.text())
                .map_err(|e| couldnt("save the key for agents", e))?;
            (new, is_there)
        }
    };
    let at = saved.address(port);
    let keys = Keys {
        kept,
        lock: Lock::new(saved.key),
        port,
        turn: Mutex::new(()),
    };
    Ok((keys, at, is_damaged))
}

impl Keys {
    /// For the door.
    pub(crate) fn lock(&self) -> Lock {
        self.lock.clone()
    }

    /// Makes a new key. From when this returns, only that one lets agents in. After an error it's still the old one. It waits
    /// for the disk, so never on the song's thread.
    pub(crate) fn replace(&self) -> io::Result<Address> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = since.map_or(0, |since| since.as_millis() as i64);
        let new = Saved {
            key: Key::new()?,
            replaced: Some(Replaced::Made(now)),
        };
        let text = new.text();
        // On the disk first. The other way round, a key that can't be saved would lock everyone out at the next start.
        if let Err(e) = self.kept.write(&text) {
            // The very last step can fail when the new one is in place already. Then it's the one that counts after a restart,
            // so it has to count now too.
            let there = self.kept.read().ok().flatten();
            if there.is_none_or(|there| there != text.as_bytes()) {
                return Err(e);
            }
        }
        let at = new.address(self.port);
        self.lock.takes(new.key);
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_read_back_and_a_key_alone_is_one_nobody_replaced() {
        let key = Key::new().unwrap();
        let secret = key.secret().to_string();
        for replaced in [
            None,
            Some(Replaced::Damaged),
            Some(Replaced::Made(1_766_700_000_000)),
        ] {
            let saved = Saved {
                key: key.clone(),
                replaced,
            };
            let read = Saved::read(&saved.text());
            let read = read.expect("it's read");
            assert!(read.key.secret() == secret, "it's another key");
            assert_eq!(read.replaced, replaced);
            assert!(!format!("{saved:?}").contains(&secret), "it prints it");
        }
        // The key counts even if what's after it can't be read, or everyone would lose touch over that.
        let odd = Saved::read(&format!("{secret}\nmade yesterday\n"));
        let odd = odd.expect("it's read");
        assert!(odd.key.secret() == secret && odd.replaced.is_none());
        assert!(Saved::read("half a k\nmade 5\n").is_none());
    }
}
