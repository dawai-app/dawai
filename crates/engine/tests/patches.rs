//! A Notes box gets another patch while its notes sound, and nodes that failed.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A box whose voices each give 1 on the right. With `more`, nodes nobody hears make it another patch.
fn build(set: &[(&'static str, Set)], notes: &[Note], more: usize) -> Plan {
    let mut w = Write::default();
    let mut all = vec![("release", still(1.0))];
    all.extend_from_slice(set);
    let holds = w.notes_box(&all);
    let count = w.inside(holds, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[count, holds]);
    let out = w.node("out", &[]);
    w.chain(&[holds, out]);
    for _ in 0..more {
        w.inside(holds, "saw", &[]);
    }
    w.plays(once(notes.iter().copied()));
    w.plan(tempo(120.0), out)
}

#[test]
fn held_notes_keep_the_old_patch_and_new_ones_get_the_new() {
    let notes = [note(0, 800, 60, 100), note(500, 500, 62, 100)];
    let asks = [change(9_000, build(&[], &notes, 1), When::At(10_000))];
    let heard = play_on(build(&[], &notes, 0), START, &asks, 26_000);
    // It plays on without a break: it has counted every sample since its start.
    assert_eq!(heard[12_000], [12_001.0, 1.0]);
    assert_eq!(heard[14_000][1], 2.0);
    // The first is let go when it's written to be, and the new one is still there.
    assert_eq!(heard[21_000], [21_001.0 - 12_500.0, 1.0]);
    assert_eq!(heard[25_800], [0.0; 2]);
}

#[test]
fn in_mono_and_legato_a_note_of_the_new_patch_ends_the_old_one() {
    let notes = [note(0, 800, 60, 100), note(500, 500, 62, 100)];
    for play in [1.0, 2.0] {
        let set = [("play", still(play))];
        let asks = [change(9_000, build(&set, &notes, 1), When::At(10_000))];
        let heard = play_on(build(&set, &notes, 0), START, &asks, 20_000);
        assert_eq!(heard[12_000][1], 1.0);
        assert_eq!(heard[12_900], [401.0, 1.0], "{play}");
    }
}

#[test]
fn a_hit_in_the_new_patch_chokes_the_old_one() {
    let notes = [note(0, 2_000, 46, 100), note(500, 1_000, 42, 100)];
    let build = |more| {
        let mut plan = build(&[], &notes, more);
        for (id, key) in [(1, 46.0), (2, 42.0)] {
            let values = vec![
                EntryValue::Text("Hat".into()),
                EntryValue::Number(key),
                EntryValue::Number(3.0),
            ];
            plan.tracks[0].nodes[0].list.push(Entry { id, values });
        }
        plan
    };
    let asks = [change(9_000, build(1), When::At(10_000))];
    let heard = play_on(build(0), START, &asks, 20_000);
    assert_eq!(heard[12_000][1], 1.0);
    // Only the closed one is left, 400 samples old.
    assert_eq!(heard[12_900], [401.0, 1.0]);
}

#[test]
fn four_old_patches_ring_and_then_the_oldest_fades() {
    // A new note after every change, all held to the end.
    let notes: Vec<_> = (0..7)
        .map(|i| note(i * 100, 2_000, 60 + i as u8, 100))
        .collect();
    let asks: Vec<_> = (1..7)
        .map(|i| {
            let at = i * 2_500 - 500;
            change(at, build(&[], &notes, i), When::Now)
        })
        .collect();
    let heard = play_on(build(&[], &notes, 0), START, &asks, 20_000);
    for i in 0..7 {
        let expected = (i + 1).min(5) as f32;
        assert_eq!(heard[i * 2_500 + 1_500][1], expected, "after {i} changes");
    }
}

#[test]
fn a_number_in_a_box_is_no_new_patch_and_held_notes_follow() {
    let build = |x: f32, amount: f32| {
        let mut w = Write::default();
        let holds = w.notes_box(&[]);
        let opens = w.inside(holds, "envelope", &[("sustain", still(100.0))]);
        let probe = w.inside(holds, "test_semitones", &[("x", still(x))]);
        w.cable(opens, probe, Goes::Setting("x", amount));
        w.chain(&[probe, holds]);
        w.plays(once([note(0, 5_000, 60, 100)]));
        w.plan(tempo(120.0), holds)
    };
    // Dragged through many values, 20 ms apart, and then it stays.
    let asks: Vec<_> = (1..=20)
        .map(|i| {
            change(
                9_600 + i * 960,
                build(i as f32, 20.0 - 2.0 * i as f32),
                When::Now,
            )
        })
        .collect();
    let heard = play_on(build(0.0, 20.0), START, &asks, 40_000);
    let near = |at: usize, x: f32| {
        assert!((heard[at][0] - x).abs() < 0.01, "{} at {at}", heard[at][0]);
    };
    near(9_000, 20.0);
    // It gets to each as the next one comes.
    (1..=20).for_each(|i| near(9_600 + i * 960 + 955, 20.0 - i as f32));
    // One semitone less each time. At once that would be a click.
    let jumps = heard[5_000..].windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    assert!(jumps.fold(0.0, f32::max) < 0.02);
}

/// A tone through something that breaks at tick 200, if it's switched on.
fn breaking(on: bool) -> (Plan, NodeId) {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    let broken = w.node("test_breaks", &[("how", breaks_at(200, NOT_A_NUMBER))]);
    w.find(broken).on = on;
    w.chain(&[tone, broken]);
    (w.plan(tempo(120.0), broken), broken)
}

#[test]
fn a_node_that_failed_stays_off_until_it_is_switched_off_and_on() {
    let (first, broken) = breaking(true);
    let (mut player, mut remote) = Player::new(Ready::new(first, RATE).unwrap(), START).unwrap();
    let mut sound = vec![[0.0; 2]; 6_400];
    let failed = Failed {
        node: broken,
        why: Why::NotSound,
    };
    let mut after = |remote: &mut Remote, on: Option<bool>| {
        if let Some(on) = on {
            remote.change(breaking(on).0, When::Now, &[]).unwrap();
        }
        player.fill(&mut sound);
        assert!(sound.iter().all(|x| x[0].is_finite()));
        remote.failed()
    };
    assert_eq!(after(&mut remote, None), Some(failed));
    assert_eq!(after(&mut remote, Some(true)), None);
    assert_eq!(after(&mut remote, Some(false)), None);
    // It tries again, and fails again.
    assert_eq!(after(&mut remote, Some(true)), Some(failed));
}

/// One in a Notes box and one outside it break at tick 200. Whoever wants to know which nodes are off is told of each for as long as
/// it's so: until it's made again or taken out. Another plan that leaves it as it was changes nothing about it.
#[test]
fn it_says_which_nodes_are_off_until_they_begin_anew_or_are_gone() {
    let build = |on: bool, outside: bool, level: f32| {
        let mut w = Write::default();
        let holds = w.notes_box(&[]);
        let sound = w.inside(holds, "test_ping", &[]);
        let breaks = [("how", breaks_at(200, NOT_A_NUMBER))];
        let inside = w.inside(holds, "test_breaks", &breaks);
        w.find(inside).on = on;
        w.chain(&[sound, inside, holds]);
        // New ones all the time, because what sounds plays on in the box it began in.
        w.plays(once((0..100).map(|i| note(i * 40, 30, 60, 100))));
        let last = w.node("test_level", &[("x", Set::Still(level))]);
        let mut broken = None;
        if outside {
            let node = w.node("test_breaks", &breaks);
            w.chain(&[holds, node, last]);
            broken = Some(node);
        } else {
            w.chain(&[holds, last]);
        }
        (w.plan(tempo(120.0), last), inside, broken)
    };
    let (first, inside, broken) = build(true, true, 0.0);
    let broken = broken.unwrap();
    let (mut player, mut remote) = Player::new(Ready::new(first, RATE).unwrap(), START).unwrap();
    let mut sound = vec![[0.0; 2]; 6_400];
    let mut plays = |remote: &mut Remote| {
        player.fill(&mut sound);
        let off = remote.off().into_iter().map(|failed| failed.node);
        let mut off: Vec<NodeId> = off.collect();
        off.sort();
        assert_eq!(remote.off().len(), off.len(), "asking changes nothing");
        off
    };
    let both = {
        let mut both = vec![inside, broken];
        both.sort();
        both
    };
    assert_eq!(remote.off(), []);
    assert_eq!(plays(&mut remote), both);
    let mut change = |remote: &mut Remote, on, outside, level| {
        let plan = build(on, outside, level).0;
        remote.change(plan, When::Now, &[]).unwrap();
        let asked: Vec<NodeId> = remote.off().iter().map(|failed| failed.node).collect();
        (asked.len(), plays(remote))
    };
    // Only a number is another one.
    assert_eq!(change(&mut remote, true, true, -6.0), (2, both));
    // Somebody switched the one in the box off, and then on again. It fails again.
    assert_eq!(change(&mut remote, false, true, -6.0), (1, vec![broken]));
    let (asked, after) = change(&mut remote, true, true, -6.0);
    assert_eq!((asked, after.len()), (1, 2));
    // The other one is taken out.
    assert_eq!(change(&mut remote, true, false, -6.0), (1, vec![inside]));
}

/// A tone of its own breaks at tick 200 and would be well again from tick 300 on. It stays silent until a plan names it, and then it
/// plays from nothing. The plan after that lets it be.
#[test]
fn a_node_that_failed_begins_anew_when_a_plan_names_it() {
    let build = |level: f32| {
        let mut w = Write::default();
        let points = [(-1_000_000, 0.0), (200, NOT_A_NUMBER), (300, 0.0)];
        let tone = w.node("test_breaks_sound", &[("how", curve(&points, Then::Hold))]);
        let last = w.node("level", &[("level", Set::Still(level))]);
        w.chain(&[tone, last]);
        (w.plan(tempo(120.0), last), tone)
    };
    let (first, tone) = build(0.0);
    let (mut player, mut remote) = Player::new(Ready::new(first, RATE).unwrap(), START).unwrap();
    let mut plays = |samples: usize| {
        let mut sound = vec![[0.0; 2]; samples];
        player.fill(&mut sound);
        sound.into_iter().map(|x| x[0]).collect::<Vec<f32>>()
    };
    let course = Course::begin(Ticks(0), None, (0, Ticks(0)), &tempo(120.0), RATE as f64);
    let change = |remote: &mut Remote, tick: i64, level: f32, anew: &[NodeId]| {
        let at = (Ticks(tick), Ticks(tick));
        let plan = build(level).0;
        remote
            .change_course_at(plan, at, (&[], anew), &[], course)
            .unwrap();
    };
    plays(8_000);
    assert_eq!(remote.off().len(), 1);
    // Another plan alone doesn't bring it back.
    change(&mut remote, 360, -1.0, &[]);
    plays(1_600);
    assert!(plays(400).iter().all(|x| *x == 0.0));
    // On tick 480, which is after 12,000 samples.
    change(&mut remote, 480, -2.0, &[tone]);
    assert_eq!(remote.off(), []);
    let mut sound = plays(10_000);
    change(&mut remote, 1_000, -3.0, &[]);
    sound.extend(plays(10_000));
    let begins = sound.iter().position(|x| *x != 0.0).expect("it's back");
    assert!((1_500..=2_100).contains(&begins), "{begins}");
    let peak = |sound: &[f32]| sound.iter().fold(0.0, |most: f32, x| most.max(x.abs()));
    // That's 2 dB down.
    assert!((0.79..=0.8).contains(&peak(&sound)), "{}", peak(&sound));
    // At 50 Hz it never goes further than this in a sample, unless something clicks or begins again.
    let step = sound.windows(2).position(|w| (w[1] - w[0]).abs() > 0.02);
    assert_eq!(step.map(|i| (i, &sound[i - 3..i + 5])), None);
    assert_eq!(remote.off(), []);
}

#[test]
fn the_place_stays_true_when_what_delays_the_sound_goes() {
    let build = |late: bool| {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[]);
        let out = w.node("out", &[]);
        if late {
            let limiter = w.node("limiter", &[]);
            w.chain(&[tone, limiter, out]);
        } else {
            w.chain(&[tone, out]);
        }
        w.plan(tempo(120.0), out)
    };
    let (mut player, mut remote) =
        Player::new(Ready::new(build(true), RATE).unwrap(), START).unwrap();
    let mut sound = vec![[0.0; 2]; 9_600];
    player.fill(&mut sound);
    let late = player.late() as i64;
    assert!(late > 0);
    let tick = |samples: i64| Ticks((samples + 24).div_euclid(25));
    assert_eq!(remote.place().at, tick(9_600 - late));
    remote.change(build(false), When::Now, &[]).unwrap();
    player.fill(&mut sound);
    assert_eq!(player.late(), 0);
    assert_eq!(remote.place().at, tick(19_200));
}

#[test]
fn a_track_that_begins_afresh_plays_the_rest_of_a_held_note() {
    let plan = || build(&[], &[note(0, 900, 60, 100)], 0);
    let hear = |afresh: &'static [usize]| {
        let ask = move |remote: &mut Remote| {
            remote.change(plan(), When::At(10_000), afresh).unwrap();
        };
        let asks: [Ask; 1] = [(9_000, Box::new(ask))];
        play_on(plan(), START, &asks, 16_000)
    };
    assert_eq!(hear(&[])[12_000], [12_001.0, 1.0]);
    // The old one is let go, and a new voice has counted from the moment on.
    assert_eq!(hear(&[0])[12_000], [2_001.0, 1.0]);
}

#[test]
fn a_plan_that_is_refused_changes_nothing() {
    let notes = [note(0, 800, 60, 100)];
    let refused = |remote: &mut Remote| {
        let mut wrong = build(&[], &notes, 0);
        wrong.heard = NodeId(99);
        assert!(remote.change(wrong, When::Now, &[]).is_err());
    };
    let asks: [Ask; 2] = [
        (9_000, Box::new(refused)),
        change(10_000, build(&[], &notes, 0), When::Now),
    ];
    let heard = play_on(build(&[], &notes, 0), START, &asks, 16_000);
    assert_eq!(heard[12_000], [12_001.0, 1.0]);
}

/// How many voices sound a while after a late plan was taken, with these notes before and after. It was meant for sample
/// 9_990 and is taken on 10_016. Tick 400 is on sample 10_000.
fn after_a_late_plan(before: &[Note], after: &[Note], more: usize, start: Start) -> Vec<[f32; 2]> {
    let asks = [change(10_016, build(&[], after, more), When::At(9_990))];
    play_on(build(&[], before, 0), start, &asks, 16_000)
}

#[test]
fn a_note_on_the_bar_is_heard_when_its_plan_comes_a_little_late() {
    let new = note(400, 200, 60, 100);
    for more in [0, 1] {
        let heard = after_a_late_plan(&[], &[new], more, START);
        // It begins where the plan is taken, from its start, and is let go where it's written to be.
        assert_eq!(heard[10_015], [0.0; 2]);
        assert!(heard[10_016][1] > 0.0, "{more}");
        assert_eq!(heard[10_200], [185.0, 1.0], "{more}");
        assert_eq!(heard[14_990], [4_975.0, 1.0], "{more}");
        assert_eq!(heard[15_100], [0.0; 2], "{more}");
        // One that was there already isn't struck again, also when its box gets another patch.
        let heard = after_a_late_plan(&[new], &[new], more, START);
        assert_eq!(heard[14_990], [4_991.0, 1.0], "{more}");
        // And one that had begun before the plan was meant to come isn't heard.
        let old = note(399, 200, 60, 100);
        let heard = after_a_late_plan(&[], &[old], more, START);
        assert!(heard[10_000..].iter().all(|x| *x == [0.0; 2]), "{more}");
    }
}

#[test]
fn a_hit_that_is_over_before_its_late_plan_comes_is_as_long_as_written() {
    // 1,000 samples late, for a hit of 500.
    let asks = |after: &[Note]| [change(11_008, build(&[], after, 0), When::At(9_990))];
    let hit = note(400, 20, 60, 100);
    let heard = play_on(build(&[], &[], 0), START, &asks(&[hit]), 13_000);
    assert_eq!(heard[11_007], [0.0; 2]);
    assert_eq!(heard[11_008 + 490], [491.0, 1.0]);
    assert_eq!(heard[11_008 + 600], [0.0; 2]);
}

#[test]
fn a_note_more_than_50_ms_late_is_left_out() {
    // 50 ms are 2,400 samples. Tick 400 is on sample 10_000.
    let notes = [note(400, 400, 60, 100)];
    for (taken, voices) in [(12_384, 1.0), (12_416, 0.0)] {
        let asks = [change(taken, build(&[], &notes, 0), When::At(9_000))];
        let heard = play_on(build(&[], &[], 0), START, &asks, 14_000);
        assert_eq!(heard[13_000][1], voices, "taken on {taken}");
    }
}

#[test]
fn a_late_plan_does_not_play_notes_from_before_the_loop_went_back() {
    // It goes back on sample 10_000, between the moment the plan was meant for and the one it's taken on.
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(400))),
    };
    let last = note(398, 1, 60, 100);
    let first = note(0, 200, 62, 100);
    let asks = |after: &[Note]| [change(10_016, build(&[], after, 0), When::At(9_900))];
    let empty = || build(&[], &[], 0);
    let heard = play_on(empty(), start, &asks(&[first, last]), 14_000);
    // Only the first, and once.
    assert_eq!(heard[10_015], [0.0; 2]);
    assert!(heard[10_016][1] > 0.0);
    assert_eq!(heard[10_200], [185.0, 1.0]);
    assert_eq!(heard[14_000 - 1], [3_984.0, 1.0]);
}

#[test]
fn an_edit_that_comes_20_ms_late_plays_every_note_once_and_leaves_the_rest_alone() {
    // One is held all along, one is in both plans and begins before the late one is taken, and one is new on the bar.
    let held = note(0, 1_000, 48, 100);
    let both = note(420, 200, 52, 100);
    let new = note(400, 300, 60, 100);
    for more in [0, 1] {
        let hear = |taken: usize| {
            let asks = [change(
                taken,
                build(&[], &[held, new, both], more),
                When::At(9_990),
            )];
            play_on(build(&[], &[held, both], 0), START, &asks, 30_000)
        };
        let (on_time, late) = (hear(9_600), hear(10_976));
        assert_eq!(on_time[..10_000], late[..10_000]);
        // Its first samples come in within a tenth of a millisecond.
        for i in 10_990..30_000 {
            let new_sounds = i < 17_500;
            let (a, b) = (on_time[i], late[i]);
            // As many voices. Each counts its samples, so all that may differ is that the new one began 976 later.
            // From where it's let go it fades, up to where it's gone.
            if !(17_500..17_700).contains(&i) {
                near(a[1], b[1], 1e-3);
                let behind = if new_sounds { 976.0 } else { 0.0 };
                // Adding up in another order rounds in another way.
                near(a[0] - b[0], behind, 1e-2);
            }
        }
        assert_eq!(late[12_000][1], 3.0);
    }
}

#[test]
fn what_nodes_delay_does_not_count_as_coming_late() {
    let build = |is: &str, notes: &[Note]| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("release", still(1.0))]);
        let count = w.inside(holds, "test_count_up", &[("on", still(1.0))]);
        let late = w.node(is, &[]);
        w.chain(&[count, holds, late]);
        w.plays(once(notes.iter().copied()));
        w.plan(tempo(120.0), late)
    };
    // Tick 400 is on sample 10_000.
    let new = [note(400, 2_000, 60, 100)];
    for is in ["limiter", "test_latest"] {
        let late = Ready::new(build(is, &[]), RATE).unwrap().late();
        assert!(late > 0);
        let first = |taken: usize| {
            // The edit lands where the song is heard to be, and the player is ahead of that.
            let asks = [change(taken, build(is, &new), When::At(9_990))];
            let heard = play_on(build(is, &[]), START, &asks, 30_000);
            clicks(&heard).first().copied()
        };
        let blocks = |samples: usize| samples.next_multiple_of(kit::BLOCK);
        let soon = blocks(9_990 + late + 100);
        assert_eq!(first(soon), Some(soon + late), "{is}");
        // 50 ms on top of the delay are allowed, and no more.
        let last = blocks(10_000 + late + 2_400) - kit::BLOCK;
        assert_eq!(first(last), Some(last + late), "{is}");
        assert_eq!(first(last + 2 * kit::BLOCK), None, "{is}");
    }
}

#[test]
fn a_box_that_is_switched_off_and_on_does_not_push_out_one_that_rings() {
    let notes = [note(0, 2_000, 60, 100)];
    let on = build(&[], &notes, 0);
    let mut off = on.clone();
    off.tracks[0].nodes[0].on = false;
    // Each switch leaves a box behind. All but the first have nothing to ring.
    let asks: Vec<_> = (1..=12)
        .map(|i| {
            let next = if i % 2 == 0 { on.clone() } else { off.clone() };
            change(5_000 + i * 1_000, next, When::Now)
        })
        .collect();
    let heard = play_on(on.clone(), START, &asks, 20_000);
    assert_eq!(heard[19_000], [19_001.0, 1.0]);
}

#[test]
fn a_patch_that_rings_plays_nothing_new_when_yet_another_plan_comes() {
    // The first box rings from the first change on. A note begins in the block with the second one, right before it.
    let notes = [note(0, 2_000, 60, 100), note(560, 1_000, 62, 100)];
    let asks = [
        change(9_000, build(&[], &notes, 1), When::At(10_000)),
        change(13_000, build(&[], &notes, 2), When::At(14_007)),
    ];
    let heard = play_on(build(&[], &notes, 0), START, &asks, 16_000);
    assert_eq!(heard[13_900][1], 1.0);
    assert_eq!(heard[15_000][1], 2.0);
}
