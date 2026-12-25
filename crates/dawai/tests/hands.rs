//! A person's hand on a fader whose track another one removes at a later bar (#1206). Until then it's heard, so it hears the hand.
//! And when the hand lets go, nothing gets louder: not then, nor when the removal lands, is cancelled or is undone.
use dawai::{Moves, OpenSong, test_song};
use link::Dawai;
use nodes as _; // so that this test program has them too
use song::{By, Id, Kind, Part, Record, Step, Value, Who};
use stage::{Act, Ask, KeepPress, Long, Taker, ToKeep, When, WhichBars};
use time::Ticks;

#[path = "common/echo.rs"]
mod echo;

/// At 91 beats a minute and 48,000 samples a second.
const BAR: usize = 4 * 48_000 * 60 / 91;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn person() -> Ask {
    Ask::person(by("p1"))
}

fn agent(when: When) -> Ask {
    Ask::agent(by("a1")).at(when)
}

/// The tune plays alone, as loud as it was written, and somebody has its fader.
struct Fader {
    open: OpenSong,
    track: Id,
    level: Id,
    /// As loud as it was before any hand.
    full: f32,
}

fn fader(prepare: impl FnOnce(&mut OpenSong)) -> Fader {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    prepare(&mut open);
    let records = open.stage().song().records();
    let is_tune = |(id, _): &(Id, &Record)| records.name(*id) == Some("Tune");
    let track = records.of(Kind::Track).find(is_tune).unwrap().0;
    let level = records.own_node(track, Part::Level).unwrap();
    let its = |(_, clip): &(Id, &Record)| clip.owner() == Some(track);
    let clip = records.of(Kind::Clip).find(its).unwrap().0;
    let lasts = Step::set(clip, "for", Value::Time(Ticks(40 * 4 * 960)));
    open.edit(vec![lasts], person()).unwrap();
    open.play().unwrap();
    let solo = vec![Act::Solo { track }];
    open.cue("solo", solo, person().at(When::Now)).unwrap();
    let mut fader = Fader {
        open,
        track,
        level,
        full: 0.0,
    };
    fader.plays(BAR);
    fader.full = fader.plays(BAR);
    assert!(fader.full > 0.1);
    fader
}

impl Fader {
    /// The loudest of it.
    fn plays(&mut self, samples: usize) -> f32 {
        let mut loudest = 0.0f32;
        let played = self.open.go_on(samples, |piece| {
            let all = piece.as_flattened().iter();
            loudest = all.fold(loudest, |most, x| x.abs().max(most));
        });
        played.unwrap();
        loudest
    }

    /// The loudest bar of two, from right now on.
    #[track_caller]
    fn is_quiet(&mut self) {
        let loudest = self.plays(2 * BAR);
        assert!(loudest < self.full / 20.0, "{loudest}, of {}", self.full);
    }

    fn is_removed_later(&mut self, bar: i64) -> u64 {
        let ask = agent(When::AtBar(bar));
        let asked = self.open.edit(vec![Step::Remove(self.track)], ask);
        let asked = asked.unwrap().unwrap();
        assert!(asked.waiting.is_some());
        asked.number
    }

    fn to(&self, db: f64) -> Step {
        Step::set(self.level, "set.level", db)
    }

    /// The hand moves there, and it has faded.
    fn turns(&mut self, db: f64) {
        let to = self.to(db);
        self.open.turns(to, person().in_group("drag")).unwrap();
        self.plays(BAR / 8);
    }

    /// Whether that's an edit.
    fn lets_go(&mut self, db: f64) -> bool {
        let to = self.to(db);
        let went = self.open.lets_go(to, person().in_group("drag"));
        went.unwrap().is_some()
    }

    fn is_held(&self) -> bool {
        let mut all = self.open.stage().settings().into_iter();
        all.any(|one| one.node == self.level && matches!(one.line.by, Taker::Hand { .. }))
    }

    fn stored(&self) -> Option<Value> {
        let records = self.open.stage().song().records();
        records.value(self.level, "set.level")
    }

    /// The one way back up.
    fn is_loud_once_given_back(&mut self) {
        let (node, setting) = (self.level, "level".to_string());
        let back = vec![Act::GiveBack { node, setting }];
        self.open.cue("back", back, person().at(When::Now)).unwrap();
        assert!(self.plays(2 * BAR) > 0.9 * self.full);
    }
}

#[test]
fn a_hand_comes_while_the_removal_waits_and_lets_go() {
    let mut fader = fader(|_| ());
    let removal = fader.is_removed_later(20);
    fader.turns(-40.0);
    fader.is_quiet();
    assert!(!fader.lets_go(-40.0), "there's nothing to edit");
    fader.is_quiet();
    // It's cancelled, and nothing jumps: the hand still has it, and the song's own is as it was.
    fader.open.cancel(removal, by("a1")).unwrap();
    fader.is_quiet();
    assert!(fader.is_held());
    assert_eq!(fader.stored(), Some(Value::Number(0.0)));
    fader.is_loud_once_given_back();
}

#[test]
fn the_removal_comes_under_a_hand() {
    let mut fader = fader(|_| ());
    fader.turns(-40.0);
    fader.is_removed_later(20);
    fader.is_quiet();
    fader.turns(-45.0);
    assert!(!fader.lets_go(-45.0));
    fader.is_quiet();
    fader.is_loud_once_given_back();
}

#[test]
fn a_removal_thats_cancelled_under_a_hand_leaves_one_edit() {
    let mut fader = fader(|_| ());
    fader.turns(-40.0);
    let removal = fader.is_removed_later(20);
    fader.turns(-45.0);
    fader.open.cancel(removal, by("a1")).unwrap();
    fader.is_quiet();
    assert!(fader.lets_go(-45.0));
    fader.is_quiet();
    assert_eq!(fader.stored(), Some(Value::Number(-45.0)));
}

/// Whether the hand lets go before the removal lands or after.
#[test]
fn a_removal_that_has_landed_and_is_undone_brings_the_hold_back() {
    for lets_go_first in [true, false] {
        let mut fader = fader(|_| ());
        fader.turns(-40.0);
        let removal = fader.is_removed_later(5);
        if lets_go_first {
            assert!(!fader.lets_go(-40.0));
        }
        fader.is_quiet();
        fader.plays(2 * BAR);
        assert!(fader.open.stage().sound().get(fader.track).is_none());
        if !lets_go_first {
            assert!(!fader.lets_go(-40.0));
        }
        fader.open.undo(removal, agent(When::Now)).unwrap();
        fader.is_quiet();
        assert!(fader.is_held());
        fader.is_loud_once_given_back();
    }
}

#[test]
fn giving_up_is_as_if_the_hand_had_never_been_there() {
    let mut fader = fader(|_| ());
    fader.is_removed_later(20);
    fader.turns(-40.0);
    let ask = person().in_group("drag");
    fader.open.gives_up(fader.level, "set.level", ask);
    assert!(!fader.is_held());
    assert!(fader.plays(2 * BAR) > 0.9 * fader.full);
}

/// The song is paused, and an echo rings on for long.
#[test]
fn what_rings_stays_down_too() {
    let mut fader = fader(|open| echo::add(open, 100.0));
    fader.is_removed_later(20);
    fader.open.pause().unwrap();
    fader.plays(BAR);
    let rings = fader.plays(BAR);
    assert!(rings > 0.01, "nothing rings: {rings}");
    fader.turns(-40.0);
    let quiet = fader.plays(BAR);
    assert!(quiet < rings / 20.0, "{quiet}, of {rings}");
    assert!(!fader.lets_go(-40.0));
    let after = fader.plays(2 * BAR);
    assert!(after < rings / 20.0, "{after}, of {rings}");
}

#[test]
fn keep_leaves_out_what_is_gone_from_the_song() {
    let mut fader = fader(|_| ());
    fader.is_removed_later(20);
    fader.turns(-40.0);
    assert!(!fader.lets_go(-40.0));
    // Something on another track, so that there's anything to keep.
    let records = fader.open.stage().song().records();
    let is_bass = |(id, _): &(Id, &Record)| records.name(*id) == Some("Bass");
    let bass = records.of(Kind::Track).find(is_bass).unwrap().0;
    let other = records.own_node(bass, Part::Level).unwrap();
    let ramp = Act::Ramp {
        node: other,
        setting: "level".into(),
        to: -20.0,
        over: Long::Bars(1),
    };
    let now = person().at(When::Now);
    fader.open.cue("ramp", vec![ramp], now).unwrap();
    fader.plays(4 * BAR);
    let press = KeepPress::New(ToKeep {
        bars: WhichBars::Last(2),
        moment: Dawai::playback(&fader.open).running,
        at: None,
    });
    let (keep, _) = fader.open.keep(&press, person()).unwrap();
    let kept: Vec<Id> = keep.moved.keys().map(|(node, _)| *node).collect();
    assert_eq!(kept, [other]);
    fader.is_quiet();
}
