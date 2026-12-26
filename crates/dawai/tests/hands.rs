//! A person's hand on something that an agent changes at a later bar: a fader whose track is removed (#1206), or a knob whose node is
//! swapped (#1228). Until then it's heard, so it hears the hand. And when the hand lets go, nothing gets louder: not then, nor when
//! what waits lands, is cancelled or is undone.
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
            fader.open.turns(hand.clone(), ask()).unwrap();
        }
        fader.is_removed_later(31);
        if moves {
            assert!(fader.open.turns(hand.clone(), ask()).is_err());
            let loudest = fader.plays(4 * BAR);
            assert!(loudest < 1.1 * full, "{loudest}, of {full}");
        }
        let _ = fader.open.lets_go(hand, ask());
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

/// Another node takes this one's place, and keeps the settings that it has too, as an agent's swap does.
fn swaps(open: &mut OpenSong, node: Id, is: &str, when: When) -> u64 {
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
        fader.open.turns(hand.clone(), ask()).unwrap();
        fader.plays(BAR / 8);
        fader.is_quiet();
        let swap = swaps(&mut fader.open, node.unwrap(), "filter", When::AtBar(12));
        assert_eq!(fader.open.lets_go(hand, ask()), Ok(None));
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
    fader.open.turns(to(200.0), ask()).unwrap();
    waits_for_a_room(&mut fader.open, node, vec![], When::AtBar(30));
    each_piece(&mut fader.open, 1);
    // An agent is told that it's wrong.
    let agents = fader.open.edit(vec![to(200.0)], agent(When::Now));
    assert!(agents.is_err());
    assert!(fader.open.lets_go(to(200.0), ask()).unwrap().is_some());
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
    fader.open.turns(to(200.0), ask()).unwrap();
    let sample = fader.open.make_steps(|song| song.new_id(Kind::Sample));
    let fields: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let with = vec![Step::make(sample, fields)];
    waits_for_a_room(&mut fader.open, node, with, When::AtBar(30));
    each_piece(&mut fader.open, 1);
    let went = fader.open.lets_go(to(200.0), ask()).unwrap().unwrap();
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
    let went = fader.open.lets_go(nonsense, person().in_group("drag"));
    assert!(went.is_err());
    fader.is_quiet();
    assert!(fader.is_held());
    assert_eq!(fader.stored(), Some(Value::Number(0.0)));
    fader.is_loud_once_given_back();
}

/// An agent's edit to the same number waits, so letting go there changes nothing in the song. What sounds still has the old one.
#[test]
fn letting_go_right_where_a_waiting_edit_goes_stays_there() {
    for is_cancelled in [true, false] {
        let mut fader = fader(|_| ());
        let to = fader.to(-40.0);
        let ask = agent(When::AtBar(20));
        let waits = fader.open.edit(vec![to], ask).unwrap().unwrap();
        assert!(waits.waiting.is_some());
        fader.turns(-40.0);
        fader.is_quiet();
        assert!(!fader.lets_go(-40.0));
        fader.is_quiet();
        // The same hand comes once more.
        fader.turns(-45.0);
        fader.turns(-40.0);
        assert!(!fader.lets_go(-40.0));
        fader.is_quiet();
        if is_cancelled {
            fader.open.cancel(waits.number, by("a1")).unwrap();
            fader.is_quiet();
            assert!(fader.is_held());
            fader.is_loud_once_given_back();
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

/// The room that waits has its tone at 500 Hz already, and that's the nearest to where the hand is.
#[test]
fn a_nearest_number_that_the_new_node_has_already_makes_no_jump() {
    let (mut fader, node) = through_an_echo(20_000.0);
    let to = |hz: f64| Step::set(node, "set.tone", hz);
    let ask = || person().in_group("drag");
    fader.open.turns(to(200.0), ask()).unwrap();
    waits_for_a_room(&mut fader.open, node, vec![to(500.0)], When::AtBar(30));
    each_piece(&mut fader.open, 1);
    fader.open.lets_go(to(200.0), ask()).unwrap();
    let [right, bright] = [500.0, 20_000.0].map(|tone| {
        let (mut other, _) = through_an_echo(tone);
        each_piece(&mut other.open, 1);
        each_piece(&mut other.open, 4)
    });
    never_jumps(&each_piece(&mut fader.open, 4), &right, &bright);
}
