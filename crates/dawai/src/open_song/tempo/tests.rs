//! The stage's clock and the player's say the same while someone moves the tempo, and it sounds like it should. The player has
//! its own tests in `engine`, and the stage in `crates/stage/tests/tempo.rs`.
use super::super::{Moves, OpenSong};
use song::random::Dice;
use song::{By, Id, Kind, Step, Who};
use stage::{Act, Ask, Long, Loops, When};
use time::Ticks;

const BAR: i64 = 3_840;

fn hand() -> Who {
    Who::new("p1")
}

fn person() -> Ask {
    Ask::person(By::new(&hand(), 0, 1))
}

fn open(number: u32) -> OpenSong {
    let mut song = crate::test_song(number).unwrap();
    // Far behind its clips, so that it plays on after them.
    let end = Step::set(Id::SONG, "end", Ticks(10_000 * BAR));
    song.edit(vec![end], By::new(&hand(), 0, 1)).unwrap();
    OpenSong::new(song, Moves::Steps)
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut heard = vec![];
    open.go_on(samples, |piece| heard.extend_from_slice(piece))
        .unwrap();
    heard
}

/// The running tick that's heard next, by the player and by the stage. Nothing if the stage was told of that sample too long ago.
fn clocks(open: &OpenSong) -> Option<(Ticks, Ticks)> {
    let heard = open.heard.as_ref()?;
    let sample = heard.given() + heard.early as i64 - heard.remote.late() as i64;
    let sample = heard.in_stage(sample);
    let mut courses = heard.told.courses.iter().rev();
    let course = courses.find(|course| course.began() <= sample)?;
    let should = course.next(sample, open.stage.time_map()).running;
    Some((heard.next().running, should))
}

fn sets_tempo(open: &mut OpenSong, bpm: f64) {
    let id = open
        .stage
        .song()
        .records()
        .of(Kind::Tempo)
        .next()
        .unwrap()
        .0;
    open.edit(vec![Step::set(id, "bpm", bpm)], person())
        .unwrap();
}

fn ramps_by_a_cue(open: &mut OpenSong, to: f64, over: Long) {
    let acts = vec![Act::RampTempo { to, over }];
    let asked = open.cue("ramp", acts, person().at(When::Now)).unwrap();
    assert!(asked.landed.is_some());
}

/// Says how many times both clocks were compared.
fn session(seed: u64) -> usize {
    let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
    let mut open = open(seed as u32 % 90);
    open.play().unwrap();
    let mut compared = 0;
    // How many samples ago a plan was last asked for. It can be late, and then the player is behind for that long.
    let mut settled = 0;
    for step in 0..60 {
        let tempo = dice.whole(200, 4_000) as f64 / 10.0;
        let to = Ticks(dice.whole(0, 6 * BAR));
        let is_plan = match dice.whole(1, 20) {
            1..=8 => {
                for i in 0..dice.whole(1, 40) {
                    open.turns_the_tempo((tempo + i as f64).min(400.0), &hand());
                    settled += dice.whole(1, 1_000);
                    let much = settled.min(700) as usize;
                    plays(&mut open, much);
                }
                false
            }
            9..=11 => {
                let over = Long::Ticks(Ticks(dice.whole(0, 2 * BAR)));
                match dice.whole(1, 3) {
                    1 => drop(open.ramps_the_tempo(tempo, over, &hand())),
                    2 => ramps_by_a_cue(&mut open, tempo, over),
                    _ => {
                        let play = Act::Play { from: Some(to) };
                        let acts = vec![Act::RampTempo { to: tempo, over }, play];
                        let when = dice.pick([When::Now, When::Beat]).unwrap();
                        open.cue("both", acts, person().at(when)).unwrap();
                    }
                }
                // The jump with it takes one.
                true
            }
            12 | 13 => {
                open.gives_the_tempo_back(&hand());
                false
            }
            14 => {
                open.jump(to).unwrap();
                true
            }
            15 | 16 => {
                open.pause().unwrap();
                match dice.whole(1, 3) {
                    1 => open.turns_the_tempo(tempo, &hand()),
                    2 => drop(open.gives_the_tempo_back(&hand())),
                    _ => {}
                }
                plays(&mut open, dice.whole(0, 3_000) as usize);
                open.play().unwrap();
                true
            }
            17 => {
                sets_tempo(&mut open, tempo);
                true
            }
            18 => {
                let end = Ticks(to.0 + dice.whole(1, BAR));
                let loops = match dice.one_in(3) {
                    true => Loops::Off,
                    false => Loops::These { from: to, to: end },
                };
                let ask = person().at(dice.pick([When::Now, When::Beat]).unwrap());
                open.cue("loop", vec![Act::Loop(loops)], ask).unwrap();
                true
            }
            19 => {
                // Another player, which has to begin with the tempo as it is.
                let next = open.heard.as_ref().unwrap().next();
                let at = open.stage.goes_on_from(next.tick);
                open.start_from(at, next).unwrap();
                true
            }
            _ => false,
        };
        if is_plan {
            settled = 0;
        }
        for _ in 0..dice.whole(1, 30) {
            let much = dice.whole(1, 1_500);
            let landed = open.go_on(much as usize, |_| {}).unwrap();
            settled = if landed.is_empty() { settled + much } else { 0 };
            // By then every plan is there, also one that had to wait for two others.
            if settled < 4_000 {
                continue;
            }
            let (is, should) = clocks(&open).expect("it was told of so many");
            assert_eq!(is, should, "seed {seed}, {step}");
            compared += 1;
        }
    }
    assert!(open.heard.as_ref().unwrap().refused.is_none());
    compared
}

fn sessions(count: u64) {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    let first = get("DAWAI_SEED", 1);
    let count = get("DAWAI_SESSIONS", count);
    let compared: usize = (first..first + count).map(session).sum();
    assert!(compared as u64 > count * 100, "only {compared} times");
}

#[test]
fn both_clocks_are_on_the_same_tick_while_the_tempo_moves() {
    sessions(3);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn both_clocks_are_on_the_same_tick_while_the_tempo_moves_in_full() {
    sessions(40);
}

/// Moved before Play it sounds like a song that has that tempo.
#[test]
fn a_song_that_begins_with_a_moved_tempo_sounds_like_one_that_has_it() {
    let [mut moved, mut has] = [open(1), open(1)];
    moved.turns_the_tempo(150.0, &hand());
    sets_tempo(&mut has, 150.0);
    for each in [&mut moved, &mut has] {
        each.play().unwrap();
    }
    let [a, b] = [&mut moved, &mut has].map(|each| plays(each, 200_000));
    let apart = a.iter().zip(&b).map(|(a, b)| (a[0] - b[0]).abs());
    let apart = apart.fold(0.0, f32::max);
    assert!(b.iter().any(|x| x[0].abs() > 0.05));
    assert!(apart < 1e-3, "{apart}");
}

/// A move costs no plan, and the player has it at once.
#[test]
fn a_hand_that_drags_makes_no_plans() {
    let mut open = open(1);
    open.play().unwrap();
    plays(&mut open, 20_000);
    let had = open.stage.sound().clone();
    for i in 0..100 {
        open.turns_the_tempo(90.0 + i as f64, &hand());
        let heard = open.heard.as_ref().unwrap();
        assert!(heard.missing.is_none() && heard.away.is_empty() && !heard.told.owes);
        plays(&mut open, 480);
        // Nor does a cue.
        ramps_by_a_cue(&mut open, 150.0, Long::Bars(1));
        let heard = open.heard.as_ref().unwrap();
        assert!(heard.missing.is_none() && heard.away.is_empty() && !heard.told.owes);
        plays(&mut open, 480);
    }
    assert!(open.stage.sound() == &had, "the song is the same");
    assert!(!open.is_unheard());
}

/// Two jumps are on their way and a third waits for room. A move after that goes with the third: ahead of it, the player would
/// be where only that jump brings it.
#[test]
fn a_move_never_overtakes_a_jump_that_waits() {
    let mut open = open(1);
    open.play().unwrap();
    plays(&mut open, 20_000);
    let mut bar = 1;
    while open.heard.as_ref().unwrap().missing.is_none() {
        assert!(bar < 10, "there's always room");
        open.jump(Ticks(bar * BAR)).unwrap();
        bar += 1;
    }
    open.turns_the_tempo(200.0, &hand());
    let heard = open.heard.as_ref().unwrap();
    assert!(heard.missing.is_some());
    assert!(!heard.told.courses.iter().any(|course| course.is_moved()));
    plays(&mut open, 20_000);
    let (is, should) = clocks(&open).unwrap();
    assert_eq!(is, should);
    assert!(open.heard.as_ref().unwrap().missing.is_none());
    assert_eq!(open.stage.tempo(), 200.0);
}

/// A cue stops the song right after the tempo has moved. The player plays up to there by that tempo too, so it begins nothing of
/// what's after the stop and leaves nothing out.
#[test]
fn a_move_right_before_a_stop_is_heard_up_to_it() {
    for offset in 0..12 {
        let mut open = open(1);
        open.play().unwrap();
        plays(&mut open, 1_000 + offset * 41);
        let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::Bar);
        open.cue("stop", vec![Act::Stop], agent).unwrap();
        for i in 0.. {
            // The second comes within 10 ms, so it begins by itself in the stretch that's played next.
            open.turns_the_tempo([60.0, 390.0][i % 2], &hand());
            plays(&mut open, 200);
            open.turns_the_tempo([390.0, 60.0][i % 2], &hand());
            plays(&mut open, 512);
            if !open.stage.is_playing() {
                break;
            }
        }
        plays(&mut open, 5_000);
        assert_eq!(open.stage.now().running, Ticks(BAR));
        let is = open.heard.as_ref().unwrap().next().running;
        assert_eq!(is, Ticks(BAR), "{offset}");
    }
}

/// The player is behind the stage by what's given ahead, and a window is told what's heard.
#[test]
fn a_window_is_told_the_tempo_thats_heard() {
    let tells = |open: &OpenSong| link::Dawai::playback(open).tempo;
    let mut open = open(1);
    open.play().unwrap();
    plays(&mut open, 10_000);
    assert_eq!(tells(&open), None);
    open.turns_the_tempo(60.0, &hand());
    plays(&mut open, 1_000);
    let on_the_way = tells(&open).unwrap();
    assert!(on_the_way > 60.0, "{on_the_way}");
    plays(&mut open, 20_000);
    assert_eq!(tells(&open), Some(60.0));
    open.pause().unwrap();
    plays(&mut open, 5_000);
    assert_eq!(tells(&open), Some(60.0));
    open.play().unwrap();
    plays(&mut open, 5_000);
    assert_eq!(tells(&open), Some(60.0));
    open.gives_the_tempo_back(&hand());
    plays(&mut open, 20_000);
    assert_eq!(tells(&open), None);
}

/// Renders and what's measured are of the song as it's written.
#[test]
fn a_render_has_the_songs_own_tempo() {
    let render = |open: &OpenSong| {
        let mut sound = vec![];
        open.to_render()
            .run(|piece| sound.extend_from_slice(piece))
            .unwrap();
        sound
    };
    // As it is, because all of it is rendered.
    let mut open = OpenSong::new(crate::test_song(99).unwrap(), Moves::Steps);
    let before = render(&open);
    open.play().unwrap();
    open.turns_the_tempo(60.0, &hand());
    plays(&mut open, 10_000);
    assert!(render(&open) == before);
}

/// What the player refuses never leaves it at another tempo than the stage.
#[test]
fn a_refused_plan_loses_no_move() {
    let mut open = open(1);
    open.play().unwrap();
    plays(&mut open, 10_000);
    open.refuses = Some("a test");
    sets_tempo(&mut open, 200.0);
    open.turns_the_tempo(80.0, &hand());
    plays(&mut open, 20_000);
    let (is, should) = clocks(&open).unwrap();
    assert_eq!(is, should);
    open.refuses = None;
    open.gives_the_tempo_back(&hand());
    plays(&mut open, 20_000);
    let (is, should) = clocks(&open).unwrap();
    assert_eq!(is, should);
    assert_eq!(open.stage.tempo(), 200.0);
}

/// A real macro, turned as a window does it: the player goes along at once, without a plan, and the engine's own sound of it isn't
/// asked for anything new.
#[test]
fn a_macro_that_is_turned_moves_the_players_tempo_too() {
    let mut open = open(1);
    let energy = open.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", song::Id::SONG.into()),
        ("is", "macro".into()),
        ("name", "Energy".into()),
        ("on", true.into()),
        ("tempo", (-30.0).into()),
    ];
    open.edit(vec![Step::make(energy, fields)], person())
        .unwrap();
    let own = open.stage.tempo();
    open.play().unwrap();
    plays(&mut open, 20_000);
    let turn = |x: f64| Step::set(energy, "set.value", x);
    for i in 1..=100 {
        let drag = person().in_group("drag");
        open.hand_turns(vec![turn(i as f64)], drag).unwrap();
        let heard = open.heard.as_ref().unwrap();
        assert!(heard.missing.is_none() && heard.away.is_empty() && !heard.told.owes);
        plays(&mut open, 480);
    }
    plays(&mut open, 48_000);
    let (is, should) = clocks(&open).unwrap();
    assert_eq!(is, should);
    assert!((open.heard_tempo().unwrap() - (own - 30.0)).abs() < 0.01);
    open.hand_lets_go(vec![turn(100.0)], person().in_group("drag"))
        .unwrap();

    // Stopped, it's there with the hand, and the song's own is back at 0.
    open.pause().unwrap();
    plays(&mut open, 5_000);
    for (x, tempo) in [(50.0, own - 15.0), (0.0, own)] {
        open.hand_turns(vec![turn(x)], person().in_group("more"))
            .unwrap();
        assert!((open.stage.tempo() - tempo).abs() < 0.01);
        assert!(!open.heard.as_ref().unwrap().told.owes_what_rings);
    }
}
