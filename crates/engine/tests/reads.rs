//! What nodes show in a render, for whoever tells it which to read.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Shows a number, and neither takes nor gives sound.
mod says {
    use kit::*;
    node! {
        id: "test_says", name: "Says", about: "Shows 7.", takes: [], gives: Control,
        settings: {}
        shows: { seven: Percent(0.0..100.0), "Always 7."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.show(Shows::seven, Wide::all(7.0));
        }
    }
}

/// Shows the note it plays, and gives a steady sound.
mod key {
    use kit::*;
    node! {
        id: "test_key", name: "Key", about: "Shows its key.", takes: [notes], gives: Sound,
        settings: {}
        shows: { key: Pitch(0.0..127.0), "Which key it plays."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(0.1)); BLOCK];
            io.show(Shows::key, io.note.number);
        }
    }
}

fn renders(plan: &Plan) -> Render {
    let ready = Ready::new(plan.clone(), RATE).unwrap();
    Render::new(ready, START, &[], &[]).unwrap()
}

/// The next so many samples in pieces of these lengths, and what's read of them. It fails if that reserves memory.
fn goes(render: &mut Render, samples: usize, pieces: &[usize]) -> (Vec<[f32; 2]>, Vec<InBlock>) {
    let (mut sound, mut read) = (Vec::with_capacity(samples), Vec::with_capacity(samples));
    let mut lengths = pieces.iter().cycle();
    let before = kit::CountMemory::uses();
    while sound.len() < samples {
        let most = (*lengths.next().unwrap()).min(samples - sound.len());
        let (heard, now) = render.next_read(most);
        sound.extend_from_slice(&heard[0]);
        read.extend_from_slice(now);
    }
    assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
    (sound, read)
}

/// The least and the most of one number over all blocks.
fn span(read: &[InBlock], which: usize) -> Option<[f32; 2]> {
    let its = read.iter().filter(|one| one.0 == which);
    its.map(|one| one.1)
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

#[test]
fn steady_sounds_are_turned_down_by_what_is_worked_out_by_hand_whatever_comes_after() {
    let still = Set::Still;
    let mut w = Write::default();
    // It gives 1, which is 18 dB over the threshold. At 4 to 1 that's 13.5 dB down. The makeup isn't in it.
    let steady = w.node("test_level", &[]);
    let glue = w.node("compressor", &[("makeup", still(9.0))]);
    let tape = w.node("drive", &[]);
    w.chain(&[steady, glue, tape]);
    w.track();
    // Pushed 12 dB over a ceiling at -1 dB.
    let tone = w.node("test_tone", &[]);
    let limit = w.node("limiter", &[("push", still(12.0))]);
    let second = w.node("level", &[("level", still(-9.0))]);
    w.chain(&[tone, limit, second]);
    let mix = w.node("in", &[]);
    w.chain(&[tape, mix]);
    w.chain(&[second, mix]);
    let mut render = renders(&w.plan(tempo(120.0), mix));
    render.skip(48_000);
    let numbers = render.read(&[limit, tape, glue, NodeId(99)]);
    let numbers: Vec<_> = numbers.iter().map(|(node, of)| (*node, of.id)).collect();
    let all = [
        (glue, "turned_down"),
        (tape, "distortion"),
        (limit, "turned_down"),
    ];
    assert_eq!(numbers, all);
    let (_, read) = goes(&mut render, 48_000, &[512]);
    assert_eq!(read.len(), 3 * 48_000 / 32, "every block counts once");
    for (which, down) in [(0, 13.5), (2, 13.0)] {
        let [least, most] = span(&read, which).unwrap();
        near(least, down, 0.2);
        near(most, down, 0.2);
    }
}

#[test]
fn the_sound_is_the_same_with_and_without_reading_however_long_the_pieces_are() {
    let mut w = Write::default();
    let kick = w.node("test_kick", &[("hit", changes([960, 2_880, 4_800]))]);
    let gate = w.node("gate", &[]);
    let glue = w.node("compressor", &[]);
    let limit = w.node("limiter", &[("push", Set::Still(6.0))]);
    w.chain(&[kick, gate, glue, limit]);
    let plan = w.plan(tempo(97.31), limit);
    let (without, nothing) = goes(&mut renders(&plan), 100_000, &[512]);
    assert_eq!(nothing, []);
    let of = [gate, glue, limit];
    let read = |pieces: &[usize]| {
        let mut render = renders(&plan);
        assert_eq!(render.read(&of).len(), 3);
        goes(&mut render, 100_000, pieces)
    };
    let (whole, all) = read(&[512]);
    let (parts, same) = read(&[1, 31, 32, 33, 700, 5]);
    assert!(whole == without && parts == without);
    assert!(all == same && !all.is_empty());
    // Told to read nothing, it's as if it had never been.
    let mut render = renders(&plan);
    render.read(&of);
    assert!(render.read(&[]).is_empty());
    let (sound, none) = goes(&mut render, 100_000, &[512]);
    assert!(sound == without && none.is_empty());
}

#[test]
fn only_blocks_with_sound_count_and_none_that_are_skipped() {
    let mut w = Write::default();
    // It's loud for a beat, silent for one, and then too quiet for the compressor.
    let loud = curve(&[(-1, 0.0), (960, -60.0), (1_920, -30.0)], Then::Hold);
    let steady = w.node("test_level", &[("x", loud)]);
    let glue = w.node("compressor", &[("release", Set::Still(2_000.0))]);
    w.chain(&[steady, glue]);
    let plan = w.plan(tempo(120.0), glue);
    let mut render = renders(&plan);
    render.read(&[glue]);
    let (_, first) = goes(&mut render, 24_000, &[512]);
    let (_, silent) = goes(&mut render, 23_000, &[512]);
    assert!(first.len() > 730, "{}", first.len());
    // The setting takes a few ms to get to silence.
    assert!(silent.len() < 20, "{} blocks", silent.len());
    assert!(span(&first, 0).unwrap()[1] > 13.0);
    // It lets go for two seconds while quiet sound goes through, and that's skipped.
    render.skip(480_000);
    let (_, quiet) = goes(&mut render, 24_000, &[512]);
    let [_, most] = span(&quiet, 0).unwrap();
    assert!(quiet.len() == 750 && most < 0.2, "{most}");
}

#[test]
fn nothing_that_is_skipped_is_told_afterwards() {
    let mut w = Write::default();
    let steady = w.node("test_level", &[]);
    let glue = w.node("compressor", &[]);
    w.chain(&[steady, glue]);
    let mut render = renders(&w.plan(tempo(120.0), glue));
    render.read(&[glue]);
    render.skip(48_000);
    // As many as there are blocks in this one piece.
    assert_eq!(render.next_read(512).1.len(), 16);
}

#[test]
fn a_shut_gate_counts_while_sound_comes_into_it_and_one_that_is_off_never() {
    for (on, blocks) in [(true, 750), (false, 0)] {
        let mut w = Write::default();
        let steady = w.node("test_level", &[("x", Set::Still(-40.0))]);
        let gate = w.node("gate", &[]);
        w.find(gate).on = on;
        w.chain(&[steady, gate]);
        let mut render = renders(&w.plan(tempo(120.0), gate));
        render.read(&[gate]);
        let (_, read) = goes(&mut render, 24_000, &[512]);
        assert_eq!(read.len(), blocks);
        assert!(read.iter().all(|one| one.1 == [100.0; 2]));
    }
}

#[test]
fn in_a_notes_box_every_voice_counts_while_it_plays() {
    let mut w = Write::default();
    let notes = w.notes_box(&[("release", Set::Still(5.0))]);
    let key = w.inside(notes, "test_key", &[]);
    w.chain(&[key, notes]);
    // From 0.25 to 0.5 seconds both sound, and nothing does after three quarters of one.
    w.plays(once([note(0, 960, 60, 127), note(480, 960, 64, 127)]));
    let mut render = renders(&w.plan(tempo(120.0), notes));
    assert_eq!(render.read(&[key]).len(), 1);
    let mut next = |samples| span(&goes(&mut render, samples, &[512]).1, 0);
    assert_eq!(next(11_000), Some([60.0; 2]));
    next(2_000);
    assert_eq!(next(9_000), Some([60.0, 64.0]));
    next(4_000);
    assert_eq!(next(9_000), Some([64.0; 2]));
    next(3_000);
    assert_eq!(next(9_000), None);
}

#[test]
fn a_node_without_any_sound_counts_all_the_time() {
    let mut w = Write::default();
    let says = w.node("test_says", &[]);
    let level = w.node("test_level", &[]);
    w.cable(says, level, Goes::Setting("x", 1.0));
    let mut render = renders(&w.plan(tempo(120.0), level));
    render.read(&[says]);
    let (_, read) = goes(&mut render, 3_200, &[512]);
    assert_eq!(read, vec![(0, [7.0; 2]); 100]);
}
