//! How much memory recordings take, in one count that everything with a recording to keep asks: the reader, importing a file
//! and recording one. Asking for room and taking it is one step, so two can't both get the last of it.
//!
//! **What the song doesn't need any more is a spare.** It's kept here, and still counts, so an undo has it back at once. Only
//! when something else needs the room does it go: the one that has been a spare for longest first, and none that anything still
//! plays. Whoever needs the room frees it, on its own thread and never the song's. What only makes something quicker, such as a
//! note of a saved rack that was heard, goes before any of those: see [`Memory::remembers`].
use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Left and right, 4 bytes each.
pub const BYTES_A_FRAME: u64 = 8;

/// So long a spare that something still plays is waited for. A player that gets a new plan is done with the old one by then.
pub const LETS_GO: Duration = Duration::from_secs(2);

/// How long it waits before it asks again.
const MOMENT: Duration = Duration::from_millis(20);

/// Left and right.
type Sound = Arc<[[f32; 2]]>;

/// Cloning it gives the same count.
#[derive(Clone)]
pub struct Memory(Arc<Shared>);

struct Shared {
    /// For a moment only: the song's thread waits for this one. So no sound is freed while anyone has it.
    count: Mutex<Count>,
    /// Some that were going are gone, or spares may go again.
    changed: Condvar,
}

/// In bytes.
struct Count {
    limit: u64,
    /// Each recording by its file. Its slices are parts of it, so they take nothing.
    all: BTreeMap<String, One>,
    /// What's being freed right now, and still takes its room.
    going: u64,
    /// How many spares there have been.
    spares: u64,
    /// How many have asked that no spare goes for now.
    still: u32,
    /// The spares that have gone, and that the song hasn't been told of.
    went: Vec<String>,
    /// Someone needs the room of a spare that something still plays.
    is_wanted: bool,
}

struct One {
    bytes: u64,
    /// An edit that's still to come or a private try brings it in, so it doesn't go.
    held: bool,
    /// The song has it, or had it and has set it aside. So its room stays when whoever held it gives it up.
    is_asked: bool,
    spare: Option<Spare>,
}

struct Spare {
    rate: u32,
    sound: Sound,
    /// It was the so manieth. 0 is none of the song's, and goes first.
    since: u64,
}

impl One {
    fn may_go(&self) -> bool {
        self.spare.is_some() && !self.held
    }

    /// Nothing else has it. And nothing else can get it as long as the count is locked, because then only the count has it.
    fn is_free(&self) -> bool {
        let spare = self.spare.as_ref().filter(|_| !self.held);
        spare.is_some_and(|spare| Arc::strong_count(&spare.sound) == 1)
    }
}

/// There's no room for one. In bytes: what it needs, and what the others use of what there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Full {
    pub needs: u64,
    pub used: u64,
    pub limit: u64,
}

/// Why there's no room right now.
pub enum NoRoom {
    /// There will be, once this is done.
    Soon(Going),
    /// `later`: unless whatever still plays a spare lets go of it.
    Full { full: Full, later: bool },
}

/// Spares that have to be freed first. Or none, if others are doing that already.
pub struct Going {
    sounds: Vec<Sound>,
    bytes: u64,
    memory: Memory,
}

impl Going {
    /// This can take some 10 ms for a long recording. So never on the song's thread, nor with a lock that it waits for.
    pub fn makes_room(self) {
        let Shared { changed, .. } = &*self.memory.0;
        if self.sounds.is_empty() {
            let count = self.memory.lock();
            let is_busy = |count: &mut Count| count.going > 0 || count.still > 0;
            // Whoever waits asks again after this in any case.
            drop(changed.wait_timeout_while(count, MOMENT, is_busy));
            return;
        }
        // Only what is really free is counted as free.
        drop(self.sounds);
        self.memory.lock().going -= self.bytes;
        changed.notify_all();
    }
}

/// No spare goes as long as this is there.
pub struct Still(Memory);

impl Drop for Still {
    fn drop(&mut self) {
        self.0.lock().still -= 1;
        self.0.0.changed.notify_all();
    }
}

impl Count {
    fn used(&self) -> u64 {
        let all = self.all.values().map(|one| one.bytes);
        all.fold(self.going, u64::saturating_add)
    }

    /// Whether it fits beside what's used, without `gone` of that.
    fn fits(&self, needs: u64, gone: u64) -> bool {
        let stays = self.used().saturating_sub(gone);
        stays.saturating_add(needs) <= self.limit
    }

    /// What these spares take together.
    fn of(&self, which: impl Fn(&One) -> bool) -> u64 {
        let all = self.all.values().filter(|one| which(one));
        all.map(|one| one.bytes).fold(0, u64::saturating_add)
    }

    fn takes_out(&mut self, file: &str) -> Option<One> {
        let one = self.all.remove(file)?;
        if one.spare.as_ref().is_some_and(|spare| spare.since > 0) {
            self.went.push(file.into());
        }
        Some(one)
    }

    /// `Ok` if there's room once the spares that nothing plays are gone.
    fn could_have(&mut self, needs: u64) -> Result<(), (Full, bool)> {
        if self.fits(needs, self.going.saturating_add(self.of(One::is_free))) {
            return Ok(());
        }
        let later = self.fits(needs, self.going.saturating_add(self.of(One::may_go)));
        self.is_wanted |= later;
        let (used, limit) = (self.used(), self.limit);
        Err((Full { needs, used, limit }, later))
    }
}

impl Memory {
    pub fn new(limit: u64) -> Memory {
        let count = Count {
            limit,
            all: BTreeMap::new(),
            going: 0,
            spares: 0,
            still: 0,
            went: vec![],
            is_wanted: false,
        };
        Memory(Arc::new(Shared {
            count: Mutex::new(count),
            changed: Condvar::new(),
        }))
    }

    /// Nothing in it is half done if a thread that had it is gone.
    fn lock(&self) -> MutexGuard<'_, Count> {
        self.0.count.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Room for this many frames, if it's there at once. It says whether that took any: a file that has its room already keeps
    /// it, and isn't counted twice. If it's `held`, it stays until [`is_let_go`](Self::is_let_go), also if it's a spare.
    pub fn tries(&self, file: &str, frames: u64, held: bool) -> Result<bool, NoRoom> {
        let mut count = self.lock();
        if let Some(one) = count.all.get_mut(file) {
            one.held |= held;
            one.is_asked |= !held;
            return Ok(false);
        }
        let bytes = frames.saturating_mul(BYTES_A_FRAME);
        if count.fits(bytes, 0) {
            let one = One {
                bytes,
                held,
                is_asked: !held,
                spare: None,
            };
            count.all.insert(file.into(), one);
            return Ok(true);
        }
        let could = count.could_have(bytes);
        could.map_err(|(full, later)| NoRoom::Full { full, later })?;
        let mut going = Going {
            sounds: vec![],
            bytes: 0,
            memory: self.clone(),
        };
        if count.still == 0 {
            let free = count.all.iter().filter(|(_, one)| one.is_free());
            let free = free.filter_map(|(file, one)| Some((one.spare.as_ref()?.since, file)));
            let mut free: Vec<_> = free.map(|(since, file)| (since, file.clone())).collect();
            free.sort();
            for (_, file) in free {
                if count.fits(bytes, count.going) {
                    break;
                }
                let one = count.all.remove(&file);
                let Some((bytes, spare)) = one.and_then(|one| Some((one.bytes, one.spare?))) else {
                    continue;
                };
                going.sounds.push(spare.sound);
                going.bytes += bytes;
                count.going += bytes;
                if spare.since > 0 {
                    count.went.push(file);
                }
            }
        }
        Err(NoRoom::Soon(going))
    }

    /// Room for this many frames. Asked before a file is read, from its length. It frees what it has to, and waits
    /// [a while](LETS_GO) for spares that something still plays. The rest is as with [`tries`](Self::tries).
    pub fn take(&self, file: &str, frames: u64, held: bool) -> Result<bool, Full> {
        let ends = Instant::now() + LETS_GO;
        loop {
            match self.tries(file, frames, held) {
                Ok(took) => return Ok(took),
                Err(why) => why.goes_on(ends)?,
            }
        }
    }

    /// Whether there's room now, or would be without the spares. It takes none, so ask for it as well. It waits as long as
    /// [`take`](Self::take).
    pub fn has_room(&self, frames: u64) -> Result<(), Full> {
        let ends = Instant::now() + LETS_GO;
        loop {
            let could = self.could_have(frames.saturating_mul(BYTES_A_FRAME));
            match could {
                Ok(()) => return Ok(()),
                Err((full, later)) => NoRoom::Full { full, later }.goes_on(ends)?,
            }
        }
    }

    /// Whether so many bytes could be had now, without waiting.
    pub fn could_have(&self, needs: u64) -> Result<(), (Full, bool)> {
        self.lock().could_have(needs)
    }

    /// It's not in memory any more, or never was.
    pub fn give_back(&self, file: &str) {
        let one = self.lock().takes_out(file);
        // Not with the lock.
        drop(one);
    }

    /// No edit that's still to come holds this one now.
    pub fn is_let_go(&self, file: &str) {
        if let Some(one) = self.lock().all.get_mut(file) {
            one.held = false;
        }
    }

    /// Whoever held it took its room for that, and no edit has used it. So the room is free again, unless the song has read it itself
    /// since, or has it as a spare.
    pub fn is_given_up(&self, file: &str) {
        let one = {
            let mut count = self.lock();
            let is_asked = count.all.get(file).is_some_and(|one| one.is_asked);
            if is_asked {
                None
            } else {
                count.takes_out(file)
            }
        };
        drop(one);
    }

    /// This one has its room, and nothing needs it. It's the first to go, and the song isn't told.
    pub fn remembers(&self, file: &str, rate: u32, sound: Sound) {
        if let Some(one) = self.lock().all.get_mut(file) {
            let since = 0;
            one.spare = Some(Spare { rate, sound, since });
        }
    }

    // The rest is for the song's thread, and quick.

    /// Nothing in the song needs this one.
    pub fn sets_aside(&self, file: &str, rate: u32, sound: Sound) {
        let mut count = self.lock();
        count.spares += 1;
        let since = count.spares;
        let bytes = (sound.len() as u64).saturating_mul(BYTES_A_FRAME);
        let one = count.all.entry(file.into()).or_insert(One {
            bytes,
            held: false,
            is_asked: true,
            spare: None,
        });
        one.is_asked = true;
        one.spare = Some(Spare { rate, sound, since });
    }

    /// The sound of a spare, which stays one.
    pub fn spare(&self, file: &str) -> Option<(u32, Sound)> {
        let count = self.lock();
        let spare = count.all.get(file)?.spare.as_ref()?;
        Some((spare.rate, spare.sound.clone()))
    }

    /// The song needs it again. Nothing if it isn't a spare.
    pub fn takes_back(&self, file: &str) -> Option<(u32, Sound)> {
        let mut count = self.lock();
        let spare = count.all.get_mut(file)?.spare.take()?;
        Some((spare.rate, spare.sound))
    }

    /// From now on no spare goes, for as long as it's kept what this gives. And which have gone since this was last asked.
    pub fn stays_still(&self) -> (Still, Vec<String>) {
        let mut count = self.lock();
        count.still += 1;
        let went = mem::take(&mut count.went);
        (Still(self.clone()), went)
    }

    /// Whether anyone has needed the room of a spare that something still plays, since this was last asked.
    pub fn was_wanted(&self) -> bool {
        mem::take(&mut self.lock().is_wanted)
    }

    pub fn used(&self) -> u64 {
        self.lock().used()
    }

    /// How much there can be.
    pub fn limit(&self) -> u64 {
        self.lock().limit
    }
}

impl NoRoom {
    /// Does or waits for what makes room. It's an error if nothing does, or not until `ends`. Then ask again.
    pub fn goes_on(self, ends: Instant) -> Result<(), Full> {
        match self {
            NoRoom::Soon(going) => going.makes_room(),
            NoRoom::Full { later: true, .. } if Instant::now() < ends => std::thread::sleep(MOMENT),
            NoRoom::Full { full, .. } => return Err(full),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(frames: usize) -> Sound {
        vec![[0.5; 2]; frames].into()
    }

    /// One that was in the song and isn't needed any more. What it gives still plays it.
    fn spare(memory: &Memory, file: &str, frames: usize) -> Sound {
        assert_eq!(memory.take(file, frames as u64, false), Ok(true));
        let sound = sound(frames);
        memory.sets_aside(file, 48_000, sound.clone());
        sound
    }

    fn went(memory: &Memory) -> Vec<String> {
        memory.stays_still().1
    }

    #[test]
    fn room_is_taken_once_and_given_back() {
        let memory = Memory::new(8000);
        assert_eq!(memory.take("a.wav", 600, false), Ok(true));
        assert_eq!(memory.take("a.wav", 600, false), Ok(false));
        assert_eq!(memory.used(), 4800);
        let full = Full {
            needs: 401 * 8,
            used: 4800,
            limit: 8000,
        };
        // Another that has the same count.
        assert_eq!(memory.clone().take("b.wav", 401, false), Err(full.clone()));
        assert_eq!(memory.has_room(401), Err(full));
        assert_eq!(memory.used(), 4800);
        assert_eq!(memory.take("c.wav", 400, false), Ok(true));
        memory.give_back("a.wav");
        assert_eq!(memory.used(), 3200);
        assert_eq!(memory.take("b.wav", 401, false), Ok(true));
    }

    #[test]
    fn a_length_that_cannot_be_is_refused() {
        let memory = Memory::new(8000);
        assert!(memory.take("a.wav", u64::MAX, false).is_err());
        assert_eq!(memory.used(), 0);
    }

    #[test]
    fn spares_go_only_when_the_room_is_needed_and_the_oldest_first() {
        let memory = Memory::new(8000);
        for file in ["b.wav", "a.wav", "c.wav"] {
            drop(spare(&memory, file, 300));
        }
        // They count, and there's room for one more beside them.
        assert_eq!(memory.used(), 7200);
        assert_eq!(memory.take("d.wav", 100, false), Ok(true));
        assert!(went(&memory).is_empty());
        assert_eq!(memory.has_room(500), Ok(()));
        assert_eq!(memory.used(), 8000);
        assert_eq!(memory.take("e.wav", 500, false), Ok(true));
        assert_eq!(went(&memory), ["b.wav", "a.wav"]);
        assert!(went(&memory).is_empty(), "it's told once");
        assert_eq!(memory.used(), 2400 + 800 + 4000);
        // The third is still there.
        assert!(memory.takes_back("a.wav").is_none());
        let (rate, back) = memory.takes_back("c.wav").unwrap();
        assert_eq!((rate, back.len()), (48_000, 300));
        assert_eq!(memory.used(), 7200);
        // And now it's needed, so it doesn't go.
        assert!(memory.take("f.wav", 200, false).is_err());
    }

    #[test]
    fn what_is_only_remembered_goes_before_the_songs_own_and_the_song_isnt_told() {
        let memory = Memory::new(8000);
        drop(spare(&memory, "a.wav", 400));
        assert_eq!(memory.take("heard", 400, false), Ok(true));
        memory.remembers("heard", 48_000, sound(400));
        assert_eq!(memory.take("b.wav", 500, false), Ok(true));
        assert!(went(&memory).is_empty());
        assert_eq!(memory.used(), 3200 + 4000);
        assert!(memory.takes_back("heard").is_none());
        assert!(memory.takes_back("a.wav").is_some());
    }

    #[test]
    fn it_counts_until_it_is_really_gone() {
        let memory = Memory::new(8000);
        let gone = Arc::downgrade(&spare(&memory, "a.wav", 1000));
        let Err(NoRoom::Soon(going)) = memory.tries("b.wav", 1000, false) else {
            panic!("the spare has to go first");
        };
        assert!(gone.upgrade().is_some());
        assert_eq!(memory.used(), 8000);
        // Another that needs room meanwhile waits for the same.
        let Err(NoRoom::Soon(waits)) = memory.tries("c.wav", 1000, false) else {
            panic!("there's room soon");
        };
        waits.makes_room();
        assert_eq!(memory.used(), 8000);
        going.makes_room();
        assert!(gone.upgrade().is_none());
        assert_eq!(memory.used(), 0);
        assert_eq!(memory.take("b.wav", 1000, false), Ok(true));
    }

    #[test]
    fn what_something_still_plays_does_not_go() {
        let memory = Memory::new(8000);
        let plays = spare(&memory, "a.wav", 1000);
        let of_none = Memory::new(8000);
        assert!(!of_none.was_wanted());
        let Err(NoRoom::Full { full, later }) = memory.tries("b.wav", 1, false) else {
            panic!("something plays it");
        };
        assert!(later && full.used == 8000);
        assert!(memory.was_wanted() && !memory.was_wanted());
        assert!(went(&memory).is_empty());
        // Whoever has time waits for it.
        let (its, waits) = (memory.clone(), Instant::now());
        let taker = std::thread::spawn(move || its.take("b.wav", 1, false));
        std::thread::sleep(MOMENT * 5);
        assert_eq!(memory.used(), 8000);
        drop(plays);
        assert_eq!(taker.join().unwrap(), Ok(true));
        assert!(waits.elapsed() < LETS_GO);
        assert_eq!(went(&memory), ["a.wav"]);
        assert_eq!(memory.used(), 8);
        // And only for one that is a spare.
        let since = Instant::now();
        assert!(memory.take("c.wav", 1000, false).is_err());
        assert!(since.elapsed() < LETS_GO / 2);
    }

    #[test]
    fn one_that_an_edit_brings_in_again_does_not_go_until_that_is_given_up() {
        let memory = Memory::new(8000);
        drop(spare(&memory, "a.wav", 1000));
        // It has its room, so nothing is taken.
        assert_eq!(memory.take("a.wav", 1000, true), Ok(false));
        assert!(matches!(
            memory.tries("b.wav", 1, false),
            Err(NoRoom::Full { later: false, .. })
        ));
        assert!(memory.has_room(1).is_err());
        memory.is_let_go("a.wav");
        assert_eq!(memory.has_room(1), Ok(()));
        assert_eq!(memory.take("b.wav", 1, false), Ok(true));
        assert_eq!(went(&memory), ["a.wav"]);
    }

    /// A private try gives it up, and meanwhile an undo may have brought it back into the song, and another taken it out again.
    #[test]
    fn what_is_given_up_keeps_its_room_if_the_song_has_it_too() {
        for (reads, sets_aside) in [(false, false), (true, false), (true, true), (false, true)] {
            let memory = Memory::new(8000);
            assert_eq!(memory.take("a.wav", 600, true), Ok(true));
            if reads {
                assert_eq!(memory.take("a.wav", 600, false), Ok(false));
            }
            if sets_aside {
                memory.sets_aside("a.wav", 48_000, sound(600));
            }
            memory.is_let_go("a.wav");
            memory.is_given_up("a.wav");
            let is_the_songs = reads || sets_aside;
            assert_eq!(memory.used(), if is_the_songs { 4800 } else { 0 });
            assert_eq!(memory.spare("a.wav").is_some(), sets_aside);
        }
    }

    #[test]
    fn none_goes_while_the_song_changes() {
        let memory = Memory::new(8000);
        drop(spare(&memory, "a.wav", 1000));
        let (still, _) = memory.stays_still();
        let its = memory.clone();
        let taker = std::thread::spawn(move || its.take("b.wav", 1, false));
        std::thread::sleep(MOMENT * 5);
        assert!(!taker.is_finished());
        let back = memory.takes_back("a.wav");
        assert!(back.is_some());
        drop(still);
        assert!(taker.join().unwrap().is_err(), "the song needs it again");
    }
}
