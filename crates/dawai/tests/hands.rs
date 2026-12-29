//! A person's hand on something that an agent changes at a later bar: a fader whose track is removed (#1206), or a knob whose node is
//! swapped (#1228). Until then it's heard, so it hears the hand. And when the hand lets go, nothing gets louder: not then, nor when
//! what waits lands, is cancelled or is undone.
use dawai::{Moves, OpenSong, test_song};
use link::Dawai;
use nodes as _; // so that this test program has them too
use song::{By, Id, Kind, Part, Record, Step, Value, Who};
use stage::{Act, Ask, IsSet, KeepPress, Long, Mover, Next, Taker, ToKeep, When, WhichBars};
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
    // Also once that's gone, or the song would stop by itself.
    let end = Step::set(Id::SONG, "end", Ticks(80 * 4 * 960));
    open.edit(vec![lasts, end], person()).unwrap();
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
        self.open
            .turns(vec![to], person().in_group("drag"))
            .unwrap();
        self.plays(BAR / 8);
    }

    /// Whether that's an edit.
    fn lets_go(&mut self, db: f64) -> bool {
        let to = self.to(db);
        let went = self.open.lets_go(vec![to], person().in_group("drag"));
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

    /// The newest change is undone, over an agent's that waits for this bar to make it quiet.
    #[track_caller]
    fn undone_its_loud_until(&mut self, bar: i64) {
        let mut all = self.open.stage().song().since(0);
        let newest = all.next_back().unwrap().number;
        drop(all);
        self.open.undo(newest, person()).unwrap();
        self.plays(BAR / 8);
        assert!(self.plays(2 * BAR) > 0.9 * self.full);
        assert!(!self.is_held());
        for _ in 0..bar {
            self.plays(BAR);
        }
        self.is_quiet();
        assert!(self.open.stage().sound() == self.open.stage().song().records());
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
    fader
        .open
        .gives_up(vec![(fader.level, "set.level".into())], ask);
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

/// The tune goes through a drive, which waits to be swapped for a multiply, and then its track waits to be removed. A window shows
/// the multiply until it hears of that. 90 % of it would be 36 dB of the drive that's still heard.
#[test]
fn a_number_for_a_swap_that_waits_never_goes_to_what_sounds() {
    let swap = |open: &mut OpenSong, node: Id, is: &str, when: When| {
        let was = open.stage().song().records().get(node).unwrap();
        let stored = was.fields().map(|(field, _)| field.to_string());
        let stored = stored.filter(|field| field.starts_with("set."));
        let mut steps: Vec<Step> = stored.map(|field| Step::clear(node, field)).collect();
        steps.push(Step::set(node, "is", is));
        open.edit(steps, agent(when)).unwrap();
    };
    // The hand is there before the removal, or its first move comes just after, or it only lets go.
    for (before, moves) in [(true, true), (false, true), (false, false)] {
        let mut drive = None;
        let mut fader = fader(|open| {
            let records = open.stage().song().records();
            let mut all = records.of(Kind::Node);
            let of_tune = |id| {
                let track = records.track_of(id);
                track.and_then(|track| records.name(track)) == Some("Tune")
            };
            let filter =
                all.find(|(id, node)| node.get("is") == Some(&"filter".into()) && of_tune(*id));
            let filter = filter.unwrap().0;
            drop(all);
            swap(open, filter, "drive", When::Now);
            drive = Some(filter);
        });
        let drive = drive.unwrap();
        let full = fader.plays(4 * BAR);
        swap(&mut fader.open, drive, "multiply", When::AtBar(30));
        let hand = Step::set(drive, "set.amount", 90.0);
        let ask = || person().in_group("drag");
        if before {
            fader.open.turns(vec![hand.clone()], ask()).unwrap();
        }
        fader.is_removed_later(31);
        if moves {
            assert!(fader.open.turns(vec![hand.clone()], ask()).is_err());
            let loudest = fader.plays(4 * BAR);
            assert!(loudest < 1.1 * full, "{loudest}, of {full}");
        }
        let _ = fader.open.lets_go(vec![hand], ask());
        let loudest = fader.plays(4 * BAR);
        assert!(loudest < 1.1 * full, "{loudest}, of {full}");
        assert_eq!(fader.open.stage().settings(), []);
    }
}

/// The filter of the tune, which is what all of it goes through.
fn filter(open: &OpenSong) -> Id {
    let records = open.stage().song().records();
    let is_it = |(id, node): &(Id, &Record)| {
        let track = records.track_of(*id).and_then(|track| records.name(track));
        node.get("is") == Some(&"filter".into()) && track == Some("Tune")
    };
    records.of(Kind::Node).find(is_it).unwrap().0
}

/// A recording that isn't read yet. What comes with it waits for that.
fn kick(open: &mut OpenSong) -> Step {
    let sample = open.make_steps(|song| song.new_id(Kind::Sample));
    let fields: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    Step::make(sample, fields)
}

/// Another node takes this one's place, and keeps the settings that it has too, as an agent's swap does.
fn swaps(open: &mut OpenSong, node: Id, is: &str, when: When) -> u64 {
    swaps_with(open, node, is, vec![], when)
}

/// The same with something else.
fn swaps_with(open: &mut OpenSong, node: Id, is: &str, with: Vec<Step>, when: When) -> u64 {
    let records = open.stage().song().records();
    let new = records.nodes().get(is).unwrap();
    let was = records.get(node).unwrap();
    let stored = was.fields().map(|(field, _)| field.to_string());
    let isnt_there = |field: &String| {
        let setting = field.strip_prefix("set.");
        setting.is_some_and(|setting| new.setting(setting).is_none())
    };
    let stored = stored.filter(isnt_there);
    let mut steps: Vec<Step> = stored.map(|field| Step::clear(node, field)).collect();
    steps.push(Step::set(node, "is", is));
    steps.extend(with);
    open.edit(steps, agent(when)).unwrap().unwrap().number
}

/// The tune goes through a multiply that a hand has turned down, and a filter waits to take its place. That has no such setting.
#[test]
fn a_swap_for_a_node_without_that_setting_comes_under_a_hand() {
    for is_cancelled in [true, false] {
        let mut node = None;
        let mut fader = fader(|open| {
            let filter = filter(open);
            swaps(open, filter, "multiply", When::Now);
            node = Some(filter);
        });
        let hand = Step::set(node.unwrap(), "set.amount", 1.0);
        let ask = || person().in_group("drag");
        fader.open.turns(vec![hand.clone()], ask()).unwrap();
        fader.plays(BAR / 8);
        fader.is_quiet();
        let swap = swaps(&mut fader.open, node.unwrap(), "filter", When::AtBar(12));
        assert_eq!(fader.open.lets_go(vec![hand], ask()), Ok(None));
        fader.is_quiet();
        if is_cancelled {
            fader.open.cancel(swap, by("a1")).unwrap();
        } else {
            // It lands, and there's nothing to hold. Undone, there is again.
            fader.plays(10 * BAR);
            assert_eq!(fader.open.stage().settings(), []);
            assert!(fader.plays(2 * BAR) > fader.full / 10.0);
            fader.open.undo(swap, agent(When::Now)).unwrap();
            fader.plays(BAR / 8);
        }
        fader.is_quiet();
        assert_eq!(fader.open.stage().settings().len(), 1);
    }
}

/// The tune goes through a multiply that a hand has at 1 %. A drive waits to take its place, and there the amount is in dB.
struct Swapped {
    fader: Fader,
    node: Id,
    swap: u64,
}

fn a_drive_comes_under_a_hand(with: impl FnOnce(&mut OpenSong, Id) -> Vec<Step>) -> Swapped {
    let mut node = None;
    let mut fader = fader(|open| {
        let filter = filter(open);
        swaps(open, filter, "multiply", When::Now);
        node = Some(filter);
    });
    let node = node.unwrap();
    let hand = Step::set(node, "set.amount", 1.0);
    fader
        .open
        .turns(vec![hand], person().in_group("drag"))
        .unwrap();
    fader.plays(BAR / 8);
    fader.is_quiet();
    let with = with(&mut fader.open, node);
    let swap = swaps_with(&mut fader.open, node, "drive", with, When::AtBar(12));
    Swapped { fader, node, swap }
}

impl Swapped {
    fn to(&self, amount: f64) -> Step {
        Step::set(self.node, "set.amount", amount)
    }

    /// Whether that's an edit. The hand is off after it.
    fn lets_go(&mut self, amount: f64) -> bool {
        let to = self.to(amount);
        let went = self.fader.open.lets_go(vec![to], person().in_group("drag"));
        assert_eq!(self.fader.open.stage().hand_on(self.node, "amount"), None);
        went.unwrap().is_some()
    }

    /// The hand moves again, and the window shows the drive by now.
    fn turns(&mut self, db: f64) {
        let to = self.to(db);
        let ask = person().in_group("drag");
        self.fader.open.turns(vec![to], ask).unwrap();
        self.fader.is_quiet();
    }

    fn stored(&self) -> Option<Value> {
        let records = self.fader.open.stage().song().records();
        records.value(self.node, "set.amount")
    }

    /// The multiply still sounds, at the 1 % it was last heard at under the hand.
    #[track_caller]
    fn is_held(&mut self) {
        self.fader.is_quiet();
        let stage = self.fader.open.stage();
        let sounds = stage.sound().get(self.node).unwrap();
        assert_eq!(sounds.get("is"), Some(&"multiply".into()));
        let all = stage.settings();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].is, IsSet::Still(1.0.into()));
        assert!(!all[0].is_moving);
    }

    /// The drive is there, with its own amount, and nothing is held on it.
    #[track_caller]
    fn is_a_drive(&mut self, own: Option<Value>) {
        let stage = self.fader.open.stage();
        let sounds = stage.sound().get(self.node).unwrap();
        assert_eq!(sounds.get("is"), Some(&"drive".into()));
        assert_eq!(stage.sound().value(self.node, "set.amount"), own);
        assert_eq!(stage.settings(), []);
        assert!(self.fader.plays(2 * BAR) > self.fader.full / 10.0);
    }

    /// Whether the swap is cancelled now, or lands and is undone later, the multiply is where the hand left it.
    #[track_caller]
    fn stays_through(&mut self, is_cancelled: bool) {
        if is_cancelled {
            self.fader.open.cancel(self.swap, by("a1")).unwrap();
        } else {
            let own = self.stored();
            self.fader.plays(10 * BAR);
            self.is_a_drive(own);
            let undo = self.fader.open.undo(self.swap, agent(When::Now));
            undo.unwrap();
            self.fader.plays(BAR / 8);
        }
        self.is_held();
    }
}

#[test]
fn a_swap_to_another_unit_comes_under_a_hand_that_holds_still() {
    for is_cancelled in [true, false] {
        let mut it = a_drive_comes_under_a_hand(|_, _| vec![]);
        let own = it.stored();
        assert!(!it.lets_go(1.0), "1 % means nothing in dB");
        assert_eq!(it.stored(), own);
        it.is_held();
        it.stays_through(is_cancelled);
    }
}

/// Another multiply comes after the drive. Nobody has held that one, so it's as loud as it was made (#1469).
#[test]
fn a_hold_doesnt_come_back_with_a_third_node() {
    let mut it = a_drive_comes_under_a_hand(|_, _| vec![]);
    let own = it.stored();
    assert!(!it.lets_go(1.0));
    it.is_held();
    it.fader.plays(10 * BAR);
    it.is_a_drive(own.clone());
    let full = vec![it.to(100.0)];
    let third = swaps_with(&mut it.fader.open, it.node, "multiply", full, When::Now);
    it.fader.plays(BAR / 8);
    assert_eq!(it.fader.open.stage().settings(), []);
    assert!(it.fader.plays(2 * BAR) > 0.9 * it.fader.full);
    // Back by undo, the drive has its own amount still.
    it.fader.open.undo(third, person()).unwrap();
    it.fader.plays(BAR / 8);
    it.is_a_drive(own);
}

/// The hand has moved again, to a number for the drive, so that's an edit and brings the swap forward. But the swap comes with a
/// recording that's still being read.
#[test]
fn a_swap_to_another_unit_that_cant_land_yet_leaves_the_old_node_down() {
    let mut it = a_drive_comes_under_a_hand(|open, _| vec![kick(open)]);
    it.turns(6.0);
    assert!(it.lets_go(6.0));
    assert_eq!(it.stored(), Some(Value::Number(6.0)));
    it.is_held();
    let kick = vec![[0.5f32; 2]; 100];
    let open = &mut it.fader.open;
    open.loaded(vec![("kick.wav", 48_000, kick)]).unwrap();
    it.fader.plays(BAR / 8);
    it.is_a_drive(Some(Value::Number(6.0)));
}

/// The drive that waits has the hand's number already, so nothing brings it forward.
#[test]
fn a_swap_to_another_unit_with_the_hands_number_leaves_the_old_node_down() {
    for is_cancelled in [true, false] {
        let six = |_: &mut OpenSong, node: Id| vec![Step::set(node, "set.amount", 6.0)];
        let mut it = a_drive_comes_under_a_hand(six);
        it.turns(6.0);
        assert!(!it.lets_go(6.0), "there's nothing to edit");
        it.is_held();
        it.stays_through(is_cancelled);
    }
}

/// The window of a second person has only ever shown the drive, and then the swap is cancelled under their hand. The first one's
/// was still on the multiply.
#[test]
fn a_second_hand_that_came_for_the_new_node_takes_the_first_one_off() {
    let mut it = a_drive_comes_under_a_hand(|_, _| vec![]);
    let to = it.to(6.0);
    let second = || Ask::person(by("p2")).in_group("second");
    it.fader.open.turns(vec![to.clone()], second()).unwrap();
    it.fader.open.cancel(it.swap, by("a1")).unwrap();
    assert_eq!(it.fader.open.lets_go(vec![to], second()), Ok(None));
    assert!(!it.lets_go(1.0), "the second one took it");
    it.is_held();
}

/// How bright it is: all the steps from one sample to the next.
fn brightness(open: &mut OpenSong, samples: usize) -> f32 {
    let (mut last, mut all) = (0.0f32, 0.0);
    let played = open.go_on(samples, |piece| {
        for [left, _] in piece {
            all += (left - last).abs();
            last = *left;
        }
    });
    played.unwrap();
    all
}

/// The tune is heard only through an echo with this tone, in Hz.
fn through_an_echo(tone: f64) -> (Fader, Id) {
    let mut echo = None;
    let fader = fader(|open| {
        echo::add(open, 0.0);
        let filter = filter(open);
        let records = open.stage().song().records();
        let is_it = |(_, node): &(Id, &Record)| node.get("name") == Some(&"Echo".into());
        let node = records.of(Kind::Node).find(is_it).unwrap().0;
        let sets = vec![
            Step::set(node, "set.mix", 100.0),
            Step::set(node, "set.tone", tone),
            Step::set(filter, "set.cutoff", 20_000.0),
        ];
        open.edit(sets, person()).unwrap();
        echo = Some(node);
    });
    (fader, echo.unwrap())
}

/// The echo waits to be swapped for a room. It's `with` something else.
fn waits_for_a_room(open: &mut OpenSong, node: Id, mut with: Vec<Step>, when: When) {
    let has = ["set.time", "set.feedback", "set.sides", "set.motion"];
    let was = open.stage().song().records().get(node).unwrap();
    let there = has.into_iter().filter(|field| was.get(field).is_some());
    with.extend(there.map(|field| Step::clear(node, field)));
    with.push(Step::set(node, "is", "room"));
    open.edit(with, agent(when)).unwrap().unwrap();
}

/// How bright each sixteenth of a bar is.
fn each_piece(open: &mut OpenSong, bars: usize) -> Vec<f32> {
    let pieces = 0..16 * bars;
    pieces.map(|_| brightness(open, BAR / 16)).collect()
}

/// Never as bright as it would be from another tone, not even for a moment. `right` had 500 Hz from the start.
#[track_caller]
fn never_jumps(is: &[f32], right: &[f32], bright: &[f32]) {
    let told = format!("{is:?}\n{right:?}\n{bright:?}");
    let all = |of: &[f32]| of.iter().sum::<f32>();
    assert!(all(bright) > 1.2 * all(right), "nothing to hear: {told}");
    let near = 0.01 * right.iter().fold(0.0f32, |most, x| x.max(most));
    for (is, right) in is.iter().zip(right) {
        assert!(*is < 1.05 * right + near, "{told}");
    }
}

/// The hand has the echo's tone at 200 Hz, and a room's goes down to 500. So that's where it goes, and not back up to 20 kHz.
/// Letting go is an edit to the room, so the room comes forward, as for any edit by a person.
#[test]
fn a_swap_for_a_node_with_a_smaller_range_comes_under_a_hand() {
    let (mut fader, node) = through_an_echo(20_000.0);
    let to = |hz: f64| Step::set(node, "set.tone", hz);
    let ask = || person().in_group("drag");
    fader.open.turns(vec![to(200.0)], ask()).unwrap();
    waits_for_a_room(&mut fader.open, node, vec![], When::AtBar(30));
    each_piece(&mut fader.open, 1);
    // An agent is told that it's wrong.
    let agents = fader.open.edit(vec![to(200.0)], agent(When::Now));
    assert!(agents.is_err());
    assert!(
        fader
            .open
            .lets_go(vec![to(200.0)], ask())
            .unwrap()
            .is_some()
    );
    let records = fader.open.stage().song().records();
    assert_eq!(records.value(node, "set.tone"), Some(Value::Number(500.0)));
    let sounds = fader.open.stage().sound().get(node).unwrap();
    assert_eq!(sounds.get("is"), Some(&"room".into()));
    // Two that had their tone from the start, and are swapped at that same moment.
    let [right, bright] = [500.0, 20_000.0].map(|tone| {
        let (mut other, node) = through_an_echo(tone);
        each_piece(&mut other.open, 1);
        waits_for_a_room(&mut other.open, node, vec![], When::Now);
        each_piece(&mut other.open, 4)
    });
    never_jumps(&each_piece(&mut fader.open, 4), &right, &bright);
}

/// The same, but the swap comes with a recording that's still being read, so it can't come forward yet.
#[test]
fn a_swap_that_cant_land_yet_leaves_the_old_node_down() {
    let (mut fader, node) = through_an_echo(20_000.0);
    let to = |hz: f64| Step::set(node, "set.tone", hz);
    let ask = || person().in_group("drag");
    fader.open.turns(vec![to(200.0)], ask()).unwrap();
    let with = vec![kick(&mut fader.open)];
    waits_for_a_room(&mut fader.open, node, with, When::AtBar(30));
    each_piece(&mut fader.open, 1);
    let went = fader.open.lets_go(vec![to(200.0)], ask()).unwrap().unwrap();
    assert_eq!(went.landed, None, "it waits for the recording");
    let is_a = |fader: &Fader, is: &str| {
        let sounds = fader.open.stage().sound().get(node).unwrap();
        assert_eq!(sounds.get("is"), Some(&is.into()));
    };
    is_a(&fader, "echo");
    let mut others = [500.0, 20_000.0].map(|tone| {
        let (mut other, node) = through_an_echo(tone);
        each_piece(&mut other.open, 1);
        (other, node)
    });
    let is = each_piece(&mut fader.open, 2);
    let [right, bright] = others.each_mut().map(|one| each_piece(&mut one.0.open, 2));
    never_jumps(&is, &right, &bright);
    is_a(&fader, "echo");
    // It's read, and the room comes, with the number that the hand's edit has.
    let kick = vec![[0.5f32; 2]; 100];
    fader.open.loaded(vec![("kick.wav", 48_000, kick)]).unwrap();
    is_a(&fader, "room");
    let is = each_piece(&mut fader.open, 4);
    let [right, bright] = others.each_mut().map(|(other, node)| {
        waits_for_a_room(&mut other.open, *node, vec![], When::Now);
        each_piece(&mut other.open, 4)
    });
    never_jumps(&is, &right, &bright);
}

#[test]
fn a_number_past_the_end_of_the_range_becomes_that_end() {
    let mut fader = fader(|_| ());
    fader.turns(-500.0);
    fader.is_quiet();
    assert!(fader.lets_go(-500.0));
    fader.is_quiet();
    let stored = fader.stored().and_then(|value| value.number());
    assert!(stored.unwrap() < -40.0, "{stored:?}");
}

/// No window sends this. It stands for whatever nobody has thought of.
#[test]
fn an_edit_thats_refused_leaves_it_where_the_hand_was() {
    let mut fader = fader(|_| ());
    fader.turns(-40.0);
    let nonsense = fader.to(f64::NAN);
    let went = fader
        .open
        .lets_go(vec![nonsense], person().in_group("drag"));
    assert!(went.is_err());
    fader.is_quiet();
    assert!(fader.is_held());
    assert_eq!(fader.stored(), Some(Value::Number(0.0)));
    fader.is_loud_once_given_back();
}

/// An agent's edit to the same number waits, so the song has it already. Letting go there is a change all the same, and it's the
/// person's: undone, what was heard before is back, and the agent's waits again.
#[test]
fn letting_go_right_where_a_waiting_edit_goes_stays_there() {
    for is_undone in [true, false] {
        let mut fader = fader(|_| ());
        let to = fader.to(-40.0);
        let ask = agent(When::AtBar(20));
        let waits = fader.open.edit(vec![to], ask).unwrap().unwrap();
        assert!(waits.waiting.is_some());
        fader.turns(-40.0);
        fader.is_quiet();
        assert!(fader.lets_go(-40.0));
        fader.is_quiet();
        // The same hand comes once more. Nothing waits to set it now.
        fader.turns(-45.0);
        fader.turns(-40.0);
        assert!(!fader.lets_go(-40.0));
        fader.is_quiet();
        if is_undone {
            fader.undone_its_loud_until(20);
            continue;
        }
        // It lands, and the hold is over for good: what an agent sets next is heard.
        fader.plays(20 * BAR);
        fader.is_quiet();
        assert_eq!(fader.open.stage().settings(), []);
        let to = fader.to(0.0);
        fader.open.edit(vec![to], agent(When::Now)).unwrap();
        fader.plays(BAR / 8);
        assert!(fader.plays(2 * BAR) > 0.9 * fader.full);
    }
}

/// The same with a number that's typed, and no hand on the fader: a person's change doesn't wait for an agent's.
#[test]
fn typing_the_number_of_a_waiting_edit_is_heard_at_once() {
    for is_undone in [true, false] {
        let mut fader = fader(|_| ());
        let to = fader.to(-40.0);
        let ask = agent(When::AtBar(12));
        fader.open.edit(vec![to.clone()], ask).unwrap().unwrap();
        assert!(fader.plays(BAR) > 0.5 * fader.full);
        let typed = fader.open.edit(vec![to], person()).unwrap();
        assert!(typed.expect("it's a change").landed.is_some());
        fader.plays(BAR / 8);
        fader.is_quiet();
        assert!(!fader.is_held());
        if is_undone {
            fader.undone_its_loud_until(12);
        } else {
            fader.plays(12 * BAR);
            assert_eq!(fader.open.stage().settings(), []);
            fader.is_quiet();
        }
    }
}

/// What the song calls it. A cable has only how far it moves what it goes to.
fn field(id: Id, setting: &str) -> String {
    match id.kind() {
        Kind::Cable => setting.into(),
        _ => format!("set.{setting}"),
    }
}

/// Where a window begins with this setting: at what it's told is heard, or else at what the song has.
fn begins(open: &mut OpenSong, node: Id, setting: &str) -> f64 {
    let told = Dawai::moving(open).into_iter();
    let mut told = told.filter(|one| one.node == node && one.setting == setting);
    let song = open.stage().song().records();
    let stored = song.value(node, &field(node, setting));
    told.next()
        .map_or(stored.unwrap().number().unwrap(), |one| f64::from(one.is))
}

/// A song in which an agent's values for a setting wait, for bars 12 and 14, and the same song without. A person moves it by a small
/// step from where the window has it, and both have to be as loud from then on, also once those bars have come.
#[track_caller]
fn a_small_step_is_one(
    make: impl Fn() -> (Fader, Id),
    setting: &str,
    (is, waiting, step): (f64, &[f64], f64),
    paused: bool,
) {
    let about = format!("{setting} {is}, {step}, before {waiting:?}, paused: {paused}");
    let [(mut tried, node), (mut right, _)] = [make(), make()];
    let field = field(node, setting);
    let to = |x: f64| Step::set(node, field.clone(), x);
    for fader in [&mut tried, &mut right] {
        fader.open.edit(vec![to(is)], person()).unwrap();
        fader.plays(BAR);
    }
    for (bar, x) in [12, 14].into_iter().zip(waiting) {
        let asked = tried.open.edit(vec![to(*x)], agent(When::AtBar(bar)));
        assert!(asked.unwrap().unwrap().waiting.is_some());
    }
    let are_as_loud = |[tried, right]: [&mut Fader; 2], when: &str| {
        let (a, b) = (tried.plays(BAR), right.plays(BAR));
        assert!(b > 0.0001, "{about}, {when}: nothing is heard");
        assert!((a / b - 1.0).abs() < 0.001, "{about}, {when}: {a}, not {b}");
    };
    are_as_loud([&mut tried, &mut right], "before");
    let from = begins(&mut tried.open, node, setting);
    assert!((from - is).abs() < 0.001, "{about}: it begins at {from}");
    for fader in [&mut tried, &mut right] {
        let ask = || person().in_group("drag");
        if paused {
            fader.open.pause().unwrap();
        }
        if node.kind() == Kind::Cable {
            fader.open.edit(vec![to(from + step)], ask()).unwrap();
        } else {
            fader.open.turns(vec![to(from + step)], ask()).unwrap();
            fader
                .open
                .lets_go(vec![to(from + step)], ask())
                .unwrap()
                .unwrap();
        }
        if paused {
            fader.open.play().unwrap();
        }
    }
    for bar in 0..12 {
        are_as_loud([&mut tried, &mut right], &format!("{bar} bars on"));
    }
    assert_eq!(tried.open.stage().waiting(), [], "{about}");
    assert_eq!(Dawai::moving(&mut tried.open), [], "{about}");
}

/// Two pixels of a drag to the left, and an arrow key each way, on a level that an agent makes louder or quieter later (#1653).
#[test]
fn a_small_step_while_an_agents_level_waits_is_a_small_step_in_the_sound() {
    let level = || {
        let fader = fader(|_| ());
        let level = fader.level;
        (fader, level)
    };
    for (paused, step) in [(false, -1.29), (false, -0.66), (false, 0.66), (true, -0.66)] {
        a_small_step_is_one(level, "level", (-30.0, &[0.0], step), paused);
    }
    a_small_step_is_one(level, "level", (0.0, &[-20.0], -0.66), false);
    a_small_step_is_one(level, "level", (-30.0, &[0.0, -5.0], -0.66), false);
}

/// The same with another setting, which makes it duller and not only quieter.
#[test]
fn a_small_step_while_an_agents_cutoff_waits_is_a_small_step_in_the_sound() {
    let cutoff = || {
        let fader = fader(|_| ());
        let filter = filter(&fader.open);
        (fader, filter)
    };
    for (is, waits) in [(300.0, 9_000.0), (9_000.0, 300.0)] {
        a_small_step_is_one(cutoff, "cutoff", (is, &[waits], -10.0), false);
    }
}

/// An agent changes it twice, and both wait. Until each comes, what's heard is told, with the number of the one that comes next.
#[test]
fn what_is_heard_is_told_until_each_waiting_value_comes() {
    let mut fader = fader(|_| ());
    let level = fader.level;
    let waits = |fader: &mut Fader, db: f64, bar| {
        let to = fader.to(db);
        let asked = fader.open.edit(vec![to], agent(When::AtBar(bar)));
        asked.unwrap().unwrap().number
    };
    let first = waits(&mut fader, -20.0, 12);
    let second = waits(&mut fader, -5.0, 14);
    let told = |fader: &mut Fader| {
        let all = Dawai::moving(&mut fader.open).into_iter();
        all.map(|one| (one.node, one.is, one.by, one.next))
            .collect::<Vec<_>>()
    };
    let is = |db: f32, edit, to| {
        let next = Next { edit, to: Some(to) };
        (level, db, Some(Mover::Waits), Some(next))
    };
    // Two bars have been played.
    assert_eq!(told(&mut fader), [is(0.0, first, -20.0)]);
    fader.plays(10 * BAR);
    assert_eq!(told(&mut fader), [is(-20.0, second, -5.0)]);
    fader.plays(2 * BAR);
    assert_eq!(told(&mut fader), []);
    // The other way round the first has nothing left to do once the second is there, so that's the only one that's told.
    waits(&mut fader, -20.0, 24);
    let sooner = waits(&mut fader, -10.0, 20);
    assert_eq!(told(&mut fader), [is(-5.0, sooner, -10.0)]);
    fader.plays(8 * BAR);
    assert_eq!(told(&mut fader), []);
}

/// The room that waits has its tone at 500 Hz already, and that's the nearest to where the hand is.
#[test]
fn a_nearest_number_that_the_new_node_has_already_makes_no_jump() {
    let (mut fader, node) = through_an_echo(20_000.0);
    let to = |hz: f64| Step::set(node, "set.tone", hz);
    let ask = || person().in_group("drag");
    fader.open.turns(vec![to(200.0)], ask()).unwrap();
    waits_for_a_room(&mut fader.open, node, vec![to(500.0)], When::AtBar(30));
    each_piece(&mut fader.open, 1);
    fader.open.lets_go(vec![to(200.0)], ask()).unwrap();
    let [right, bright] = [500.0, 20_000.0].map(|tone| {
        let (mut other, _) = through_an_echo(tone);
        each_piece(&mut other.open, 1);
        each_piece(&mut other.open, 4)
    });
    never_jumps(&each_piece(&mut fader.open, 4), &right, &bright);
}

/// How loud it is against as it was written, in dB.
fn heard(fader: &mut Fader) -> f32 {
    fader.plays(BAR / 8); // so that it has settled
    let loud = fader.plays(BAR);
    20.0 * (loud / fader.full).log10()
}

/// Until the agent's bar, undoing one's own turn is as if it had never been there. A louder level doesn't come early, and nor does a
/// quieter one. And at its bar the agent's is heard after all.
#[test]
fn undo_gives_back_what_was_heard_while_an_agents_level_waits() {
    for (is, waits, hand) in [(-30.0, 0.0, -31.0), (0.0, -20.0, -1.0)] {
        for redoes in [false, true] {
            let about = format!("{is} dB, {waits} waits, a hand at {hand}, redone: {redoes}");
            let mut fader = fader(|_| ());
            let to = [fader.to(is), fader.to(waits)];
            let [first, later] = to;
            fader.open.edit(vec![first], person()).unwrap();
            let asked = fader.open.edit(vec![later], agent(When::AtBar(20)));
            let number = asked.unwrap().unwrap().number;
            let is_at = |fader: &mut Fader, db: f64, when: &str| {
                let heard = f64::from(heard(fader));
                assert!((heard - db).abs() < 0.1, "{about}, {when}: {heard}");
            };
            is_at(&mut fader, is, "before");
            fader.turns(hand);
            fader.lets_go(hand);
            is_at(&mut fader, hand, "the hand let go");
            let newest = |fader: &Fader| {
                let mut all = fader.open.stage().song().since(0);
                all.next_back().unwrap().number
            };
            for _ in 0..if redoes { 3 } else { 1 } {
                let last = newest(&fader);
                fader.open.undo(last, person()).unwrap();
                let undone = fader.stored() == Some(waits.into());
                is_at(
                    &mut fader,
                    if undone { is } else { hand },
                    "undone or redone",
                );
            }
            let told = Dawai::moving(&mut fader.open);
            let told: Vec<_> = told.into_iter().map(|one| (one.is, one.next)).collect();
            let next = Next {
                edit: number,
                to: Some(waits),
            };
            assert_eq!(told, [(is as f32, Some(next))], "{about}");
            fader.plays(20 * BAR);
            is_at(&mut fader, waits, "at the agent's bar");
        }
    }
}

/// What's undone while an older value still waits for bar 20.
#[derive(Clone, Copy, Debug)]
enum Undone {
    /// An agent's newer one that waits for bar 24, at the next bar.
    AtABar,
    /// The same, set in two steps that belong together, right now.
    Group,
    /// A person's turn. After it an agent's came for bar 24, and that was taken back at once.
    OverOneTakenBack,
}

/// Whatever is undone, the older value isn't heard before its bar, be it louder or quieter than what's heard (#1678).
#[test]
fn no_undo_brings_an_older_level_that_waits_forward() {
    for (is, waits, newer) in [(-30.0, 0.0, -10.0), (0.0, -30.0, -10.0)] {
        for undone in [Undone::AtABar, Undone::Group, Undone::OverOneTakenBack] {
            let mut fader = fader(|_| ());
            let does = |fader: &mut Fader, db: f64, ask: Ask| {
                let to = fader.to(db);
                fader.open.edit(vec![to], ask).unwrap().unwrap().number
            };
            does(&mut fader, is, person());
            does(&mut fader, waits, agent(When::AtBar(20)));
            let later = || agent(When::AtBar(24));
            let undo = |fader: &mut Fader, number, ask| {
                fader.open.undo(number, ask).unwrap();
            };
            match undone {
                Undone::AtABar => {
                    let last = does(&mut fader, newer, later());
                    undo(&mut fader, last, agent(When::Bar));
                }
                Undone::Group => {
                    does(&mut fader, newer, later().in_group("both"));
                    let last = does(&mut fader, newer - 5.0, later().in_group("both"));
                    undo(&mut fader, last, person());
                }
                Undone::OverOneTakenBack => {
                    let turned = does(&mut fader, is - 1.0, person());
                    let last = does(&mut fader, newer, later());
                    undo(&mut fader, last, person());
                    undo(&mut fader, turned, person());
                }
            }
            for (bars, db) in [(0, is), (4, is), (6, is), (12, waits)] {
                fader.plays(bars * BAR);
                let heard = f64::from(heard(&mut fader));
                let about = format!("{undone:?}, {is} dB, {waits} waits");
                assert!((heard - db).abs() < 0.1, "{about}: {heard}, not {db}");
            }
        }
    }
}

/// A person's undo waits for bar 16. Before that an agent's newer edit lands and is undone, and it set the same two things as an older
/// one that waits for bar 24. When the first undo lands, the level is what the song says, and stays there (#1715).
#[test]
fn an_undo_for_a_later_bar_never_leaves_an_old_level() {
    for (is, says) in [(0.0, -12.0), (-30.0, -12.0)] {
        let mut fader = fader(|_| ());
        let does = |fader: &mut Fader, db: f64, name: Option<&str>, ask: Ask| {
            let mut steps = vec![fader.to(db)];
            steps.extend(name.map(|name| Step::set(fader.track, "name", name)));
            fader.open.edit(steps, ask).unwrap().unwrap().number
        };
        let is_at = |fader: &mut Fader, db: f64, when: &str| {
            let heard = f64::from(heard(fader));
            let about = format!("{is} dB before, {when}");
            assert!((heard - db).abs() < 0.1, "{about}: {heard}, not {db}");
        };
        does(&mut fader, -20.0, None, person());
        does(&mut fader, is, None, person());
        does(&mut fader, says, Some("One"), agent(When::AtBar(24)));
        let turned = does(&mut fader, -13.0, None, person());
        let ask = person().at(When::AtBar(16));
        fader.open.undo(turned, ask).unwrap();
        let newer = does(&mut fader, -28.0, Some("Two"), agent(When::AtBar(8)));
        is_at(&mut fader, -13.0, "the person's turn");
        fader.plays(5 * BAR);
        is_at(&mut fader, -28.0, "the agent's newer one");
        fader.open.undo(newer, person()).unwrap();
        is_at(&mut fader, -13.0, "that is undone");
        fader.plays(6 * BAR);
        assert_eq!(fader.stored(), Some(says.into()));
        is_at(&mut fader, says, "the person's undo has landed");
        fader.plays(8 * BAR);
        is_at(&mut fader, says, "after all bars");
    }
}

/// An agent's level waits for bar 20 and is cancelled. Undo brings it back, and it's heard at bar 20 and not before.
#[test]
fn a_level_that_is_cancelled_and_brought_back_is_heard_at_its_bar() {
    for (is, waits) in [(-30.0, 0.0), (0.0, -20.0)] {
        let mut fader = fader(|_| ());
        let to = [fader.to(is), fader.to(waits)];
        let [first, later] = to;
        fader.open.edit(vec![first], person()).unwrap();
        let asked = fader.open.edit(vec![later], agent(When::AtBar(20)));
        let number = asked.unwrap().unwrap().number;
        let cancelled = fader.open.cancel(number, by("person")).unwrap();
        fader.open.undo(cancelled.undo.unwrap(), person()).unwrap();
        for (bars, db) in [(0, is), (10, is), (10, waits)] {
            fader.plays(bars * BAR);
            let heard = f64::from(heard(&mut fader));
            assert!((heard - db).abs() < 0.1, "{heard} dB, and not {db}");
        }
    }
}

/// The same for how far a macro moves a level.
#[test]
fn undo_gives_back_what_was_heard_while_a_cables_amount_waits() {
    let (mut fader, cable) = ridden();
    let before = heard(&mut fader);
    assert!(before < -20.0, "{before}");
    let amount = |to: f64| vec![Step::set(cable, "amount", to)];
    let later = agent(When::AtBar(20));
    fader.open.edit(amount(0.0), later).unwrap().unwrap();
    let turned = fader.open.edit(amount(-31.0), person()).unwrap().unwrap();
    heard(&mut fader);
    fader.open.undo(turned.number, person()).unwrap();
    let undone = heard(&mut fader);
    assert!((undone - before).abs() < 0.1, "{undone}, not {before}");
    fader.plays(20 * BAR);
    let landed = heard(&mut fader);
    assert!(landed.abs() < 0.1, "{landed}");
}

/// A small step on that from what's shown is a small step in the sound too, with a louder amount waiting and with a quieter one (#1668).
#[test]
fn a_small_step_while_a_cables_amount_waits_is_a_small_step_in_the_sound() {
    for (is, waits) in [(-30.0, 0.0), (-3.0, -20.0)] {
        a_small_step_is_one(ridden, "amount", (is, &[waits], -1.0), false);
    }
}

/// A macro that's up, with a cable that takes the level 30 dB down.
fn ridden() -> (Fader, Id) {
    let mut fader = fader(|_| ());
    let ids = [Kind::Node, Kind::Cable];
    let [knob, cable] = ids.map(|kind| fader.open.make_steps(|song| song.new_id(kind)));
    let (track, level) = (fader.track, fader.level);
    let makes = vec![
        Step::make(
            knob,
            [
                ("in", track.into()),
                ("is", "macro".into()),
                ("name", "Ride".into()),
                ("on", true.into()),
                ("set.value", 100.0.into()),
            ],
        ),
        Step::make(
            cable,
            [
                ("from", knob.into()),
                ("to", level.into()),
                ("into", "level".into()),
                ("amount", (-30.0).into()),
            ],
        ),
    ];
    fader.open.edit(makes, person()).unwrap();
    (fader, cable)
}

/// Its device is gone from the song and from what's heard, and the drag goes on without it.
#[test]
fn a_device_that_goes_drops_out_of_a_drag_of_several() {
    let mut fader = fader(|_| ());
    let records = fader.open.stage().song().records();
    let is_bass = |(id, _): &(Id, &Record)| records.name(*id) == Some("Bass");
    let bass = records.of(Kind::Track).find(is_bass).unwrap().0;
    let bass = records.own_node(bass, Part::Level).unwrap();
    let mute = records.own_node(fader.track, Part::Mute).unwrap();
    let both = |db: f64| vec![fader.to(db), Step::set(bass, "set.level", db)];
    let [first, second, third] = [-20.0, -25.0, -30.0].map(both);
    let drag = || person().in_group("drag");

    // Anything that's no number, and nothing moves.
    let mut wrong = first.clone();
    wrong.push(Step::set(mute, "set.mute", 1.0));
    assert!(fader.open.turns(wrong, drag()).is_err());
    assert!(!fader.is_held());

    fader.open.turns(first, drag()).unwrap();
    let gone = vec![Step::Remove(fader.track)];
    fader.open.edit(gone, person()).unwrap();
    fader.plays(BAR);
    fader.open.turns(second.clone(), drag()).unwrap();
    let only_gone = vec![second[0].clone()];
    let other = person().in_group("other");
    assert!(fader.open.turns(only_gone, other).is_err());
    let went = fader.open.lets_go(second, drag()).unwrap().unwrap();
    let song = fader.open.stage().song();
    assert_eq!(song.change(went.number).unwrap().facts.len(), 1);
    let is = song.records().value(bass, "set.level");
    assert_eq!(is, Some(Value::Number(-25.0)));
    // It was gone before this drag began.
    fader.open.turns(third.clone(), drag()).unwrap();
    assert!(fader.open.lets_go(third, drag()).unwrap().is_some());
}
