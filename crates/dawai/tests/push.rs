//! How far to turn up the limiter on Master to reach a loudness. A wrong push is suddenly loud.
use dawai::{Find, Moves, OpenSong, Push, Reach, What, first_song, test_song};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::Ask;
use std::time::{Duration, Instant};
use time::Ticks;

const BAR: i64 = 4 * 960;

/// The bass and the tune, turned far down: well under the limiter's ceiling.
fn quiet() -> OpenSong {
    turned_to(-30.0)
}

/// The same two with each track at that level.
fn turned_to(db: f64) -> OpenSong {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    let records = open.stage().song().records();
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let tracks = tracks.filter(|id| *id != Id::MAIN);
    let levels = tracks.map(|track| records.own_node(track, Part::Level).unwrap());
    let steps = levels.map(|level| Step::set(level, "set.level", db));
    let steps: Vec<Step> = steps.collect();
    edit(&mut open, steps);
    open
}

/// Drums and bass that the limiter turns down. A bar of it takes seconds to play, so it's for the full check.
fn drums() -> OpenSong {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, "Loud").unwrap();
    OpenSong::new(song, Moves::Steps)
}

fn edit(open: &mut OpenSong, steps: Vec<Step>) {
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
}

fn bar(number: i64) -> What {
    What::Bars {
        from: Ticks((number - 1) * BAR),
        to: Ticks(number * BAR),
        tracks: vec![],
        only_these: false,
        launched: vec![],
        given: None,
    }
}

/// The first quarter bar, which is quick: nothing is played before it.
fn short() -> What {
    What::Bars {
        from: Ticks(0),
        to: Ticks(BAR / 4),
        tracks: vec![],
        only_these: false,
        launched: vec![],
        given: None,
    }
}

/// What `hear` says of it.
fn loudness(open: &OpenSong, what: What) -> Option<f64> {
    let from = match what {
        What::Bars { from, .. } => from,
        _ => Ticks(0),
    };
    tools::loudness(&mut open.to_hear(what).begin().unwrap(), from).unwrap()
}

fn limiter(open: &OpenSong) -> Option<(Id, &'static str)> {
    open.stage().song().records().final_mix_louder()
}

fn push_of(open: &OpenSong) -> f64 {
    let records = open.stage().song().records();
    let push = records.value(limiter(open).unwrap().0, "set.push");
    push.and_then(|x| x.number()).unwrap()
}

fn plenty() -> Instant {
    Instant::now() + Duration::from_secs(600)
}

fn find_push(
    open: &OpenSong,
    what: What,
    limiter: (Id, &'static str),
    aim: f64,
    now: Option<f64>,
    done_by: Instant,
) -> Push {
    let find = Find {
        limiter,
        aim,
        now,
        done_by,
        is_wanted: &|| true,
    };
    open.to_hear(what).find_push(&find).unwrap()
}

fn find(open: &OpenSong, what: What, aim: f64, now: f64) -> (f64, f64, Reach) {
    let limiter = limiter(open).unwrap();
    let found = find_push(open, what, limiter, aim, Some(now), plenty());
    match found {
        Push::Found {
            push,
            loudness,
            how,
        } => (push, loudness, how),
        other => panic!("it found {other:?}"),
    }
}

/// Sets that push, as whoever was told it would, and measures the bar again.
fn heard_with(open: &mut OpenSong, what: What, push: f64) -> f64 {
    let limiter = limiter(open).unwrap().0;
    edit(open, vec![Step::set(limiter, "set.push", push)]);
    loudness(open, what).unwrap()
}

fn what_was_heard_is_what_it_gives(mut open: OpenSong, what: fn() -> What) {
    let now = loudness(&open, what()).unwrap();
    let aim = now + 2.0;
    let before = open.stage().song().records().clone();
    let changes = open.stage().song().since(0).count();
    let (push, heard, how) = find(&open, what(), aim, now);
    assert!(before == *open.stage().song().records());
    assert_eq!(open.stage().song().since(0).count(), changes);

    assert_eq!(how, Reach::Reached, "{push} gives {heard}, not {aim}");
    assert_eq!(push, (push * 10.0).round() / 10.0, "it's in tenths");
    // The limiter takes some of it back.
    assert!(push - push_of(&open) > 2.05, "{push}");
    let again = heard_with(&mut open, what(), push);
    assert_eq!(again, heard);
    assert!((again - aim).abs() <= 0.1);
}

#[test]
fn the_push_it_gives_is_the_one_that_was_heard() {
    // Turned up and pushed, so that the limiter is already turning it down.
    let mut open = turned_to(6.0);
    let limiter = limiter(&open).unwrap().0;
    edit(&mut open, vec![Step::set(limiter, "set.push", 6.0)]);
    what_was_heard_is_what_it_gives(open, short);
}

#[test]
#[ignore = "in full: it takes seconds"]
fn the_push_it_gives_on_drums_is_the_one_that_was_heard_in_full() {
    what_was_heard_is_what_it_gives(drums(), || bar(17));
}

#[test]
fn well_under_the_ceiling_the_push_is_the_difference() {
    let open = quiet();
    let now = loudness(&open, short()).unwrap();
    for difference in [6.0, -6.0] {
        let (push, _, how) = find(&open, short(), now + difference, now);
        assert_eq!((push, how), (push_of(&open) + difference, Reach::Reached));
    }
}

fn it_stops_at_the_end_of_the_range(mut open: OpenSong, what: fn() -> What, ends: &[(f64, f64)]) {
    for &(aim, end) in ends {
        let now = loudness(&open, what()).unwrap();
        let (push, heard, how) = find(&open, what(), aim, now);
        assert_eq!((push, how), (end, Reach::CantReach));
        assert_eq!(heard_with(&mut open, what(), push), heard);
    }
}

#[test]
fn out_of_reach_it_gives_the_closest_and_stays_in_the_settings_range() {
    // Only the loud end here, which is the one that could hurt.
    it_stops_at_the_end_of_the_range(turned_to(0.0), short, &[(0.0, 24.0)]);
}

#[test]
#[ignore = "in full: it takes seconds"]
fn out_of_reach_on_drums_it_stays_in_the_settings_range_in_full() {
    let both = [(0.0, 24.0), (-60.0, -12.0)];
    it_stops_at_the_end_of_the_range(drums(), || bar(17), &both);
}

#[test]
fn silence_and_no_time_give_no_number() {
    let mut open = quiet();
    let limiter = limiter(&open).unwrap();
    let now = loudness(&open, short());
    let late = find_push(&open, short(), limiter, -9.0, now, Instant::now());
    assert_eq!(late, Push::OutOfTime);

    let level = open
        .stage()
        .song()
        .records()
        .own_node(Id::MAIN, Part::Level);
    edit(
        &mut open,
        vec![Step::set(level.unwrap(), "set.level", -60.0)],
    );
    let now = loudness(&open, short());
    assert_eq!(now, None, "almost silent");
    let found = find_push(&open, short(), limiter, -9.0, now, plenty());
    assert_eq!(found, Push::Nothing);
}

/// Puts a node on Master between this one and where its sound goes.
fn after(open: &mut OpenSong, this: Id, is: &str, name: &str) -> Id {
    let (node, cable) = open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let records = open.stage().song().records();
    let from_it = |id: &Id| records.value(*id, "from") == Some(this.into());
    let old = records.naming_of(this, Kind::Cable).find(from_it).unwrap();
    let to = records.value(old, "to").unwrap();
    let steps = vec![
        made(node, is, name),
        Step::set(old, "to", node),
        Step::set(old, "into", "sound"),
        joined(cable, node, to, "sound"),
    ];
    edit(open, steps);
    node
}

fn made(node: Id, is: &str, name: &str) -> Step {
    let fields: [(&str, Value); 4] = [
        ("in", Id::MAIN.into()),
        ("is", is.into()),
        ("name", name.into()),
        ("on", true.into()),
    ];
    Step::make(node, fields)
}

fn joined(cable: Id, from: Id, to: impl Into<Value>, into: &str) -> Step {
    let fields: [(&str, Value); 3] = [
        ("from", from.into()),
        ("to", to.into()),
        ("into", into.into()),
    ];
    Step::make(cable, fields)
}

/// A new node on Master whose sound also goes into that.
fn beside(open: &mut OpenSong, is: &str, to: Id, into: &str) -> Id {
    let (node, cable) = open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let steps = vec![made(node, is, is), joined(cable, node, to, into)];
    edit(open, steps);
    node
}

#[test]
fn it_is_the_last_limiter_on_the_one_way_the_sound_takes() {
    let mut open = quiet();
    let (first, setting) = limiter(&open).unwrap();
    assert_eq!(setting, "push");
    let second = after(&mut open, first, "limiter", "Second");
    assert_eq!(limiter(&open), Some((second, "push")));
    // What sets off a compressor behind it isn't where Master's sound comes from.
    let squeeze = after(&mut open, second, "compressor", "Squeeze");
    beside(&mut open, "noise", squeeze, "trigger");
    assert_eq!(limiter(&open), Some((second, "push")));
    // Two sounds into one node, and there's no one way.
    beside(&mut open, "noise", squeeze, "sound");
    assert_eq!(limiter(&open), None);

    // A dry way round the limiter.
    let mut open = quiet();
    let records = open.stage().song().records();
    let level = records.own_node(Id::MAIN, Part::Level).unwrap();
    let out = records.own_node(Id::MAIN, Part::Out).unwrap();
    let cable = open.make_steps(|song| song.new_id(Kind::Cable));
    edit(&mut open, vec![joined(cable, level, out, "sound")]);
    assert_eq!(limiter(&open), None);
}

/// A node that goes wrong as soon as it plays.
mod broken {
    use kit::*;
    node! {
        id: "test_broken", name: "Broken", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
        }
    }
}

#[test]
fn a_node_that_fails_on_the_way_means_no_number() {
    let mut open = quiet();
    let limiter = limiter(&open).unwrap();
    let now = loudness(&open, short());
    let mute = open.stage().song().records().own_node(Id::MAIN, Part::Mute);
    let broken = beside(&mut open, "test_broken", mute.unwrap(), "sound");
    let found = find_push(&open, short(), limiter, -9.0, now, plenty());
    let Push::Broke(off) = found else {
        panic!("it gave a number")
    };
    assert_eq!(off, [broken]);
}
