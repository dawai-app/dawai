//! With the song stopped, a tempo that a person moves is heard at once on whatever still rings (#1174). It's all judged by the sound:
//! an echo that counts in beats comes round sooner or later.
use dawai::{Moves, OpenSong, test_song};
use link::Dawai;
use song::{By, Id, Kind, Part, Step, Who};
use stage::{Act, Ask, Long, When};
use time::Ticks;

#[path = "common/echo.rs"]
mod echo;

/// The test song's own tempo, and the echo's time in beats.
const OWN: f64 = 91.0;
const ECHO: f64 = 0.75;

fn hand() -> Who {
    Who::new("p1")
}

fn agent() -> Who {
    Who::new("a1")
}

fn person() -> Ask {
    Ask::person(By::new(&hand(), 0, 1))
}

fn an_agents() -> Ask {
    Ask::agent(By::new(&agent(), 0, 1)).at(When::Now)
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<f32> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend(piece.iter().map(|x| x[0])))
        .unwrap();
    sound
}

/// It plays for a while, the person presses Pause, and an echo rings that hardly fades.
fn stopped() -> OpenSong {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    echo::add(&mut open, 100.0);
    open.play().unwrap();
    played(&mut open, 100_000);
    open.pause().unwrap();
    open
}

fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| x.abs().max(most))
}

fn steepest(sound: &[f32]) -> f32 {
    let steps = sound.windows(2).map(|w| (w[1] - w[0]).abs());
    steps.fold(0.0, f32::max)
}

/// How much what's heard repeats itself after so many samples, up to 1.
fn repeats(sound: &[f32], after: usize) -> f64 {
    let pairs = sound.iter().zip(&sound[after..]).step_by(3);
    let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
    for (a, b) in pairs {
        let (a, b) = (f64::from(*a), f64::from(*b));
        both += a * b;
        one += a * a;
        other += b * b;
    }
    both / (one * other).sqrt()
}

/// What rings comes round as it does at this tempo, and at none of the others that these tests have.
fn rings_at(open: &mut OpenSong, bpm: f64) {
    // By then all that came round at another tempo is over.
    played(open, 144_000);
    let sound = played(open, 96_000);
    assert!(loudest(&sound) > 0.02, "nothing rings");
    let at = |bpm: f64| {
        // Each time round its filter puts it a little later.
        let long = (ECHO * 60.0 / bpm * 48_000.0) as usize;
        let near = (long - 10..long + 40).step_by(2);
        near.map(|after| repeats(&sound, after))
            .fold(-1.0, f64::max)
    };
    assert!(at(bpm) > 0.95, "not at {bpm}: {}", at(bpm));
    for other in [60.0, 75.0, OWN, 130.0] {
        assert!(other == bpm || at(other) < 0.9, "also at {other}");
    }
}

fn types(open: &mut OpenSong, bpm: f64, ask: Ask) -> u64 {
    let mut all = open.stage().song().records().of(Kind::Tempo);
    let first = all.next().unwrap().0;
    drop(all);
    let asked = open.edit(vec![Step::set(first, "bpm", bpm)], ask);
    asked.unwrap().unwrap().number
}

#[test]
fn a_hand_is_heard_on_what_rings_and_play_goes_on_from_there() {
    for to in [60.0, 130.0] {
        let mut open = stopped();
        played(&mut open, 48_000);
        let before = played(&mut open, 48_000);
        let at = open.sounding();
        // A drag, a hundred moves a second.
        let mut moved = vec![];
        for i in 1..=50 {
            let on = OWN + (to - OWN) * f64::from(i) / 50.0;
            open.turns_the_tempo(on, &hand());
            moved.extend(played(&mut open, 480));
        }
        open.lets_go_of_the_tempo(&hand());
        moved.extend(played(&mut open, 48_000));
        let [was, is] = [&before, &moved].map(|sound| (loudest(sound), steepest(sound)));
        println!("to {to}: loudest and steepest {is:?}, before {was:?}");
        assert!(
            is.0 < 1.1 * was.0 && is.1 < 1.6 * was.1,
            "{is:?}, not {was:?}"
        );
        rings_at(&mut open, to);
        assert_eq!(open.sounding(), at, "the song stands still");
        // Given back, it's the song's own again.
        assert!(open.gives_the_tempo_back(&hand()));
        rings_at(&mut open, OWN);
    }
}

/// The song has stopped, but the player still plays up to that sample.
#[test]
fn a_hand_right_after_a_stop_isnt_lost() {
    let mut open = stopped();
    open.turns_the_tempo(60.0, &hand());
    rings_at(&mut open, 60.0);

    let mut open = stopped();
    open.play().unwrap();
    let stop = open.cue("stop", vec![Act::Stop], person().at(When::Bar));
    stop.unwrap();
    while open.stage().is_playing() {
        played(&mut open, 32);
    }
    open.turns_the_tempo(130.0, &hand());
    rings_at(&mut open, 130.0);
}

#[test]
fn a_typed_tempo_and_its_undo_are_heard_too() {
    let mut open = stopped();
    let number = types(&mut open, 130.0, person());
    rings_at(&mut open, 130.0);
    open.undo(number, person()).unwrap();
    rings_at(&mut open, OWN);
    // Not while it's a moved one that counts.
    open.turns_the_tempo(60.0, &hand());
    types(&mut open, 130.0, person());
    rings_at(&mut open, 60.0);
}

/// What rings came from before a jump, and an agent's ramp waits for Play. Its edit is heard, as a person's is.
#[test]
fn a_jump_and_an_agents_ramp_change_nothing_that_rings() {
    let mut open = stopped();
    let id = open.make_steps(|song| song.new_id(Kind::Tempo));
    let there = [
        ("at", song::Value::Time(Ticks(7_680))),
        ("bpm", 130.0.into()),
        ("then", "hold".into()),
    ];
    open.edit(vec![Step::make(id, there)], person()).unwrap();
    open.jump(Ticks(7_680)).unwrap();
    assert_eq!(open.stage().tempo(), 130.0);
    rings_at(&mut open, OWN);
    // Nor does something else that a person does there.
    let level = open.stage().song().records();
    let level = level.own_node(Id::MAIN, Part::Level).unwrap();
    let step = Step::set(level, "set.level", -1.0);
    open.edit(vec![step], person()).unwrap();
    rings_at(&mut open, OWN);

    let mut open = stopped();
    types(&mut open, 130.0, an_agents());
    assert_eq!(open.stage().tempo(), 130.0);
    open.ramps_the_tempo(75.0, Long::Bars(1), &agent());
    rings_at(&mut open, 130.0);
    open.turns_the_tempo(60.0, &hand());
    open.lets_go_of_the_tempo(&hand());
    assert!(open.gives_the_tempo_back(&agent()));
    rings_at(&mut open, 60.0);
}

/// Far more moves than there's room for before the player takes any in.
#[test]
fn the_last_of_too_many_moves_is_heard_all_the_same() {
    let mut open = stopped();
    played(&mut open, 4_800);
    for i in 0..5_000 {
        open.turns_the_tempo(75.0 + f64::from(i % 10), &hand());
    }
    open.turns_the_tempo(130.0, &hand());
    rings_at(&mut open, 130.0);
    assert!(!open.needs_waking(), "nothing is left to do");
}

#[test]
fn it_never_brings_back_what_was_cut() {
    let mut open = stopped();
    played(&mut open, 4_800);
    Dawai::silence(&mut open, By::new(&hand(), 0, 1)).unwrap();
    played(&mut open, 480);
    open.turns_the_tempo(130.0, &hand());
    assert_eq!(loudest(&played(&mut open, 96_000)), 0.0);
    types(&mut open, 60.0, person());
    open.gives_the_tempo_back(&hand());
    assert_eq!(loudest(&played(&mut open, 96_000)), 0.0);
}
