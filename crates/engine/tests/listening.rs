//! A render that's asked for piece by piece, and listens in several places at once.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// What the speakers and each place gave, in pieces of these lengths again and again. It fails if one isn't as long as the
/// others or as was asked for, or if it reserves memory on the way.
fn listen(mut render: Render, samples: usize, pieces: &[usize]) -> Vec<Vec<[f32; 2]>> {
    let mut all: Vec<Vec<[f32; 2]>> = vec![];
    let mut lengths = pieces.iter().cycle();
    while all.first().map_or(0, Vec::len) < samples {
        let left = samples - all.first().map_or(0, Vec::len);
        let asked = left.min(*lengths.next().unwrap());
        let before = kit::CountMemory::uses();
        let heard = render.next(asked);
        assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
        all.resize(heard.len(), vec![]);
        for (all, heard) in all.iter_mut().zip(heard) {
            assert_eq!(heard.len(), asked.min(512));
            all.extend_from_slice(heard);
        }
    }
    assert_eq!(render.failed(), None);
    all
}

fn ready(plan: Plan) -> Ready {
    Ready::new(plan, RATE).unwrap()
}

/// Two tracks that click on the same ticks, one of them made late by a node, and a mix that makes both later still. It
/// gives both tracks, the mix, and the cable from the first.
fn two(w: &mut Write) -> ([NodeId; 2], NodeId, CableId) {
    let hits = || [("hit", changes([961, 1_499, 3_001, 4_444]))];
    let click = w.node("test_click", &hits());
    let first = w.node("test_later", &[]);
    w.chain(&[click, first]);
    w.track();
    let second = w.node("test_click", &hits());
    w.track();
    let mix = w.node("test_late", &[]);
    let cable = w.chain(&[first, mix]);
    w.chain(&[second, mix]);
    ([first, second], mix, cable)
}

#[test]
fn every_place_gives_the_same_moment_however_late_it_is() {
    let mut w = Write::default();
    let (tracks, mix, _) = two(&mut w);
    let plan = w.plan(tempo(120.0), mix);
    let alone = tracks.map(|heard| {
        let plan = Plan {
            heard,
            ..plan.clone()
        };
        hear(plan, START, 120_000)
    });
    let whole = hear(plan.clone(), START, 120_000);
    // The mix is late by 144 more than the first track, and by 517 more than the second.
    let render = Render::new(ready(plan), START, &tracks, &[]).unwrap();
    let heard = listen(render, 120_000, &[1, 31, 32, 33, 700, 512]);
    assert_eq!(heard.len(), 3);
    assert_eq!(clicks(&heard[1]).len(), 4);
    assert_eq!(clicks(&heard[1]), clicks(&heard[2]));
    assert!(heard[0] == whole);
    assert!(heard[1] == alone[0] && heard[2] == alone[1]);
}

#[test]
fn a_place_can_be_later_than_the_speakers_and_be_a_box_with_a_late_node_in_it() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let ping = w.inside(notes, "test_ping", &[]);
    let late = w.inside(notes, "test_late", &[]);
    w.chain(&[ping, late, notes]);
    w.plays(once([note(41, 900, 60, 127), note(1_500, 100, 64, 127)]));
    w.track();
    let click = w.node("test_click", &[("hit", changes([961]))]);
    let plan = w.plan(tempo(120.0), click);
    let from_box = hear(
        Plan {
            heard: notes,
            ..plan.clone()
        },
        START,
        60_000,
    );
    assert!(from_box.iter().any(|x| x[0] != 0.0));
    let render = Render::new(ready(plan), START, &[notes], &[]).unwrap();
    let heard = listen(render, 60_000, &[512]);
    assert_eq!(clicks(&heard[0]), [24_025]);
    assert!(heard[1] == from_box);
}

#[test]
fn bars_from_the_middle_are_those_of_the_whole_song() {
    // At this tempo neither bar begins right on a sample.
    let time = tempo(97.31);
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let ping = w.inside(notes, "test_ping", &[]);
    w.chain(&[ping, notes]);
    // The second is held from the run-in on.
    let all = [(100, 300), (3_900, 5_000), (7_681, 400), (9_000, 2_000)];
    w.plays(once(all.map(|(at, long)| note(at, long, 60, 100))));
    let plan = w.plan(time.clone(), notes);
    let sample = |tick: i64| time.seconds(Ticks(tick)).nearest_sample(RATE as f64) as usize;
    let whole = hear(plan.clone(), START, 400_000);
    let (early, from) = (3_840, 7_680);
    let mut render = Render::new(ready(plan), Start::at(Ticks(early)), &[], &[]).unwrap();
    render.skip(sample(from) - sample(early));
    let heard = listen(render, 50_000, &[512]);
    assert!(heard[0].iter().any(|x| x[0] != 0.0));
    assert!(heard[0] == whole[sample(from)..][..50_000]);
}

#[test]
fn a_cable_is_shut_from_the_first_sample_and_nothing_else_changes() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[("pitch", Set::Still(50.0))]);
    w.track();
    let mix = w.node("in", &[]);
    let cable = w.chain(&[tone, mix]);
    let plan = w.plan(tempo(120.0), mix);
    let make = |shut: &[CableId]| Render::new(ready(plan.clone()), START, &[tone], shut);
    let open = listen(make(&[]).unwrap(), 5_000, &[512]);
    let shut = listen(make(&[cable]).unwrap(), 5_000, &[512]);
    assert!(open[0] == open[1] && open[1] == shut[1]);
    assert!(shut[0].iter().all(|x| *x == [0.0; 2]));
    let no = make(&[CableId(99)]).err().unwrap();
    assert!(no.contains("cable 99"), "{no}");
}

#[test]
fn a_place_that_gives_no_sound_is_refused() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let ping = w.inside(notes, "test_ping", &[]);
    w.chain(&[ping, notes]);
    let follow = w.node("test_follow", &[]);
    let plan = w.plan(tempo(120.0), notes);
    for (place, says) in [
        (ping, "is in a Notes box"),
        (follow, "gives no sound"),
        (NodeId(99), "no node 99"),
    ] {
        let no = Render::new(ready(plan.clone()), START, &[place], &[]);
        let no = no.err().unwrap();
        assert!(no.contains(says), "{no}");
    }
}

#[test]
fn asked_for_nothing_it_gives_nothing_and_goes_on_from_there() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[("pitch", Set::Still(50.0))]);
    let plan = w.plan(tempo(120.0), tone);
    let whole = hear(plan.clone(), START, 1_000);
    let mut render = Render::new(ready(plan), START, &[], &[]).unwrap();
    render.skip(100);
    assert_eq!(render.next(0), [Vec::<[f32; 2]>::new()]);
    assert!(render.next(900)[0] == whole[100..612]);
}

#[test]
fn it_says_which_notes_sound_in_some_bars() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    // A loop of a beat, from beat 1 to 5, and then a clip that's cut in the middle of its note.
    let (long, short) = (note(0, 700, 40, 90), note(720, 120, 41, 80));
    let mut plays = vec![Pattern {
        counts: Clock::Song,
        from: Ticks(960),
        to: Some(Ticks(4_800)),
        round: Ticks(960),
        into: Ticks(0),
        notes: [long, short].into(),
    }];
    plays.push(Pattern {
        counts: Clock::Song,
        from: Ticks(5_760),
        to: Some(Ticks(9_600)),
        round: Ticks(9_600),
        into: Ticks(1_000),
        notes: [note(900, 500, 50, 70), note(3_000, 9_000, 51, 60)].into(),
    });
    w.plays(plays);
    let ready = ready(w.plan(tempo(120.0), notes));
    let sound = |from, to| ready.notes(0, Ticks(from), Ticks(to));
    assert_eq!(sound(0, 960), []);
    assert_eq!(
        sound(1_000, 2_640),
        [
            note(1_000, 660, 40, 90), // it's held already
            note(1_680, 120, 41, 80),
            note(1_920, 700, 40, 90),
        ]
    );
    assert_eq!(sound(4_800, 5_760), []);
    // The first began 100 ticks before its clip does, and the second ends with the clip.
    assert_eq!(
        sound(5_000, 20_000),
        [note(5_760, 400, 50, 70), note(7_760, 1_840, 51, 60)]
    );
    assert_eq!(sound(100, 100), []);
    assert_eq!(ready.notes(7, Ticks(0), Ticks(9_999)), []);
}
