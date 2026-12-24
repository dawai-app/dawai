//! Some bars of a song that go round, as they're heard. crates/stage has the rules, and tests them.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::{By, Kind, Step, Who};
use stage::{Act, Ask, Loops};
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
