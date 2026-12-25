//! Every plan says which cables are shut. A new cable begins like that, and one that goes on is there by the plan's moment.
mod common;
use common::*;
use engine::*;
use time::*;

const MS: usize = 48;
/// Tick 480 is sample 12,000 at 120 beats a minute.
const TICK: i64 = 480;
const MOMENT: usize = 12_000;
/// A fade is over by the moment, and begins at most this long before it: 5 ms, and a block for where the moment is in its own.
const FADE: usize = 5 * MS + 32;

/// Which of the tone tracks are there, and where each one's cable goes.
#[derive(Clone, Copy, PartialEq)]
enum To {
    Nowhere,
    Mix,
    /// A track that goes on to the mix.
    Side,
    /// One that nothing is heard of.
    DeadEnd,
}

/// Three tones on a track each, with a cable of its own to the mix or elsewhere. The cables keep their ids whatever is there.
struct Desk {
    plan: Plan,
    cables: [CableId; 3],
}

fn desk(to: [To; 3]) -> Desk {
    let mut w = Write::default();
    let outs = [50.0, 77.0, 131.0].map(|pitch| {
        w.track();
        let tone = w.node("test_tone", &[("pitch", Set::Still(pitch))]);
        let out = w.node("out", &[]);
        w.chain(&[tone, out]);
        out
    });
    w.track();
    let mix = w.node("in", &[]);
    w.track();
    let side = w.node("in", &[]);
    w.track();
    let dead_end = w.node("in", &[]);
    let from_side = w.chain(&[side, mix]);
    let ends = |to: To| match to {
        To::Mix | To::Nowhere => mix,
        To::Side => side,
        To::DeadEnd => dead_end,
    };
    let cables = [0, 1, 2].map(|i| w.cable(outs[i], ends(to[i]), Goes::Sound));
    let mut plan = w.plan(tempo(120.0), mix);
    let gone = |cable: &Cable| (0..3).any(|i| to[i] == To::Nowhere && cable.id == cables[i]);
    plan.cables.retain(|cable| !gone(cable));
    assert!(plan.cables.iter().any(|cable| cable.id == from_side));
    Desk { plan, cables }
}

/// One thing on the way: once so many samples have been played, another plan for a tick, with what's shut, or something to ask.
enum Step {
    Plan(usize, Desk, i64, Vec<usize>),
    Ask(usize, usize, bool, When),
}

/// Plays the first desk with these of its cables shut, and then does the rest.
fn play(first: Desk, shut: &[usize], then: Vec<Step>, samples: usize) -> Vec<f32> {
    let ids = first.cables;
    let named = |shut: &[usize]| shut.iter().map(|i| ids[*i]).collect::<Vec<_>>();
    let ready = Ready::new(first.plan, RATE).unwrap();
    let start = Start::at(Ticks(0));
    let (mut player, mut remote) = Player::new(ready.with_shut(&named(shut)), start).unwrap();
    let course = Course::begin(Ticks(0), None, (0, Ticks(0)), &tempo(120.0), RATE as f64);
    let mut sound = vec![[0.0; 2]; samples];
    let mut played = 0;
    for then in then {
        let at = match &then {
            Step::Plan(at, ..) | Step::Ask(at, ..) => *at,
        };
        player.fill(&mut sound[played..at]);
        played = at;
        match then {
            Step::Plan(_, desk, tick, shut) => {
                let at = (Ticks(tick), Ticks(tick));
                let shut = named(&shut);
                let asked = remote.change_course_at(desk.plan, at, (&[], &[]), &shut, course);
                asked.unwrap();
            }
            Step::Ask(_, cable, shut, when) => {
                assert!(remote.shut_each(&[(ids[cable], shut)], when));
            }
        }
    }
    player.fill(&mut sound[played..]);
    assert_eq!(remote.failed(), None);
    sound.into_iter().map(|x| x[0]).collect()
}

const ALL: [To; 3] = [To::Mix, To::Mix, To::Mix];
const FIRST: [To; 3] = [To::Mix, To::Nowhere, To::Nowhere];
const TWO: [To; 3] = [To::Mix, To::Mix, To::Nowhere];

fn alone(to: [To; 3]) -> Vec<f32> {
    play(desk(to), &[], vec![], 24_000)
}

#[test]
fn a_new_player_begins_with_what_is_shut_silent_from_its_first_sample() {
    let heard = play(desk(ALL), &[1, 2], vec![], 24_000);
    assert!(heard == alone(FIRST));
    assert!(heard != alone(ALL), "the others would be heard");
}

#[test]
fn a_cable_that_a_plan_brings_begins_shut_and_not_one_sample_of_it_is_heard() {
    let brings = |shut: Vec<usize>| vec![Step::Plan(6_000, desk(ALL), TICK, shut)];
    let heard = play(desk(FIRST), &[], brings(vec![1, 2]), 24_000);
    assert!(heard == alone(FIRST));
    // And open, it's there by the moment.
    let heard = play(desk(FIRST), &[], brings(vec![]), 24_000);
    assert!(heard[..MOMENT - FADE] == alone(FIRST)[..MOMENT - FADE]);
    assert!(heard[MOMENT..] == alone(ALL)[MOMENT..]);
}

#[test]
fn a_cable_that_goes_on_is_where_the_plan_wants_it_by_the_moment_and_fades_there() {
    let (all, first) = (alone(ALL), alone(FIRST));
    let says = |shut: Vec<usize>| vec![Step::Plan(6_000, desk(ALL), TICK, shut)];
    let shuts = play(desk(ALL), &[], says(vec![1, 2]), 24_000);
    assert!(shuts[..MOMENT - FADE] == all[..MOMENT - FADE]);
    assert!(shuts[MOMENT..] == first[MOMENT..]);
    let opens = play(desk(ALL), &[1, 2], says(vec![]), 24_000);
    assert!(opens[..MOMENT - FADE] == first[..MOMENT - FADE]);
    assert!(opens[MOMENT..] == all[MOMENT..]);
    // Neither does it at once: the tones alone never go further than 0.02 in a sample.
    for heard in [&shuts, &opens] {
        let jumps = heard.windows(2).map(|w| (w[1] - w[0]).abs());
        let most = jumps.fold(0.0, f32::max);
        assert!(most < 0.04, "it jumped by {most}");
    }
    // One that's as the plan says stays so, without a sample that's different.
    assert!(play(desk(ALL), &[1, 2], says(vec![1, 2]), 24_000) == first);
    assert!(play(desk(ALL), &[], says(vec![]), 24_000) == all);
}

#[test]
fn what_is_asked_for_after_a_plan_counts_for_it_and_what_was_asked_before_is_kept() {
    let (all, first) = (alone(ALL), alone(FIRST));
    let later = When::At(MOMENT as i64);
    // The plan was made while they were open, and is for later than the moment they shut on.
    let then = vec![
        Step::Plan(3_000, desk(ALL), 2 * TICK, vec![]),
        Step::Ask(3_000, 1, true, later),
        Step::Ask(3_000, 2, true, later),
    ];
    let heard = play(desk(ALL), &[], then, 36_000);
    assert!(heard[..MOMENT - FADE] == all[..MOMENT - FADE]);
    assert!(heard[MOMENT..24_000] == first[MOMENT..]);
    let after: Vec<f32> = play(desk(FIRST), &[], vec![], 36_000);
    assert!(heard[MOMENT..] == after[MOMENT..], "the plan opened them");
    // The plan knows of it already, and comes before it's over.
    let then = vec![
        Step::Ask(3_000, 1, true, later),
        Step::Ask(3_000, 2, true, later),
        Step::Plan(3_000, desk(ALL), TICK / 2, vec![1, 2]),
    ];
    let heard = play(desk(ALL), &[], then, 36_000);
    assert!(heard[..MOMENT - FADE] == all[..MOMENT - FADE], "too early");
    assert!(heard[MOMENT..] == after[MOMENT..]);
}

#[test]
fn a_late_plan_is_whole_with_a_new_cable_shut_and_an_old_one_shut_soon() {
    // Its moment was 8,000 samples ago. The third tone is new and never heard, and the second is gone within a fade.
    let late = |brings: [To; 3]| vec![Step::Plan(20_000, desk(brings), TICK, vec![1, 2])];
    let heard = play(desk(TWO), &[], late(ALL), 36_000);
    assert!(heard == play(desk(TWO), &[], late(TWO), 36_000));
    assert!(heard[..20_000] == alone(TWO)[..20_000]);
    let first = play(desk(FIRST), &[], vec![], 36_000);
    assert!(heard[20_000 + FADE + 2 * 32..] == first[20_000 + FADE + 2 * 32..]);
}

#[test]
fn a_cable_that_goes_elsewhere_with_its_id_is_a_new_one() {
    // It was shut, and where it goes now it's open. Nothing is heard of where it was, while that fades.
    let moves = |to: To, shut: Vec<usize>| {
        let to = [To::Mix, to, To::Nowhere];
        vec![Step::Plan(6_000, desk(to), TICK, shut)]
    };
    let heard = play(desk(TWO), &[1], moves(To::DeadEnd, vec![]), 24_000);
    assert!(heard == alone(FIRST), "it came up where it was shut");
    let heard = play(desk(TWO), &[1], moves(To::Side, vec![]), 24_000);
    assert!(heard[..MOMENT - FADE] == alone(FIRST)[..MOMENT - FADE]);
    assert!(heard[MOMENT..] == alone(TWO)[MOMENT..]);
    // It was open, and where it goes now it's shut: not one sample gets there. It's as if it had been taken out.
    let heard = play(desk(TWO), &[], moves(To::Side, vec![1]), 24_000);
    let taken_out = vec![Step::Plan(6_000, desk(FIRST), TICK, vec![])];
    assert!(heard == play(desk(TWO), &[], taken_out, 24_000));
    assert!(heard[MOMENT..] == alone(FIRST)[MOMENT..]);
}

#[test]
fn several_cables_are_asked_for_together_or_not_at_all() {
    let Desk { plan, cables } = desk(TWO);
    let ready = Ready::new(plan, RATE).unwrap();
    let (_player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    // The third isn't in the plan, so it's left out and the rest is asked for.
    let all = cables.map(|cable| (cable, true));
    assert!(remote.shut_each(&all, When::Now));
    // Nobody takes them, so there's no more room once 64 of the 1,024 places are left.
    let two = &all[..2];
    let asked = (0..600).filter(|_| remote.shut_each(two, When::Now));
    assert_eq!(asked.count(), 479);
    assert!(remote.shut_each(&all[2..], When::Now), "it asks nothing");
    assert!(!remote.shut_each(&all[..1], When::Now));
    remote.stop().expect("a pause always gets through");
}

/// The furthest two sounds are apart.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let off = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    off.fold(0.0, f32::max)
}

#[test]
fn a_shut_cable_that_a_plan_takes_out_stays_shut_while_it_goes() {
    // The plan can't name it, because it isn't in there any more. In time, and late.
    for at in [6_000, 20_000] {
        let gone = vec![Step::Plan(at, desk(FIRST), TICK, vec![])];
        let off = apart(&play(desk(ALL), &[1, 2], gone, 24_000), &alone(FIRST));
        assert!(off == 0.0, "at {at} it was heard, by {off}");
    }
}

#[test]
fn a_shut_cable_that_is_taken_out_and_put_back_at_once_is_never_heard() {
    let then = vec![
        Step::Plan(6_000, desk(FIRST), TICK, vec![]),
        Step::Plan(6_010, desk(ALL), TICK + 20, vec![1, 2]),
    ];
    let off = apart(&play(desk(ALL), &[1, 2], then, 24_000), &alone(FIRST));
    assert!(off == 0.0, "it was heard, by {off}");
}

#[test]
fn a_cable_that_moves_twice_at_once_is_not_heard_where_it_was_shut() {
    // Open where it was first, and shut in the place between.
    let moves = |between: To| {
        let to = |to: To| desk([To::Mix, to, To::Nowhere]);
        let then = vec![
            Step::Plan(6_000, to(between), TICK, vec![1]),
            Step::Plan(6_010, to(To::DeadEnd), TICK + 20, vec![1]),
        ];
        play(desk(TWO), &[], then, 24_000)
    };
    let off = apart(&moves(To::Side), &moves(To::Nowhere));
    assert!(off == 0.0, "it was heard, by {off}");
}

/// A box whose cable goes straight to another track, and a note that's held for two seconds. With `more`, nodes nobody hears
/// make it another patch, so the note rings on in the old one.
fn straight_from_a_box(more: usize) -> (Plan, CableId) {
    let (mut plan, [silent, cable]) = from_a_box(more, true);
    plan.cables.retain(|of_plan| of_plan.id != silent);
    (plan, cable)
}

/// The same with a silent track's cable before it. If it isn't `elsewhere`, the box is on the track its cable goes to, so nobody
/// can shut that.
fn from_a_box(more: usize, elsewhere: bool) -> (Plan, [CableId; 2]) {
    let mut w = Write::default();
    let nothing = w.node("in", &[]);
    w.track();
    let mix = w.node("in", &[]);
    let silent = w.chain(&[nothing, mix]);
    if elsewhere {
        w.track();
    }
    let holds = w.notes_box(&[("release", Set::Still(1.0))]);
    let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
    w.chain(&[count, holds]);
    let cable = w.chain(&[holds, mix]);
    for _ in 0..more {
        w.inside(holds, "saw", &[]);
    }
    w.plays(notes::once([notes::note(0, 1_920, 60, 100)]));
    (w.plan(tempo(120.0), mix), [silent, cable])
}

#[test]
fn what_rings_on_in_a_box_that_was_replaced_is_shut_and_opened_too() {
    let (first, cable) = straight_from_a_box(0);
    let start = Start::at(Ticks(0));
    let (mut player, mut remote) = Player::new(Ready::new(first, RATE).unwrap(), start).unwrap();
    let course = Course::begin(Ticks(0), None, (0, Ticks(0)), &tempo(120.0), RATE as f64);
    let mut plays = |samples: usize| {
        let mut sound = vec![[0.0; 2]; samples];
        player.fill(&mut sound);
        sound.into_iter().map(|x| x[1]).collect::<Vec<f32>>()
    };
    let change = |remote: &mut Remote, more: usize, tick: i64, shut: &[CableId]| {
        let at = (Ticks(tick), Ticks(tick));
        let plan = straight_from_a_box(more).0;
        let asked = remote.change_course_at(plan, at, (&[], &[]), shut, course);
        asked.unwrap();
    };
    plays(6_016);
    change(&mut remote, 1, TICK, &[]);
    assert_eq!(plays(10_016).last(), Some(&1.0), "it rings on");
    // It's asked for, and then plans say it, one of which replaces the box once more.
    assert!(remote.shut_each(&[(cable, true)], When::Now));
    plays(FADE);
    assert!(plays(1_000).iter().all(|x| *x == 0.0), "it still rings");
    change(&mut remote, 1, 800, &[]);
    plays(4_000);
    assert_eq!(plays(100)[0], 1.0, "it's open again");
    change(&mut remote, 2, 1_000, &[cable]);
    plays(5_000);
    assert!(plays(1_000).iter().all(|x| *x == 0.0), "it still rings");
}

#[test]
fn what_rings_on_from_a_track_the_box_left_fades_when_its_cable_goes_too() {
    // First on the mix's track, where its cable can't be shut. Then another box takes its place from another track. When that
    // cable goes, one with a lower id comes and is shut. It's nothing to what rings on, which was heard and fades.
    let plan = |more: usize, elsewhere: bool, keeps: [bool; 2]| {
        let (mut plan, ids) = from_a_box(more, elsewhere);
        let gone = |cable: &Cable| (0..2).any(|i| !keeps[i] && cable.id == ids[i]);
        plan.cables.retain(|cable| !gone(cable));
        (plan, ids[0])
    };
    let (first, silent) = plan(0, false, [false, true]);
    let start = Start::at(Ticks(0));
    let (mut player, mut remote) = Player::new(Ready::new(first, RATE).unwrap(), start).unwrap();
    let course = Course::begin(Ticks(0), None, (0, Ticks(0)), &tempo(120.0), RATE as f64);
    let mut plays = |samples: usize| {
        let mut sound = vec![[0.0; 2]; samples];
        player.fill(&mut sound);
        sound.into_iter().map(|x| x[1]).collect::<Vec<f32>>()
    };
    let change = |remote: &mut Remote, plan: Plan, tick: i64, shut: &[CableId]| {
        let at = (Ticks(tick), Ticks(tick));
        let asked = remote.change_course_at(plan, at, (&[], &[]), shut, course);
        asked.unwrap();
    };
    plays(6_016);
    change(&mut remote, plan(1, true, [false, true]).0, TICK, &[]);
    assert_eq!(plays(10_016).last(), Some(&1.0), "it rings on");
    change(&mut remote, plan(1, true, [true, false]).0, 800, &[silent]);
    // Tick 800 is sample 20,000, and 16,032 have been played.
    let until = plays(3_600);
    assert!(until.iter().all(|x| *x == 1.0), "it rings until then");
    // All of the fade is in here, and without one it would be a jump by 1.
    let fades = plays(1_000);
    let jumps = fades.windows(2).map(|w| (w[1] - w[0]).abs());
    let most = jumps.fold(0.0, f32::max);
    assert!(most < 0.05, "it jumped by {most}");
    assert!(plays(1_000).iter().all(|x| *x == 0.0), "it still rings");
    assert_eq!(remote.failed(), None);
}
