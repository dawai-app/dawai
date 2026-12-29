//! Some bars of a song that go round, as they're heard. crates/stage has the rules, and tests them.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::{AddNode, By, ClipAt, Id, Kind, NewClip, NewNote, Place, RowAt, SongDraft, Step, Who};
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

/// On from the start with the song before it, it sounds as if it had been turned on once the song was in it. A jump past it sounds
/// as one with no loop, and the loop stays on.
#[test]
fn from_before_it_the_song_plays_into_it_and_a_jump_past_it_leaves_it_on() {
    // The song has two bars with something in them, and plays on after those.
    let [mut early, mut late] = [(); 2].map(|()| {
        let mut open = open();
        let end = Step::set(Id::SONG, "end", Ticks::from_quarters(400.0));
        open.edit(vec![end], person()).unwrap();
        open
    });
    let second = bars(&early, 2, 2);
    early.cue("loop", second.clone(), person()).unwrap();
    assert_eq!(early.sounding().at, Ticks(0));
    early.play().unwrap();
    late.play().unwrap();
    let first = sample(&late, bar(&late, 2)) + 5_000;
    let mut sound = played(&mut late, first);
    late.cue("loop", second, person()).unwrap();
    // Bars 1 and 2, and then bar 2 three times more.
    let all = sample(&late, bar(&late, 6));
    sound.extend(played(&mut late, all - first));
    let heard = played(&mut early, all);
    assert!(heard[first..].iter().any(|x| x[0].abs() > 0.05));
    assert_eq!(differs(&heard, &sound), None);

    // Both have gone round now, and only one of them still has a loop when it jumps.
    let off = vec![Act::Loop(Loops::Off)];
    late.cue("off", off, person()).unwrap();
    let [one, other] = [&mut early, &mut late].map(|open: &mut OpenSong| {
        // Until turning it off is heard, or the jump would come after that.
        let mut sound = played(open, 5_000);
        let to = bar(open, 6);
        open.jump(to).unwrap();
        sound.extend(played(open, 60_000));
        sound
    });
    assert_eq!(differs(&one, &other), None);
    assert!(early.stage().looping().is_some_and(|now| now.is_on));
    for open in [&mut early, &mut late] {
        assert!(open.sounding().at >= bar(open, 6));
        assert_eq!(open.stage().course().goes_round(), None);
        let how = open.how_are_you();
        assert_eq!((how.refused, how.late), (None, Default::default()));
    }
}

/// Turned off just before the end of the last bar, the song goes on past it as if it had never gone round.
#[test]
fn turned_off_it_plays_on() {
    let mut loops = open();
    let mut plain = open();
    for each in [&mut loops, &mut plain] {
        // Or it would stop by itself.
        let end = Step::set(Id::SONG, "end", Ticks::from_quarters(400.0));
        each.edit(vec![end], person()).unwrap();
    }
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

fn tune(open: &OpenSong) -> song::Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let is_it = |id: &song::Id| records.name(*id) == Some("Tune");
    tracks.find(is_it).unwrap()
}

/// A clip for the tune, with a chord that's held for all of its two bars.
fn with_a_chord(open: &mut OpenSong, to: impl Fn(song::Id) -> ClipAt) -> song::Id {
    let tune = tune(open);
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

/// How long bar 1 is, and what was heard of bars 1 and 2 going round, six bars in all.
struct Heard {
    bar: usize,
    /// Four bars go in before them on the bar line after bar 1, and come out again with an undo in the middle of the fourth bar.
    moved: Vec<[f32; 2]>,
    /// Nothing is done, and the same with those bars there from the start.
    same: Vec<[f32; 2]>,
    later: Vec<[f32; 2]>,
}

fn puts_bars_in(open: &mut OpenSong, ask: Ask) -> u64 {
    let long = Ticks(4 * 4 * 960);
    does(open, ask, |draft| {
        draft.insert_bars(Ticks(0), long, &[]).unwrap()
    })
    .1
}

fn moved_and_not(set_up: impl Fn(&mut OpenSong)) -> Heard {
    let [mut moved, mut same, mut later] = [false, false, true].map(|is_later| {
        let mut open = open();
        let first = if is_later { 5 } else { 1 };
        if is_later {
            puts_bars_in(&mut open, person());
        }
        let two = bars(&open, first, first + 1);
        open.cue("loop", two, person()).unwrap();
        let begins = bar(&open, first);
        open.jump(begins).unwrap();
        set_up(&mut open);
        open.play().unwrap();
        open
    });
    let bar_long = sample(&same, bar(&same, 2));
    let mut sound = played(&mut moved, bar_long / 2);
    let number = puts_bars_in(&mut moved, agent().at(When::Bar));
    sound.extend(played(&mut moved, 3 * bar_long));
    assert_eq!(moved.stage().looping().unwrap().from, bar(&moved, 5));
    assert!(moved.sounding().at >= bar(&moved, 5));
    moved.undo(number, person()).unwrap();
    let left = 6 * bar_long - sound.len();
    sound.extend(played(&mut moved, left));
    let how = moved.how_are_you();
    assert_eq!((how.refused, how.late), (None, Default::default()));
    let [same, later] = [&mut same, &mut later].map(|open| played(open, 6 * bar_long));
    Heard {
        bar: bar_long,
        moved: sound,
        same,
        later,
    }
}

#[test]
fn a_jump_after_bars_went_in_and_then_a_pause_stands_where_it_went() {
    let mut open = open();
    open.cue("loop", bars(&open, 1, 2), person()).unwrap();
    open.play().unwrap();
    played(&mut open, 20_000);
    puts_bars_in(&mut open, person());
    let to = bar(&open, 6);
    open.jump(to).unwrap();
    // Nothing more was heard.
    open.pause().unwrap();
    assert_eq!(open.stage().now().song, to);
}

/// The largest step from one sample to the next, and the loudest sample.
fn step_and_peak(sound: &[[f32; 2]]) -> (f32, f32) {
    let steps = sound.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    let peak = sound.iter().map(|x| x[0].abs()).fold(0.0, f32::max);
    (steps.fold(0.0, f32::max), peak)
}

#[test]
fn bars_put_in_before_it_and_taken_out_leave_the_music_as_it_was() {
    the_music_stays_as_it_was(Some("a held chord"));
}

#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn bars_put_in_before_it_and_taken_out_leave_the_music_as_it_was_in_full() {
    the_music_stays_as_it_was(None);
}

/// A note's own chance goes by where it's written, so a song with those bars sounds a little different. That's why there are two
/// to compare with.
fn the_music_stays_as_it_was(only: Option<&str>) {
    let nothing_held = |_: &mut OpenSong| {};
    let echo = |open: &mut OpenSong| {
        let add = AddNode {
            place: Place::In(tune(open)),
            is: "delay".into(),
            name: "Echo".into(),
            box_name: String::new(),
            set: vec![],
        };
        does(open, person(), |draft| draft.add_node(add).unwrap());
    };
    let launched = |open: &mut OpenSong| {
        let row = || RowAt::New("Row".into());
        let clip = with_a_chord(open, |track| ClipAt::Grid { track, row: row() });
        let all = open.stage().song().records().of(Kind::Track);
        let mut quiet: Vec<Act> = all.map(|(track, _)| Act::Silence { track }).collect();
        quiet.retain(|act| *act != Act::Silence { track: tune(open) });
        quiet.push(Act::Launch { clip });
        let ask = person().at(When::Now);
        open.cue("only this", quiet, ask).unwrap();
    };
    let held = |open: &mut OpenSong| {
        let (at, long) = (open.stage().looping().unwrap().from, None);
        with_a_chord(open, |track| ClipAt::Song { track, at, long });
    };
    // How many bars after each move something from before it can still ring.
    let all: [(&str, f64, &dyn Fn(&mut OpenSong)); 4] = [
        ("short notes", 0.0, &nothing_held),
        ("an echo", 0.5, &echo),
        ("a launched chord", 1.5, &launched),
        ("a held chord", 1.5, &held),
    ];
    for (what, rings, set_up) in all {
        if only.is_some_and(|only| only != what) {
            continue;
        }
        let Heard {
            bar,
            moved,
            same,
            later,
        } = moved_and_not(set_up);
        let is_like = |other: &[[f32; 2]], from: f64, to: f64| {
            let [from, to] = [from, to].map(|bars| (bars * bar as f64) as usize);
            let each = moved[from..to].iter().zip(&other[from..to]);
            let apart = each.map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
            // Voices can be added up in another order.
            assert!(apart < 1e-6, "{what}: {apart} from sample {from} to {to}");
        };
        // To the last sample, and the undo was in the middle of a bar.
        is_like(&same, 0.0, 1.0);
        is_like(&later, 1.0 + rings, 3.5);
        is_like(&same, 4.0 + rings, 6.0);
        // What's held begins again where it is, so that dips. Nothing clicks or gets louder.
        let [is, one, other] = [&moved, &same, &later].map(|sound| step_and_peak(sound));
        println!("{what}: step and peak {is:?}, and not moved {one:?} and {other:?}");
        assert!(one.1 > 0.05);
        assert!(is.0 < 1.2 * one.0.max(other.0), "{what}");
        assert!(is.1 < 1.2 * one.1.max(other.1), "{what}");
    }
}
