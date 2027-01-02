//! Another sound in a sound's place, as loud as that was: the program plays both where nobody hears them, and the new one gets its
//! level from that. This is what's asked, what comes of it and what it does to the song. The playing itself is the program's.
use super::{Old, cables_to_level, level_of};
use song::{Id, Kind, Record, Records, Step, Value};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// So many dB above its own level on a new track a new sound may begin, however quiet it was with the notes it was played with.
/// A slow one hardly gets going on short notes, and the first long one would be a shock.
pub const MOST_ABOVE: f64 = 12.0;

/// How loud a new sound begins in another's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fits {
    /// As its settings and the old one's say: see [`Old`](super::Old). Nobody could measure it.
    Reckoned,
    /// So many dB above its own levels on a new track, or below them. Both were played with the track's notes.
    AboveNew(f64),
    /// So many dB below what's reckoned as if no effect had taken anything away. The track has no notes yet, so both were played
    /// with a middle C. Nobody knows what will be played there, so it never goes up.
    BelowReckoned(f64),
}

impl Fits {
    /// What a new sound on this track is played at, to find the rest. Nothing if that's not worth playing: what's there is silent,
    /// or the track has no notes and the settings say it all.
    pub fn begins(records: &Records, track: Id) -> Option<Fits> {
        let old = Old::of(records, track, Fits::Reckoned);
        old.number?;
        let mut clips = records.naming_of(track, Kind::Clip);
        let has_notes = clips.any(|clip| records.naming_of(clip, Kind::Note).next().is_some());
        // Its code may give some.
        let has_player = records.naming_of(track, Kind::Player).next().is_some();
        match has_notes || has_player {
            true => Some(Fits::AboveNew(0.0)),
            false => old.is_a_guess.then_some(Fits::BelowReckoned(0.0)),
        }
    }

    /// The same once that's found.
    pub fn with(self, by: f64) -> Fits {
        match self {
            Fits::Reckoned => Fits::Reckoned,
            Fits::AboveNew(_) => Fits::AboveNew(by.min(MOST_ABOVE)),
            Fits::BelowReckoned(_) => Fits::BelowReckoned(by.min(0.0)),
        }
    }

    /// Whether it counts from the sound's own levels on a new track, and no longer from what the old one's settings say.
    pub fn is_from_new(self) -> bool {
        matches!(self, Fits::AboveNew(_))
    }

    pub fn by(self) -> f64 {
        match self {
            Fits::Reckoned => 0.0,
            Fits::AboveNew(by) | Fits::BelowReckoned(by) => by,
        }
    }
}

/// A swap that's to be measured.
pub struct ToFit {
    pub track: Id,
    /// The song with the old sound, and what puts the new one in its place, at what `begins` says.
    pub old: Records,
    pub steps: Vec<Step>,
    pub begins: Fits,
}

/// All that makes the sound of this track, but for what it plays. If it isn't the same once it's measured, that isn't worth
/// anything.
pub fn makes_its_sound(records: &Records, track: Id) -> Vec<(Id, Record)> {
    let mut all = BTreeSet::new();
    for node in records.naming_of(track, Kind::Node) {
        all.insert(node);
        all.extend(records.naming_of(node, Kind::Node));
    }
    for node in all.clone() {
        for kind in [Kind::Cable, Kind::Curve, Kind::Entry, Kind::Player] {
            all.extend(records.naming_of(node, kind));
        }
        for curve in records.naming_of(node, Kind::Curve) {
            all.extend(records.naming_of(curve, Kind::Point));
        }
    }
    let all = all.into_iter();
    all.filter_map(|id| Some((id, records.get(id)?.clone())))
        .collect()
}

/// The steps that turn all sources of this track up or down by as much, and by how many dB that is. Up, none of them gets past the
/// top of its range, or they'd no longer be as loud beside each other. It's for a sound that has just come, without any curves.
pub fn shifted(records: &Records, track: Id, by: f64) -> (Vec<Step>, f64) {
    let all = song::heard_sources(records, track).into_iter();
    let all = all.filter_map(|node| {
        let is = records.get(node)?.get("is").and_then(Value::text)?;
        let (start, low, high) = level_of(records, is)?;
        let set = records.value(node, "set.level");
        let set = set.and_then(|level| level.number()).unwrap_or(start);
        let mut lifts = cables_to_level(records, node);
        lifts.retain(|(_, amount)| *amount > 0.0);
        Some((node, set, (low, high), lifts))
    });
    let all: Vec<_> = all.collect();
    let rooms = all.iter().map(|(_, set, (_, high), lifts)| {
        high - set - lifts.iter().map(|(_, amount)| amount).sum::<f64>()
    });
    let room = rooms.fold(f64::INFINITY, f64::min).max(0.0);
    // In whole tenths, because agents are shown it. Down, so it's never louder, but a hair under a tenth is that tenth.
    let by = (by.min(room) * 10.0 + 1e-6).floor() / 10.0;
    // Without what adding leaves behind the tenths.
    let moved = |was: f64| ((was + by) * 1e6).round() / 1e6;
    let mut steps = vec![];
    if by == 0.0 {
        return (steps, by);
    }
    for (node, set, (low, high), lifts) in all {
        if set > low {
            steps.push(Step::set(node, "set.level", moved(set).clamp(low, high)));
            continue;
        }
        // It's off until something lifts it, so that lifts it more or less. More of one of them is enough.
        let few = if by > 0.0 { 1 } else { lifts.len() };
        for (cable, amount) in lifts.into_iter().take(few) {
            steps.push(Step::set(cable, "amount", moved(amount).max(0.0)));
        }
    }
    (steps, by)
}

/// One that's being measured. Once this is gone, nobody wants it any more.
pub struct Measuring {
    told: Receiver<Fits>,
    until: Instant,
    _wanted: Arc<()>,
}

/// For whoever measures it. If this goes without a word, it couldn't be measured.
pub struct Tells {
    tell: Sender<Fits>,
    wanted: Weak<()>,
    until: Instant,
}

impl Measuring {
    /// After `until` it counts as not measured, whatever still comes.
    pub fn new(until: Instant) -> (Tells, Measuring) {
        let ((tell, told), wanted) = (channel(), Arc::new(()));
        let tells = Tells {
            tell,
            wanted: Arc::downgrade(&wanted),
            until,
        };
        let measuring = Measuring {
            told,
            until,
            _wanted: wanted,
        };
        (tells, measuring)
    }

    pub fn until(&self) -> Instant {
        self.until
    }

    /// What came of it, waiting for that so long at most. Nothing if it may still come.
    pub fn waits(&self, most: Duration) -> Option<Fits> {
        let left = self.until.saturating_duration_since(Instant::now());
        match self.told.recv_timeout(most.min(left)) {
            Ok(fits) => Some(fits),
            Err(RecvTimeoutError::Timeout) if Instant::now() < self.until => None,
            Err(_) => Some(Fits::Reckoned),
        }
    }
}

impl Tells {
    /// Whether it's still of any use.
    pub fn goes_on(&self) -> bool {
        self.wanted.strong_count() > 0 && Instant::now() < self.until
    }

    /// Until when it is, at most.
    pub fn until(&self) -> Instant {
        self.until
    }

    pub fn tell(&self, fits: Fits) {
        let _ = self.tell.send(fits); // nobody may want it any more
    }
}

#[test]
fn what_nobody_could_measure_is_told_so() {
    let soon = || Instant::now() + Duration::from_secs(600);
    let none = Some(Fits::Reckoned);
    let (tells, measuring) = Measuring::new(soon());
    assert!(tells.goes_on());
    assert_eq!(measuring.waits(Duration::ZERO), None);
    // A render that fails drops it.
    drop(tells);
    assert_eq!(measuring.waits(Duration::ZERO), none);
    let (tells, measuring) = Measuring::new(soon());
    tells.tell(Fits::AboveNew(3.0));
    assert_eq!(measuring.waits(Duration::ZERO), Some(Fits::AboveNew(3.0)));
    // It's over after its time, and when nobody wants it.
    let (tells, measuring) = Measuring::new(Instant::now());
    assert!(!tells.goes_on());
    assert_eq!(measuring.waits(Duration::ZERO), none);
    let (tells, measuring) = Measuring::new(soon());
    drop(measuring);
    assert!(!tells.goes_on());
}

#[test]
fn it_ends_at_12_db_above_and_without_notes_never_above_what_is_reckoned() {
    assert_eq!(Fits::AboveNew(0.0).with(20.0), Fits::AboveNew(MOST_ABOVE));
    assert_eq!(Fits::AboveNew(0.0).with(-20.0), Fits::AboveNew(-20.0));
    assert_eq!(Fits::BelowReckoned(0.0).with(3.0), Fits::BelowReckoned(0.0));
    assert_eq!(
        Fits::BelowReckoned(0.0).with(-3.0),
        Fits::BelowReckoned(-3.0)
    );
}
