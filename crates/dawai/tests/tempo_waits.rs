//! An agent's new tempo waits for its bar, or a new number for how far a macro moves the tempo, and a person changes it meanwhile
//! (#1683). What's heard is compared, sample by sample, with a song in which nothing waited.
use dawai::{Moves, OpenSong, test_song};
use link::Dawai;
use nodes as _; // so that this test program has them too
use song::{By, Id, Kind, Part, Step, Value, Who};
use stage::{Ask, When};
use time::Ticks;

/// The test song's own tempo.
const OWN: f64 = 91.0;
const SECOND: usize = 48_000;
/// In 4/4.
const BAR: i64 = 4 * 960;
/// The bars for which the agent's number waits, and something else after it.
const ITS_BAR: i64 = 6;
const MUTES: i64 = 8;

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

fn agent(bar: i64) -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(bar))
}

/// Which number it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Tempo,
    /// Of a macro that's half up and has the tempo.
    Macro,
}

impl What {
    fn field(self) -> &'static str {
        match self {
            What::Tempo => "bpm",
            What::Macro => "tempo",
        }
    }

    /// The tempo that's heard with this number.
    fn tempo(self, number: f64) -> f64 {
        match self {
            What::Tempo => number,
            What::Macro => OWN + number / 2.0,
        }
    }
}

struct Tried {
    open: OpenSong,
    what: What,
    id: Id,
    mute: Id,
}

fn tried(what: What, is: f64) -> Tried {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    let records = open.stage().song().records();
    let clips = records.of(Kind::Clip).map(|(id, _)| id);
    let last = |id| Step::set(id, "for", Value::Time(Ticks(40 * BAR)));
    let last: Vec<Step> = clips.map(last).collect();
    open.edit(last, person()).unwrap();
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let bass = tracks
        .find(|id| records.name(*id) == Some("Bass"))
        .expect("it's there");
    let mute = records.own_node(bass, Part::Mute).unwrap();
    let tempo = records.of(Kind::Tempo).next().unwrap().0;
    drop(tracks);
    let id = match what {
        What::Tempo => tempo,
        What::Macro => {
            let id = open.make_steps(|song| song.new_id(Kind::Node));
            let fields: [(&str, Value); 6] = [
                ("in", Id::SONG.into()),
                ("is", "macro".into()),
                ("name", "Energy".into()),
                ("on", true.into()),
                ("set.value", 0.0.into()),
                ("tempo", is.into()),
            ];
            open.edit(vec![Step::make(id, fields)], person()).unwrap();
            id
        }
    };
    let mut tried = Tried {
        open,
        what,
        id,
        mute,
    };
    tried.open.play().unwrap();
    tried.plays(SECOND / 10);
    match what {
        What::Tempo => {
            tried.sets(is, person());
        }
        What::Macro => {
            let up = Step::set(id, "set.value", 50.0);
            tried.open.edit(vec![up], person()).unwrap();
        }
    }
    tried
}

impl Tried {
    fn plays(&mut self, samples: usize) -> Vec<f32> {
        let mut sound = vec![];
        let played = self.open.go_on(samples, |piece| {
            sound.extend(piece.as_flattened());
        });
        played.unwrap();
        sound
    }

    fn sets(&mut self, to: f64, ask: Ask) -> Option<u64> {
        let step = Step::set(self.id, self.what.field(), to);
        let asked = self.open.edit(vec![step], ask).unwrap();
        asked.map(|asked| asked.number)
    }

    /// Where a window shows it, and so where a person's step begins: at what it's told is heard, or else at what the song has.
    fn shows(&self) -> f64 {
        let (id, field) = (self.id, self.what.field());
        let mut told = Dawai::waits(&self.open).into_iter();
        let told = told.find(|one| (one.id, &*one.field) == (id, field));
        let song = self.open.stage().song().records();
        let is = told.and_then(|one| one.is).or(song.value(id, field));
        is.unwrap().number().unwrap()
    }

    fn at(&self) -> Ticks {
        self.open.sounding().at
    }

    fn is_muted(&self) -> bool {
        self.open.stage().sound().value(self.mute, "set.mute") == Some(true.into())
    }
}

/// Both play for a second. The first of them has this tempo, by how far the song gets, and both sound the same.
#[track_caller]
fn is_heard([tried, right]: [&mut Tried; 2], tempo: f64, about: &str) {
    // A move of the tempo is over by then.
    let (a, b) = (tried.plays(SECOND), right.plays(SECOND));
    let is_the_same = |(a, b): (Vec<f32>, Vec<f32>)| {
        assert!(b.iter().any(|x| x.abs() > 0.001), "{about}: it's silent");
        let apart = { a.iter().zip(&b) }.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(apart < 1e-4, "{about}: they're {apart} apart");
    };
    let from = tried.at();
    let more = (tried.plays(SECOND), right.plays(SECOND));
    let is = (tried.at().0 - from.0) as f64 / 960.0 * 60.0;
    assert!((is - tempo).abs() < 0.3, "{about}: {is}, not {tempo}");
    is_the_same((a, b));
    is_the_same(more);
}

/// What an agent's edit at a later bar mutes is muted on that bar, and not a tick before.
#[track_caller]
fn is_muted_on_its_bar(tried: &mut Tried, about: &str) {
    while !tried.is_muted() {
        let at = tried.open.stage().now().song.0;
        assert!(at <= (MUTES - 1) * BAR, "{about}: not yet at {at}");
        tried.plays(64);
    }
    // It lands a little ahead of what's heard.
    let at = tried.open.stage().now().song.0;
    assert!(at >= (MUTES - 1) * BAR, "{about}: at {at} already");
}

/// A person takes one step from what the window shows, and maybe undoes it. Until the agent's bar it's as if nothing waited.
#[test]
fn a_small_step_and_its_undo_never_make_a_waiting_tempo_heard() {
    let all = [
        (What::Tempo, OWN, 180.0),
        (What::Tempo, OWN, 45.0),
        (What::Macro, 20.0, 160.0),
        (What::Macro, 20.0, -60.0),
    ];
    for (what, is, waits) in all {
        for undoes in [false, true] {
            let about = format!("{what:?} {is}, {waits} waits, undone: {undoes}");
            let [mut tried, mut right] = [(); 2].map(|()| tried(what, is));
            tried.sets(waits, agent(ITS_BAR)).unwrap();
            for one in [&mut tried, &mut right] {
                let mute = vec![Step::set(one.mute, "set.mute", true)];
                one.open.edit(mute, agent(MUTES)).unwrap();
            }
            let both = [&mut tried, &mut right];
            is_heard(both, what.tempo(is), &format!("{about}, before"));

            let to = tried.shows() - 1.0;
            let turned = tried.sets(to, person()).unwrap();
            let its = right.sets(is - 1.0, person()).unwrap();
            let step = format!("{about}, after the step");
            is_heard([&mut tried, &mut right], what.tempo(is - 1.0), &step);
            if undoes {
                tried.open.undo(turned, person()).unwrap();
                right.open.undo(its, person()).unwrap();
                let undone = format!("{about}, undone");
                is_heard([&mut tried, &mut right], what.tempo(is), &undone);
                assert_eq!(tried.shows(), is, "{about}");
                // From here on the agent's waits in the other one too.
                right.sets(waits, agent(ITS_BAR)).unwrap();
            }
            assert!(tried.at().0 < (ITS_BAR - 1) * BAR, "{about}: too late");
            is_muted_on_its_bar(&mut tried, &about);
            is_muted_on_its_bar(&mut right, &about);
            let after = if undoes { waits } else { is - 1.0 };
            let landed = format!("{about}, after its bar");
            is_heard([&mut tried, &mut right], what.tempo(after), &landed);
            assert_eq!(tried.open.stage().waiting(), [], "{about}");
            assert!(tried.open.stage().sound() == tried.open.stage().song().records());
            assert_eq!(Dawai::waits(&tried.open), [], "{about}");
        }
    }
}

/// An undo by itself, also for one who set another number without looking.
#[test]
fn an_undo_gives_back_the_tempo_that_was_heard() {
    for (what, is, waits) in [(What::Tempo, OWN, 180.0), (What::Macro, 20.0, 160.0)] {
        let [mut tried, mut right] = [(); 2].map(|()| tried(what, is));
        tried.sets(waits, agent(ITS_BAR)).unwrap();
        for one in [&mut tried, &mut right] {
            let turned = one.sets(is + 9.0, person()).unwrap();
            one.plays(SECOND);
            one.open.undo(turned, person()).unwrap();
        }
        is_heard(
            [&mut tried, &mut right],
            what.tempo(is),
            &format!("{what:?}"),
        );
    }
}
