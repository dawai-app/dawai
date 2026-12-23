//! What sounds already when another plan takes over: notes, nodes that come and go, and boxes with another patch.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// How long a cable fades, with a few blocks to spare.
const FADED: usize = 400;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A box whose voices each give 1 on the right, and how long they've played on the left. It lets go in 1 ms.
fn counting(set: &[(&'static str, Set)], notes: &[Note]) -> (Write, NodeId, NodeId) {
    let mut w = Write::default();
    let mut all = vec![("release", still(1.0))];
    all.extend_from_slice(set);
    let holds = w.notes_box(&all);
    let count = w.inside(holds, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[count, holds]);
    let out = w.node("out", &[]);
    w.chain(&[holds, out]);
    w.plays(once(notes.iter().copied()));
    (w, holds, out)
}

/// How many voices are heard at this sample.
fn voices(heard: &[[f32; 2]], at: usize) -> f32 {
    heard[at][1]
}

#[test]
fn a_note_that_is_gone_ends_and_one_that_is_shorter_ends_then() {
    // At 120 beats a minute a tick is 25 samples. In a loop, the tick a note is written on comes round again.
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(1_000))),
    };
    let two = [note(100, 800, 60, 100), note(150, 800, 62, 100)];
    let (w, _, out) = counting(&[], &two);
    let after = |start: Start, notes: &[Note], more: usize| {
        let mut other = w.clone();
        other.plays(once(notes.iter().copied()));
        // In the second time round, if it goes round.
        let (played, all) = (more + 9_000, more + 24_000);
        let when = When::At(more as i64 + 10_000);
        let asks = [change(played, other.plan(tempo(120.0), out), when)];
        play_on(w.clone().plan(tempo(120.0), out), start, &asks, all)
    };
    for (start, more) in [(START, 0), (round, 25_000)] {
        // Nothing changes until the moment. It lets go over 1 ms.
        let heard = after(start, &two[..1], more);
        assert_eq!(voices(&heard, more + 9_990), 2.0);
        assert_eq!(voices(&heard, more + 10_100), 1.0);
        assert_eq!(voices(&heard, more + 22_000), 1.0);
        // Moved, it isn't the same note, and it only begins where it's written now.
        let heard = after(start, &[two[0], note(600, 100, 62, 100)], more);
        assert_eq!(voices(&heard, more + 10_100), 1.0);
        assert_eq!(voices(&heard, more + 16_000), 2.0);
        // Shorter, longer, or shorter than it has been played already.
        for (long, ends) in [(500, 16_250), (50, 10_000)] {
            let heard = after(start, &[two[0], note(150, long, 62, 100)], more);
            assert_eq!(voices(&heard, more + ends - 10), 2.0, "{long}");
            assert_eq!(voices(&heard, more + ends + 100), 1.0, "{long}");
        }
    }
}

#[test]
fn a_note_outside_a_box_ends_the_same_way() {
    let plan = |notes: &[Note]| {
        let mut w = Write::default();
        let told = w.node("test_told", &[]);
        w.plays(once(notes.iter().copied()));
        w.plan(tempo(120.0), told)
    };
    let long = note(100, 800, 60, 100);
    let asks = [change(9_000, plan(&[]), When::At(10_000))];
    let heard = play_on(plan(&[long]), START, &asks, 12_000);
    assert_eq!((heard[9_900][1], heard[10_100][1]), (1.0, 0.0));
}

#[test]
fn a_deleted_note_ends_even_when_it_plays_to_the_end() {
    // It gives 1 for 400 blocks, 12,800 samples, whatever happens to the note.
    let plan = |notes: &[Note]| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("until", still(1.0)), ("release", still(1.0))]);
        let ends = w.inside(holds, "test_ends", &[("blocks", still(400.0))]);
        w.chain(&[ends, holds]);
        w.plays(once(notes.iter().copied()));
        w.plan(tempo(120.0), holds)
    };
    let hit = note(0, 300, 60, 100);
    let hear = |notes: &[Note]| {
        let asks = [change(4_000, plan(notes), When::At(5_000))];
        play_on(plan(&[hit]), START, &asks, 14_000)
    };
    let gone = hear(&[]);
    // It fades in 5 ms, 240 samples.
    assert_eq!((gone[4_990][0], gone[5_240][0]), (1.0, 0.0));
    let shorter = hear(&[note(0, 20, 60, 100)]);
    assert_eq!((shorter[5_100][0], shorter[12_700][0]), (1.0, 1.0));
}

#[test]
fn a_new_track_is_whole_from_its_first_hit_and_the_others_do_not_notice() {
    let build = |drum: bool| {
        let mut w = Write::default();
        let mix = w.node("in", &[]);
        w.track();
        let tone = w.node("test_tone", &[("pitch", still(50.0))]);
        w.chain(&[tone, mix]);
        w.track();
        if drum {
            let holds = w.notes_box(&[]);
            let count = w.inside(holds, "test_count_up", &[]);
            let level = w.node("level", &[("level", still(-60.0))]);
            w.chain(&[count, holds, level, mix]);
            w.plays(once([note(400, 100, 36, 100)]));
        }
        w.plan(tempo(120.0), mix)
    };
    let asks = [change(9_000, build(true), When::At(10_000))];
    let heard = play_on(build(false), START, &asks, 16_000);
    assert!(heard == play_on(build(true), START, &[], 16_000));
}

#[test]
fn a_node_comes_and_goes_without_a_tick() {
    let build = |through: bool| {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[("pitch", still(50.0))]);
        let level = w.node("level", &[("level", still(-6.0))]);
        let out = w.node("out", &[]);
        if through {
            w.chain(&[tone, level, out]);
        } else {
            w.chain(&[tone, out]);
        }
        w.plan(tempo(120.0), out)
    };
    // The second plan has the node without a cable, and the third has it back.
    for at in [10_000, 10_240, 10_480] {
        let asks = [
            change(at, build(true), When::Now),
            change(at + 5_000, build(false), When::Now),
        ];
        let heard = play_on(build(false), START, &asks, 24_000);
        let whole = play_on(build(false), START, &[], 24_000);
        assert!(heard[..at] == whole[..at]);
        assert!(heard[at + 5_000 + FADED..] == whole[at + 5_000 + FADED..]);
        // Alone it goes 0.0066 a sample at most, and half of it fades over 224.
        let jumps = heard.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        let most = jumps.fold(0.0, f32::max);
        assert!(most < 0.0115, "it jumped by {most}");
    }
}

/// A node that's swapped keeps its id. Only what it is changes.
#[test]
fn another_node_with_the_same_id_starts_from_silence_and_nothing_clicks() {
    let build = |is: &str| {
        let mut w = Write::default();
        let pitch = [("pitch", still(50.0))];
        let set = if is == "test_tone" { &pitch[..] } else { &[] };
        let tone = w.node(is, set);
        let out = w.node("out", &[]);
        w.chain(&[tone, out]);
        w.plan(tempo(120.0), out)
    };
    let [old, new] = ["test_tone", "test_octave"].map(build);
    let alone = play_on(new.clone(), START, &[], 14_000);
    // At the start of a block, while the first is loud.
    let at = 10_240;
    let asks = [change(at, new, When::Now)];
    let heard = play_on(old.clone(), START, &asks, 24_000);
    assert!(heard[..at] == play_on(old, START, &[], at)[..]);
    // The new one is as if it had been started there, from its first sample on.
    for (now, first) in heard[at + FADED..].iter().zip(&alone[FADED..]) {
        near(now[0], first[0], 1e-5);
    }
    // Alone they go 0.0066 and 0.0131 a sample at most, and the old one fades over 224.
    let jumps = heard.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    let most = jumps.fold(0.0, f32::max);
    assert!(most < 0.025, "it jumped by {most}");
}

#[test]
fn an_edit_right_after_an_edit_still_fades() {
    // Each comes while the cables of the one before are still fading.
    let build = |nodes: usize| {
        let mut w = Write::default();
        let mut chain = vec![w.node("test_tone", &[("pitch", still(50.0))])];
        for i in 0..4 {
            let level = w.node("level", &[]);
            if nodes >> i & 1 == 1 {
                chain.push(level);
            }
        }
        chain.push(w.node("out", &[]));
        w.chain(&chain);
        w.plan(tempo(120.0), *chain.last().unwrap())
    };
    let asks: Vec<_> = (0..15)
        .map(|i| change(10_000 + i * 70, build(i * 7 % 16), When::Now))
        .collect();
    let heard = play_on(build(0), START, &asks, 24_000);
    let whole = play_on(build(0), START, &[], 24_000);
    let jumps = heard.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    let most = jumps.fold(0.0, f32::max);
    // Several fade at once, each by 1/224 a sample at most.
    assert!(most < 0.03, "it jumped by {most}");
    let end = (heard.last().unwrap()[0] - whole.last().unwrap()[0]).abs();
    assert!(end < 1e-4, "{end}");
}
