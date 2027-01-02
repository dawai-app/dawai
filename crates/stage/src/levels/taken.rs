//! What the effects in an old sound's Notes boxes took away, such as a Filter. Their settings don't say, so it has to be measured:
//! the program plays the old sound with them and without, and [`Old`](super::Old) goes by the difference.
use super::heard::IN_STEP;
use super::{cables_to, highest_level, is};
use song::{Id, Kind, Records, Value};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// So many dB it counts as when it couldn't be measured: rather too quiet than too loud.
pub const NOT_MEASURED: f64 = 12.0;
/// And so many at most, or the new one would be as good as silent.
pub const MOST_TAKEN: f64 = 30.0;

/// What these do is counted from their settings, in `held_back`.
const TOLD: [&str; 2] = ["level", "drive"];

/// The Filters in the ready-made sounds that come from a file: name, kind, cutoff and resonance. They're part of how those
/// sound, so they don't count until somebody moves them. When one changes in `sounds/`, change it here too.
const IN_FILES: [(&str, &str, f64, f64); 4] = [
    ("Highs", "High", 1500.0, 10.0),
    ("Hat highs", "High", 7000.0, 10.0),
    ("Open hat highs", "High", 7000.0, 10.0),
    ("Band", "Band", 1600.0, 20.0),
];

/// Whether it's a [file's own Filter](IN_FILES), and as it came.
fn is_as_it_came(records: &Records, effect: Id) -> bool {
    let value = |field| records.value(effect, field);
    let number = |field| value(field).and_then(|value| value.number());
    let kind = value("set.kind");
    let kind = kind.as_ref().and_then(Value::text);
    let is_one = IN_FILES.iter().any(|(name, its, cutoff, resonance)| {
        records.name(effect) == Some(*name)
            && kind == Some(*its)
            && number("set.cutoff") == Some(*cutoff)
            && number("set.resonance") == Some(*resonance)
    });
    let moved = ["cutoff", "resonance", "kind"];
    let is_moved = [Kind::Curve, Kind::Player]
        .into_iter()
        .any(|kind| records.naming_of(effect, kind).next().is_some())
        || moved
            .iter()
            .any(|setting| !cables_to(records, effect, setting).is_empty());
    is_one && !is_moved
}

/// The effects that all sound of this source goes through in its box, and that don't tell what they take away.
pub(super) fn untold_of(records: &Records, source: Id) -> Vec<Id> {
    let mut all = song::goes_through_in_its_box(records, source);
    all.retain(|id| {
        let is_told = is(records, *id).is_none_or(|is| TOLD.contains(&&*is));
        !is_told && !is_as_it_came(records, *id)
    });
    all
}

/// The same for all of a track's sources that can be heard. With none there's nothing to measure.
pub fn untold(records: &Records, track: Id) -> Vec<Id> {
    let sources = song::heard_sources(records, track).into_iter();
    let sources = sources.filter(|source| {
        let is = is(records, *source).unwrap_or_default();
        highest_level(records, *source, &is).is_some()
    });
    let all: BTreeSet<Id> = sources
        .flat_map(|source| untold_of(records, source))
        .collect();
    all.into_iter().collect()
}

/// The effects on tracks, outside any box, that do more or less to a sound by how loud it is: all that aren't [`IN_STEP`], and the
/// Gate. They bring loud and quiet closer together, or further apart, so with them on nobody hears how much the ones in a box took
/// away. A new sound that gets to them as loud as the old one did also leaves them about as loud.
pub fn reacts_to_loudness(records: &Records) -> Vec<Id> {
    let all = records.of(Kind::Node).filter(|(_, node)| {
        let is = node.get("is").and_then(Value::text).unwrap_or_default();
        let info = records.nodes().get(is);
        let is_effect =
            info.is_some_and(|info| info.gives_sound && info.takes_sound() && !info.only_sends_on);
        let on_a_track = node.owner().is_some_and(|on| on.kind() == Kind::Track);
        let is_added = on_a_track && node.get("own").is_none();
        is_effect && is_added && (is == "gate" || !IN_STEP.contains(&is))
    });
    all.map(|(id, _)| id).collect()
}

/// What was measured, before a new sound comes in.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    /// The effects that were switched off for it, as [`untold`] gave them. With others there by now it's not worth anything.
    pub of: Vec<Id>,
    /// By how many dB the track is quieter with them. Nothing if that couldn't be measured.
    pub by: Option<f64>,
}

/// One that's being measured. Once this is gone, nobody wants it any more.
pub struct Measuring {
    of: Vec<Id>,
    told: Receiver<Option<f64>>,
    until: Instant,
    _wanted: Arc<()>,
}

/// For whoever measures it. If this goes without a word, it couldn't be measured.
pub struct Tells {
    tell: Sender<Option<f64>>,
    wanted: Weak<()>,
    until: Instant,
}

impl Measuring {
    /// After `until` it counts as not measured, whatever still comes.
    pub fn new(of: Vec<Id>, until: Instant) -> (Tells, Measuring) {
        let ((tell, told), wanted) = (channel(), Arc::new(()));
        let tells = Tells {
            tell,
            wanted: Arc::downgrade(&wanted),
            until,
        };
        let measuring = Measuring {
            of,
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
    pub fn waits(&self, most: Duration) -> Option<Measured> {
        let left = self.until.saturating_duration_since(Instant::now());
        let by = match self.told.recv_timeout(most.min(left)) {
            Ok(by) => by,
            Err(RecvTimeoutError::Timeout) if Instant::now() < self.until => return None,
            Err(_) => None,
        };
        let of = self.of.clone();
        Some(Measured { of, by })
    }
}

impl Tells {
    /// Whether it's still of any use.
    pub fn goes_on(&self) -> bool {
        self.wanted.strong_count() > 0 && Instant::now() < self.until
    }

    pub fn tell(self, by: Option<f64>) {
        let _ = self.tell.send(by); // nobody may want it any more
    }
}

#[test]
fn what_nobody_could_measure_is_told_so() {
    let soon = || Instant::now() + Duration::from_secs(600);
    let of = || vec![Id::SONG];
    let none = Some(Measured { of: of(), by: None });
    let (tells, measuring) = Measuring::new(of(), soon());
    assert!(tells.goes_on());
    assert_eq!(measuring.waits(Duration::ZERO), None);
    // A render that fails drops it.
    drop(tells);
    assert_eq!(measuring.waits(Duration::ZERO), none);
    let (tells, measuring) = Measuring::new(of(), soon());
    tells.tell(Some(3.0));
    let some = Measured {
        of: of(),
        by: Some(3.0),
    };
    assert_eq!(measuring.waits(Duration::ZERO), Some(some));
    // It's over after its time, and when nobody wants it.
    let (tells, measuring) = Measuring::new(of(), Instant::now());
    assert!(!tells.goes_on());
    assert_eq!(measuring.waits(Duration::ZERO), none);
    let (tells, measuring) = Measuring::new(of(), soon());
    drop(measuring);
    assert!(!tells.goes_on());
}
