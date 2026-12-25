//! What rings in a loud echo and a room while someone moves the tempo: it carries on, with no step that wasn't there before.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::{By, Kind, Part, Step, Who};
use stage::{Act, Ask, Long, When};
use time::Ticks;

#[path = "common/echo.rs"]
mod echo;

fn hand() -> Who {
    Who::new("p1")
}

fn person() -> Ask {
    Ask::person(By::new(&hand(), 0, 1))
}

/// The test song with its tune in an echo that hardly fades, and that in a room.
fn rings() -> OpenSong {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    echo::add(&mut open, 98.0);
    let records = open.stage().song().records();
    let echo = records
        .of(Kind::Node)
        .find(|(id, _)| records.name(*id) == Some("Echo"));
    let (echo, node) = echo.unwrap();
    let track = node.owner().unwrap();
    let mute = records.own_node(track, Part::Mute).unwrap();
    let room = open.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", track.into()),
        ("is", "room".into()),
        ("name", "Room".into()),
        ("on", true.into()),
    ];
    let mut steps = vec![Step::make(room, fields)];
    for (from, to) in [(echo, room), (room, mute)] {
        let cable = open.make_steps(|song| song.new_id(Kind::Cable));
        let ends = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", "sound".into()),
        ];
        steps.push(Step::make(cable, ends));
    }
    open.edit(steps, person()).unwrap();
    open.play().unwrap();
    open
}

/// `does` is asked before every piece of 10 ms, with how many there were.
fn plays(open: &mut OpenSong, seconds: usize, does: impl Fn(&mut OpenSong, usize)) -> Vec<f32> {
    let mut heard = vec![];
    for i in 0..seconds * 100 {
        does(open, i);
        open.go_on(RATE as usize / 100, |piece| {
            heard.extend(piece.iter().map(|x| x[0]))
        })
        .unwrap();
    }
    heard
}

/// The furthest from one sample to the next, and the furthest that goes on otherwise than the two before said. A click has much of
/// the second.
fn steps(sound: &[f32]) -> [f32; 2] {
    let step = sound.windows(2).map(|w| (w[1] - w[0]).abs());
    let bend = sound.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
    [step.fold(0.0, f32::max), bend.fold(0.0, f32::max)]
}

type Does = fn(&mut OpenSong, usize);

/// Down by 30 beats a minute over two bars, and a hand that drags for ten seconds, up and down.
const MOVES: [(&str, Does); 2] = [
    ("a ramp down by 30", |open, i| {
        if i == 50 {
            let to = open.stage().tempo() - 30.0;
            assert!(open.ramps_the_tempo(to, Long::Bars(2), &hand()));
        }
    }),
    ("a hand for ten seconds", |open, i| {
        if i < 1_000 {
            let up = (i as f64 / 60.0).sin() * 30.0;
            open.turns_the_tempo(91.0 + up, &hand());
        }
    }),
];

/// No track plays anything from now on, and the notes have rung out.
fn silence(open: &mut OpenSong) {
    let tracks = open.stage().song().records().of(Kind::Track);
    let acts = tracks.map(|(track, _)| Act::Silence { track }).collect();
    open.cue("silence", acts, person().at(When::Now)).unwrap();
    plays(open, 1, |_, _| {});
}

fn loud(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most: f32, x| most.max(x.abs()))
}

/// What rings hears of it with the next Play, and then it's no louder than it was.
#[test]
fn a_tempo_moved_while_it_stands_still_makes_nothing_louder() {
    for to in [40.0, 90.0, 200.0, 400.0] {
        let mut open = rings();
        plays(&mut open, 4, |_, _| {});
        silence(&mut open);
        let before = loud(&plays(&mut open, 4, |_, _| {}));
        open.pause().unwrap();
        plays(&mut open, 1, |_, _| {});
        open.turns_the_tempo(to, &hand());
        let stopped = loud(&plays(&mut open, 1, |_, _| {}));
        open.play().unwrap();
        assert_eq!(open.stage().tempo(), to);
        let after = loud(&plays(&mut open, 4, |_, _| {}));
        println!("{to}: {before} before, {stopped} while stopped, {after} after");
        assert!(stopped > 0.01, "nothing rings");
        assert!(after <= 1.05 * before, "{to}: {after}, not {before}");
    }
}

#[test]
fn what_rings_rings_on_without_a_click() {
    let run = |does: Does| {
        let mut open = rings();
        plays(&mut open, 4, |_, _| {});
        silence(&mut open);
        plays(&mut open, 12, does)
    };
    let still = run(|_, _| {});
    let [step, bend] = steps(&still);
    assert!(loud(&still) > 0.05, "nothing rings");
    println!(
        "no move: steps {step}, bends {bend}, loudest {}",
        loud(&still)
    );
    for (name, does) in MOVES {
        let moved = run(does);
        let [its_step, its_bend] = steps(&moved);
        println!(
            "{name}: steps {its_step}, bends {its_bend}, loudest {}",
            loud(&moved)
        );
        assert!(
            loud(&moved[moved.len() - 48_000..]) > 0.01,
            "{name}: it stopped ringing"
        );
        // What rings sounds higher for a moment while an echo gets shorter, and is a little steeper by that.
        assert!(its_step < 1.3 * step, "{name}: {its_step}, not {step}");
        assert!(its_bend < 1.6 * bend, "{name}: {its_bend}, not {bend}");
    }
}

/// The same with the notes going on, where each begins on its beat.
#[test]
fn notes_go_on_over_it_and_begin_no_harder() {
    let run = |does: Does| plays(&mut rings(), 12, does);
    let [step, bend] = steps(&run(|_, _| {}));
    println!("notes, no move: steps {step}, bends {bend}");
    for (name, does) in MOVES {
        let [its_step, its_bend] = steps(&run(does));
        println!("notes, {name}: steps {its_step}, bends {its_bend}");
        assert!(its_step < 1.3 * step, "{name}: {its_step}, not {step}");
        assert!(its_bend < 1.3 * bend, "{name}: {its_bend}, not {bend}");
    }
}

/// What waits for a bar lands on that bar, however fast the song gets there.
#[test]
fn what_waits_lands_on_its_bar() {
    let mut open = rings();
    plays(&mut open, 1, |_, _| {});
    let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(3));
    let tempo = open
        .stage()
        .song()
        .records()
        .own_node(song::Id::MAIN, Part::Level);
    let step = Step::set(tempo.unwrap(), "set.level", -3.0);
    let asked = open.edit(vec![step], agent).unwrap().unwrap();
    assert!(open.ramps_the_tempo(40.0, Long::Ticks(Ticks(3_840)), &hand()));
    let mut landed = vec![];
    while landed.is_empty() {
        landed = open.go_on(480, |_| {}).unwrap();
    }
    assert_eq!(
        (landed[0].at.song, &landed[0].edits),
        (Ticks(7_680), &vec![asked.number])
    );
}
