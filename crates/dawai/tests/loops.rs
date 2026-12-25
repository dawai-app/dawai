//! Some bars of a song that go round, as they're heard. crates/stage has the rules, and tests them.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::{AddNode, By, ClipAt, Kind, NewClip, NewNote, Place, RowAt, SongDraft, Step, Who};
use stage::{Act, Ask, Loops, When};
use time::{BarBeat, Ticks};

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

/// At 120 beats a minute, so that every bar is a whole number of samples.
fn open() -> OpenSong {
    let mut open = OpenSong::new(test_song(3).unwrap(), Moves::Steps);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let step = Step::set(tempo.unwrap().0, "bpm", 120.0);
    open.edit(vec![step], person()).unwrap();
    open
}

fn bar(open: &OpenSong, bar: i64) -> Ticks {
    let map = open.stage().time_map();
    map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).unwrap()
}

fn sample(open: &OpenSong, at: Ticks) -> usize {
    let seconds = open.stage().time_map().seconds(at).0;
    (seconds * f64::from(RATE)).round() as usize
}

fn bars(open: &OpenSong, first: i64, last: i64) -> Vec<Act> {
    let (from, to) = (bar(open, first), bar(open, last + 1));
    vec![Act::Loop(Loops::These { from, to })]
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let took = |piece: &[[f32; 2]]| sound.extend_from_slice(piece);
    open.go_on(samples, took).unwrap();
    sound
}

/// The first sample that isn't the same.
fn differs(one: &[[f32; 2]], other: &[[f32; 2]]) -> Option<usize> {
    one.iter().zip(other).position(|(a, b)| a != b)
}

/// Turned on in the middle or right from the start, it's the same sound to the last sample, five times round.
#[test]
fn it_sounds_the_same_whenever_it_was_turned_on() {
    let mut early = open();
    let two = bars(&early, 1, 2);
    early.cue("loop", two.clone(), person()).unwrap();
    early.play().unwrap();
    let mut late = open();
    late.play().unwrap();
    let first = sample(&late, bar(&late, 2));
    let mut sound = played(&mut late, first);
    late.cue("loop", two, person()).unwrap();
    let all = 5 * sample(&late, bar(&late, 3));
    sound.extend(played(&mut late, all - first));
    let should = played(&mut early, all);
    assert!(should.iter().any(|x| x[0].abs() > 0.05));
    assert_eq!(differs(&sound, &should), None);
    for open in [&mut early, &mut late] {
        let how = open.how_are_you();
        assert_eq!((how.refused, how.late), (None, Default::default()));
        assert!(open.sounding().at < bar(open, 3));
    }
}

/// From outside it's a jump on the next bar line, and the sound is there on the same sample as with a jump and the loop.
#[test]
fn from_outside_it_jumps_on_the_next_bar_line() {
    let play = |acts: &dyn Fn(&OpenSong) -> Vec<Act>| {
        let mut open = open();
        open.play().unwrap();
        played(&mut open, 5_000);
        let acts = acts(&open);
        let asked = open.cue("loop", acts, agent()).unwrap();
        let lands = asked.waiting.unwrap().lands.unwrap();
        assert_eq!(lands.running, bar(&open, 2));
        let much = 3 * sample(&open, bar(&open, 3));
        let sound = played(&mut open, much);
        assert!((bar(&open, 5)..bar(&open, 7)).contains(&open.sounding().at));
        sound
    };
    let loops = play(&|open| bars(open, 5, 6));
    let jumps = play(&|open| {
        let from = Some(bar(open, 5));
        let play = vec![Act::Play { from }];
        play.into_iter().chain(bars(open, 5, 6)).collect()
    });
    assert_eq!(differs(&loops, &jumps), None);
}

/// Turned off just before the end of the last bar, the song goes on past it as if it had never gone round.
#[test]
fn turned_off_it_plays_on() {
    let mut loops = open();
    let mut plain = open();
    let two = bars(&loops, 1, 2);
    loops.cue("loop", two, person()).unwrap();
    loops.play().unwrap();
    plain.play().unwrap();
    let end = sample(&plain, bar(&plain, 3));
    let before = end - 3_000;
    assert_eq!(
        differs(&played(&mut loops, before), &played(&mut plain, before)),
        None
    );
    let off = vec![Act::Loop(Loops::Off)];
    loops.cue("off", off, person()).unwrap();
    let (one, other) = (played(&mut loops, end), played(&mut plain, end));
    assert_eq!(differs(&one, &other), None);
    assert!(loops.sounding().at > bar(&loops, 3));
    assert!(loops.stage().looping().is_some_and(|now| !now.is_on));
}

/// Paused inside the loop and played again. It goes on round, on the same samples as when it's started there.
#[test]
fn play_after_a_pause_goes_on_round() {
    let mut open = open();
    let two = bars(&open, 1, 2);
    open.cue("loop", two.clone(), person()).unwrap();
    open.play().unwrap();
    let end = sample(&open, bar(&open, 3));
    // Once round, and most of the second time.
    played(&mut open, 2 * end - 20_000);
    open.pause().unwrap();
    let at = open.sounding().at;
    assert!(at < bar(&open, 3));
    played(&mut open, 8 * RATE as usize); // what still rings
    open.play().unwrap();
    // As long as it takes for an edit by hand to be heard.
    played(&mut open, 32 + 288 + 144);
    let mut new = self::open();
    new.cue("loop", two, person()).unwrap();
    new.jump(at).unwrap();
    new.play().unwrap();
    let [heard, should] = [&mut open, &mut new].map(|each| played(each, end + 40_000));
    let apart = heard.iter().zip(&should).map(|(a, b)| (a[0] - b[0]).abs());
    let apart = apart.fold(0.0, f32::max);
    assert!(apart < 0.001, "{apart}");
    assert!(should.iter().any(|x| x[0].abs() > 0.05));
    assert!(open.sounding().at < bar(&open, 3));
}

/// It isn't in the song: what's rendered goes straight through, and there's nothing to undo.
#[test]
fn it_is_not_in_the_song() {
    let mut open = open();
    let before = open.stage().song().since(0).count();
    let rendered = |open: &OpenSong| {
        let mut sound = vec![];
        open.to_render()
            .run(|piece| sound.extend_from_slice(piece))
            .unwrap();
        sound
    };
    let plain = rendered(&open);
    let one = bars(&open, 1, 1);
    open.cue("loop", one, person()).unwrap();
    open.play().unwrap();
    played(&mut open, 200_000);
    assert_eq!(open.stage().song().since(0).count(), before);
    assert_eq!(differs(&rendered(&open), &plain), None);
}

fn does<T>(open: &mut OpenSong, ask: Ask, make: impl FnOnce(&mut SongDraft) -> T) -> (T, u64) {
    let (made, steps, moved_bars) = open.make_steps(|song| {
        let mut draft = song.draft();
        let made = make(&mut draft);
        let (steps, outcome) = draft.done();
        (made, steps, outcome.moved_bars)
    });
    let asked = open
        .edit(steps, Ask { moved_bars, ..ask })
        .unwrap()
        .unwrap();
    (made, asked.number)
}

/// The tune's own clip, and with a chord that's held for all of its two bars.
fn with_a_chord(open: &mut OpenSong, to: impl Fn(song::Id) -> ClipAt) -> song::Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let tune = tracks.find(|id| records.name(*id) == Some("Tune")).unwrap();
    let note = |pitch| NewNote {
        at: Ticks(0),
        pitch,
        len: Ticks(8 * 960),
        vel: 100,
    };
    let clip = NewClip {
        name: "Chord".into(),
        repeats: Ticks(8 * 960),
        from: Ticks(0),
        notes: vec![note(57), note(60), note(64)],
        curves: vec![],
        signature: None,
        to: to(tune),
    };
    does(open, person(), |draft| draft.put_clip(clip).unwrap().clip).0
}

/// Bars 1 and 2 go round. Four bars go in before them on the bar line in the middle, and come out again with an undo in the
/// middle of a bar. Gives what was heard, and the same with nothing done.
fn moved_and_not(set_up: impl Fn(&mut OpenSong)) -> [Vec<[f32; 2]>; 2] {
    let [mut moved, mut same] = [(); 2].map(|()| {
        let mut open = open();
        set_up(&mut open);
        let two = bars(&open, 1, 2);
        open.cue("loop", two, person()).unwrap();
        open.play().unwrap();
        open
    });
    let long = sample(&same, bar(&same, 2));
    let mut sounds = [&mut moved, &mut same].map(|open| played(open, long / 2));
    let ask = agent().at(When::Bar);
    let long_bars = Ticks(4 * 4 * 960);
    let (_, number) = does(&mut moved, ask, |draft| {
        draft.insert_bars(Ticks(0), long_bars, &[]).unwrap()
    });
    for (open, sound) in [&mut moved, &mut same].into_iter().zip(&mut sounds) {
        sound.extend(played(open, 4 * long));
    }
    assert_eq!(moved.stage().looping().unwrap().from, bar(&moved, 5));
    assert!(moved.sounding().at >= bar(&moved, 5));
    moved.undo(number, person()).unwrap();
    for (open, sound) in [&mut moved, &mut same].into_iter().zip(&mut sounds) {
        sound.extend(played(open, 4 * long));
        let how = open.how_are_you();
        assert_eq!((how.refused, how.late), (None, Default::default()));
    }
    assert_eq!(moved.sounding().at, same.sounding().at);
    sounds
}

/// The largest step from one sample to the next, and the loudest sample.
fn step_and_peak(sound: &[[f32; 2]]) -> (f32, f32) {
    let steps = sound.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    let peak = sound.iter().map(|x| x[0].abs()).fold(0.0, f32::max);
    (steps.fold(0.0, f32::max), peak)
}

#[test]
fn bars_put_in_before_it_and_taken_out_leave_the_music_as_it_was() {
    let nothing_held = |_: &mut OpenSong| {};
    let echo = |open: &mut OpenSong| {
        let records = open.stage().song().records();
        let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
        let tune = tracks.find(|id| records.name(*id) == Some("Tune")).unwrap();
        let add = AddNode {
            place: Place::Last(tune),
            is: "delay".into(),
            name: "Echo".into(),
            box_name: String::new(),
            set: vec![],
        };
        does(open, person(), |draft| draft.add_node(add).unwrap());
    };
    // A clip from the grid goes by the running clock, so its held chord isn't let go at all.
    let launched = |open: &mut OpenSong| {
        let row = || RowAt::New("Row".into());
        let clip = with_a_chord(open, |track| ClipAt::Grid { track, row: row() });
        open.cue("launch", vec![Act::Launch { clip }], person().at(When::Now))
            .unwrap();
    };
    let held = |open: &mut OpenSong| {
        let long = None;
        let at = Ticks(0);
        with_a_chord(open, |track| ClipAt::Song { track, at, long });
    };
    let all: [(&str, &dyn Fn(&mut OpenSong)); 4] = [
        ("short notes", &nothing_held),
        ("an echo", &echo),
        ("a launched chord", &launched),
        ("a held chord", &held),
    ];
    for (what, set_up) in all {
        let [moved, same] = moved_and_not(set_up);
        let (first, apart) = (differs(&moved, &same), apart(&moved, &same));
        let (step, peak) = step_and_peak(&moved);
        let (its_step, its_peak) = step_and_peak(&same);
        println!(
            "{what}: first other sample {first:?}, {apart} apart, step {step} and {its_step}, peak {peak} and {its_peak}"
        );
        assert!(its_peak > 0.05);
        // What's held begins again where it is, so that dips. Nothing clicks or gets louder.
        assert!(step < 1.2 * its_step && peak < 1.1 * its_peak, "{what}");
    }
}

fn apart(one: &[[f32; 2]], other: &[[f32; 2]]) -> f32 {
    let each = one.iter().zip(other).map(|(a, b)| (a[0] - b[0]).abs());
    each.fold(0.0, f32::max)
}
