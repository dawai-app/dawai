use crate::random;
use std::sync::{Arc, PoisonError, RwLock};
use std::{fmt, io};

/// Random bytes in it.
const BYTES: usize = 16;

/// What an agent's app has to know to be let in. It's in the address, so it's as secret as that. It never prints itself,
/// so it can't end up in a log or an error by accident.
#[derive(Clone)]
pub struct Key(String);

impl Key {
    pub fn new() -> io::Result<Key> {
        random(BYTES).map(Key)
    }

    /// One that was saved. Nothing if it can't have been one.
    pub fn saved(text: &str) -> Option<Key> {
        let text = text.trim();
        let right = text.len() == 2 * BYTES && text.bytes().all(|c| c.is_ascii_hexdigit());
        right.then(|| Key(text.into()))
    }

    /// The key itself: to save it, or for the address that a person copies.
    pub fn secret(&self) -> &str {
        &self.0
    }

    /// How long it takes says nothing about how much of it was right.
    pub(crate) fn is(&self, other: &str) -> bool {
        let (ours, theirs) = (self.0.as_bytes(), other.as_bytes());
        let differs = |all, (a, b): (&u8, &u8)| all | (a ^ b);
        ours.len() == theirs.len() && ours.iter().zip(theirs).fold(0, differs) == 0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Key(not shown)")
    }
}

/// Holds the key that the door takes. Every copy is the same lock, so the door takes another key from the moment that one of
/// them is given it. What has been let in by then carries on.
#[derive(Clone, Debug)]
pub struct Lock(Arc<RwLock<Key>>);

impl Lock {
    pub fn new(key: Key) -> Lock {
        Lock(Arc::new(RwLock::new(key)))
    }

    /// Only this one from now on.
    pub fn takes(&self, key: Key) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = key;
    }

    pub(crate) fn opens_for(&self, key: &str) -> bool {
        let now = self.0.read().unwrap_or_else(PoisonError::into_inner);
        now.is(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_only_for_itself_and_never_prints_itself() {
        let (one, two) = (Key::new().unwrap(), Key::new().unwrap());
        let saved = Key::saved(&format!("{}\n", one.secret())).unwrap();
        assert!(one.is(saved.secret()) && !one.is(two.secret()));
        assert!(!one.is("") && !one.is(&one.secret()[1..]));
        let last = if one.secret().ends_with('0') {
            "1"
        } else {
            "0"
        };
        assert!(!one.is(&(one.secret()[..31].to_string() + last)));
        assert!(!format!("{one:?}").contains(one.secret()));
        let lock = Lock::new(one.clone());
        assert!(!format!("{lock:?}").contains(one.secret()));
        for wrong in ["", "abc", &"g".repeat(32), &"a".repeat(33)] {
            assert!(Key::saved(wrong).is_none());
        }
    }
}
