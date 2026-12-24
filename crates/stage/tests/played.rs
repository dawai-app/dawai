//! Which bars were played with the sound on since a change landed.
use song::{By, Id, Kind, Song, Step, Who};
use stage::{Act, Ask, Loops, PlayedSince, Press, Since, Stage, When};
use time::{Next, Ticks};

mod common;

/// At 120 beats a minute.
const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn new() -> Stage {
    Stage::new(Song::new(common::all_nodes()), 48_000.0)
}

fn names(stage: &mut Stage, name: &str, who: &str) -> u64 {
    let step = Step::set(Id::SONG, "name", name);
    let asked = stage.edit(vec![step], Ask::person(by(who)));
    asked.unwrap().unwrap().number
}

fn presses(stage: &mut Stage, press: Press, does: impl FnOnce(&mut Stage)) {
    stage.is_pressed(by("p1"), press);
    does(stage);
    stage.press_is_over();
}

/// A player begins where the song is, and it's heard or not.
fn plays(stage: &mut Stage, is_on: bool) {
    presses(stage, Press::Play, Stage::play);
    stage.sound_goes(stage.now().running, is_on);
}

/// So many bars more, at 120 beats a minute.
fn goes_on(stage: &mut Stage, bars: f64) {
    let to = stage.played() + (bars * SAMPLES as f64) as i64;
    stage.play_to(to);
}

/// It's paused, and this many ticks of what was played weren't heard.
fn pauses(stage: &mut Stage, back: i64) {
    presses(stage, Press::Pause, |stage| {
        stage.pause();
        let now = stage.now();
        let (tick, running) = (Ticks(now.song.0 - back), Ticks(now.running.0 - back));
        stage.was_heard_to(Next { tick, running });
    });
}

fn since(stage: &Stage, number: u64) -> Option<(Since, Vec<i64>)> {
    let said = stage.played_since(number, stage.now().running);
    said.map(|PlayedSince { since, bars }| (since, bars))
}

fn landed(bars: &[i64]) -> Option<(Since, Vec<i64>)> {
    Some((Since::Landed, bars.to_vec()))
}

#[test]
fn a_bar_counts_if_all_of_it_was_played_with_the_sound_on() {
    let mut stage = new();
    let number = names(&mut stage, "One", "a1"); // it lands while paused
    assert_eq!(since(&stage, number), landed(&[]));
    plays(&mut stage, false);
    goes_on(&mut stage, 1.5);
    assert_eq!(since(&stage, number), landed(&[]), "it was silent");
    // "Hear it", in the middle of bar 2.
    stage.sound_goes(stage.now().running, true);
    goes_on(&mut stage, 1.0);
    assert_eq!(since(&stage, number), landed(&[]));
    goes_on(&mut stage, 1.0);
    assert_eq!(since(&stage, number), landed(&[3]));
    // What's played and not heard yet doesn't count.
    let heard = Ticks(3 * BAR - 1);
    assert_eq!(stage.played_since(number, heard).unwrap().bars, []);
    // The sound goes off in the middle of bar 4, and on again in bar 6.
    pauses(&mut stage, 0);
    plays(&mut stage, false);
    goes_on(&mut stage, 2.0);
    assert_eq!(since(&stage, number), landed(&[3]));
    pauses(&mut stage, 0);
    plays(&mut stage, true);
    goes_on(&mut stage, 1.5);
    assert_eq!(since(&stage, number), landed(&[3, 7]));
}

#[test]
fn a_pause_doesnt_break_a_bar_and_a_jump_does() {
    let mut stage = new();
    let number = names(&mut stage, "One", "a1");
    plays(&mut stage, true);
    goes_on(&mut stage, 2.5);
    // The clock goes back over what nobody heard.
    pauses(&mut stage, 40);
    plays(&mut stage, true);
    goes_on(&mut stage, 1.0);
    assert_eq!(since(&stage, number), landed(&[1, 2, 3]));
    presses(&mut stage, Press::Jump, |stage| stage.jump(Ticks(9 * BAR)));
    goes_on(&mut stage, 1.0);
    assert_eq!(since(&stage, number), landed(&[1, 2, 3, 10]));
    // Bars 11 and 12 go round, and it's in the middle of 12 the third time.
    let act = Act::Loop(Loops::These {
        from: Ticks(10 * BAR),
        to: Ticks(12 * BAR),
    });
    stage.cue("loop", vec![act], Ask::person(by("p1"))).unwrap();
    goes_on(&mut stage, 5.5);
    assert_eq!(since(&stage, number), landed(&[1, 2, 3, 10, 12, 11]));
}

#[test]
fn the_last_change_is_the_one_that_landed_last() {
    let mut stage = new();
    let me = Who::new("a1");
    assert_eq!(stage.last_landed_by(&me), None);
    plays(&mut stage, true);
    goes_on(&mut stage, 0.25);
    // It waits for the next bar, and a newer one lands at once.
    let slower = Step::set(Id::new(Kind::Tempo, 1), "bpm", 60.0);
    let ask = Ask::agent(by("a1")).at(When::Bar);
    let waits = stage.edit(vec![slower], ask).unwrap().unwrap().number;
    assert_eq!(stage.last_landed_by(&me), None);
    assert_eq!(since(&stage, waits), None);
    let newer = names(&mut stage, "One", "a1");
    names(&mut stage, "Two", "p1");
    assert_eq!(stage.last_landed_by(&me), Some(newer));
    // At 60 beats a minute each bar takes twice as long.
    goes_on(&mut stage, 0.75);
    goes_on(&mut stage, 4.5);
    assert_eq!(stage.last_landed_by(&me), Some(waits));
    assert_eq!(since(&stage, waits), landed(&[2, 3]));

    stage.undo(waits, Ask::person(by("p1"))).unwrap();
    assert_eq!(stage.last_landed_by(&me), Some(newer));
    let undo = names(&mut stage, "Three", "a1");
    let undo = stage.undo(undo, Ask::person(by("a1"))).unwrap().number;
    assert_eq!(stage.last_landed_by(&me), Some(undo), "an undo counts");
    // One that's taken back before it lands never counts, and neither does what took it back.
    let last = Step::set(Id::new(Kind::Tempo, 1), "bpm", 90.0);
    let ask = Ask::agent(by("a1")).at(When::Bar);
    let waits = stage.edit(vec![last], ask).unwrap().unwrap().number;
    stage.cancel(waits, by("a1")).unwrap();
    assert_eq!(stage.last_landed_by(&me), Some(undo));
}

/// The change stays landed when the clock goes back to before it. So the bar it landed in counts, if that's played after it.
#[test]
fn a_pause_right_after_a_landing_takes_no_bar_away() {
    let mut stage = new();
    plays(&mut stage, true);
    stage.play_to(SAMPLES + 100);
    let number = names(&mut stage, "One", "a1");
    pauses(&mut stage, 10);
    assert!(stage.now().running < Ticks(BAR));
    plays(&mut stage, true);
    goes_on(&mut stage, 1.1);
    assert_eq!(since(&stage, number), landed(&[2]));
}

#[test]
fn it_goes_back_to_when_the_song_was_opened_and_ten_minutes_of_playing_at_most() {
    let mut song = Song::new(common::all_nodes());
    let name = |name: &str| vec![Step::set(Id::SONG, "name", name)];
    let old = song.edit(name("Old"), by("a1")).unwrap().unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    assert_eq!(stage.last_landed_by(&Who::new("a1")), Some(old));
    let number = names(&mut stage, "New", "a2");
    plays(&mut stage, true);
    goes_on(&mut stage, 1.5);
    assert_eq!(since(&stage, old), Some((Since::Opened, vec![1])));
    assert_eq!(since(&stage, number), landed(&[1]));
    // Bars take two seconds, so ten minutes are 300.
    for _ in 0..350 {
        goes_on(&mut stage, 1.0);
    }
    for (_, number) in [("a1", old), ("a2", number)] {
        let (since, bars) = since(&stage, number).unwrap();
        assert_eq!(since, Since::TooLongAgo);
        assert!((298..=301).contains(&bars.len()), "{}", bars.len());
        assert_eq!(bars.last(), Some(&351));
    }
    // Old entries go once there are a thousand new ones.
    for n in 0..1_100 {
        names(&mut stage, &format!("Song {n}"), "p1");
    }
    assert!(
        stage
            .log_since(0)
            .all(|one| one.number != number || one.noted.is_none())
    );
    assert_eq!(stage.last_landed_by(&Who::new("a2")), Some(number));
    assert_eq!(since(&stage, number).unwrap().0, Since::TooLongAgo);
}
