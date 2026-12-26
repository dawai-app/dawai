//! How much memory recordings take, in one count that everything with a recording to keep asks: the reader, importing a file
//! and recording one. Asking for room and taking it is one step, so two can't both get the last of it.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Left and right, 4 bytes each.
pub const BYTES_A_FRAME: u64 = 8;

/// Cloning it gives the same count.
#[derive(Clone)]
pub struct Memory(Arc<Mutex<Count>>);

/// In bytes.
struct Count {
    limit: u64,
    /// Each recording by its file. Its slices are parts of it, so they take nothing.
    sounds: BTreeMap<String, u64>,
}

/// There's no room for one. In bytes: what it needs, and what the others use of what there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Full {
    pub needs: u64,
    pub used: u64,
    pub limit: u64,
}

impl Count {
    fn used(&self) -> u64 {
        self.sounds.values().copied().fold(0, u64::saturating_add)
    }
}

impl Memory {
    pub fn new(limit: u64) -> Memory {
        Memory(Arc::new(Mutex::new(Count {
            limit,
            sounds: BTreeMap::new(),
        })))
    }

    /// Nothing in it is half done if a thread that had it is gone.
    fn lock(&self) -> MutexGuard<'_, Count> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Room for this many frames. Asked before a file is read, from its length. It says whether
    /// that took any: a file that has its room already keeps it, and isn't counted twice.
    pub fn take(&self, file: &str, frames: u64) -> Result<bool, Full> {
        let mut count = self.lock();
        if count.sounds.contains_key(file) {
            return Ok(false);
        }
        let needs = frames.saturating_mul(BYTES_A_FRAME);
        let (used, limit) = (count.used(), count.limit);
        if used.saturating_add(needs) > limit {
            return Err(Full { needs, used, limit });
        }
        count.sounds.insert(file.into(), needs);
        Ok(true)
    }

    /// Whether there's room now. It takes none, so ask [`take`](Self::take) as well.
    pub fn has_room(&self, frames: u64) -> Result<(), Full> {
        let count = self.lock();
        let needs = frames.saturating_mul(BYTES_A_FRAME);
        let (used, limit) = (count.used(), count.limit);
        match used.saturating_add(needs) > limit {
            true => Err(Full { needs, used, limit }),
            false => Ok(()),
        }
    }

    pub fn give_back(&self, file: &str) {
        self.lock().sounds.remove(file);
    }

    pub fn used(&self) -> u64 {
        self.lock().used()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_is_taken_once_and_given_back() {
        let memory = Memory::new(8000);
        assert_eq!(memory.take("a.wav", 600), Ok(true));
        assert_eq!(memory.take("a.wav", 600), Ok(false));
        assert_eq!(memory.used(), 4800);
        let full = Full {
            needs: 401 * 8,
            used: 4800,
            limit: 8000,
        };
        // Another that has the same count.
        assert_eq!(memory.clone().take("b.wav", 401), Err(full));
        assert_eq!(memory.used(), 4800);
        assert_eq!(memory.take("c.wav", 400), Ok(true));
        memory.give_back("a.wav");
        assert_eq!(memory.used(), 3200);
        assert_eq!(memory.take("b.wav", 401), Ok(true));
    }

    #[test]
    fn a_length_that_cannot_be_is_refused() {
        let memory = Memory::new(8000);
        assert!(memory.take("a.wav", u64::MAX).is_err());
        assert_eq!(memory.used(), 0);
    }
}
