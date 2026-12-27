//! What's playing now, measured for its next four bars. It has to be what a player for the speakers gives in those bars, so the
//! same dawai plays on after it's measured, and the two are compared. What `hear` says of it is in hear.rs.
use dawai::{Moves, OpenSong, RATE, What, test_song};
use link::Dawai;
use song::{By, ClipAt, Id, Kind, NewClip, NewNote, Part, RowAt, Song, Step, Value, Who};
use stage::{Act, Ask, Long, Loops, When};
use std::sync::Arc;
use time::Ticks;

const BAR: i64 = 4 * 960;

/// How many samples a bar has at 120 beats a minute.
const LONG: usize = 2 * RATE as usize;

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

fn edit(song: &mut Song, steps: Vec<Step>) {
    song.edit(steps, person().by).unwrap();
}

/// A clip of five beats that goes round, so every bar is another.
fn put(song: &mut Song, up: i64, to: ClipAt) -> Id {
    let note = |at, pitch| NewNote {
        at: Ticks(at),
        pitch: pitch + up,
        len: Ticks(400),
        vel: 100,
    };
    let clip = NewClip {
        name: "Five".into(),
        repeats: Ticks(5 * 960),
        from: Ticks(0),
        notes: vec![
            note(0, 60),
            note(1_440, 67),
            note(2_880, 63),
            note(3_840, 72),
        ],
        curves: vec![],
        signature: None,
        to,
    };
    let mut draft = song.draft();
    let put = draft.put_clip(clip).unwrap();
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(song, steps);
    put.clip
}

/// A song of 40 bars that has played for one and a half.
struct Plays {
    open: OpenSong,
    bass: Id,
    tune: Id,
    /// How many samples it has played.
    so_far: usize,
}

fn track(song: &Song, name: &str) -> Id {
    let records = song.records();
    let mut all = records.of(Kind::Track).map(|(id, _)| id);
    all.find(|id| records.name(*id) == Some(name)).unwrap()
}

fn plays_song() -> Song {
    let mut song = test_song(3).unwrap();
    let [bass, tune] = ["Bass", "Tune"].map(|name| track(&song, name));
    let records = song.records();
    let own = |track| records.naming_of(track, Kind::Clip).next().unwrap();
    let long = Ticks(40 * BAR);
    let steps = vec![
        Step::set(records.of(Kind::Tempo).next().unwrap().0, "bpm", 120.0),
        Step::set(own(bass), "for", Value::Time(long)),
        Step::Remove(own(tune)),
    ];
    edit(&mut song, steps);
    let at = ClipAt::Song {
        track: tune,
        at: Ticks(0),
        long: Some(long),
    };
    put(&mut song, 0, at);
    song
}

fn plays() -> Plays {
    has_played(OpenSong::new(plays_song(), Moves::Steps))
}

fn has_played(mut open: OpenSong) -> Plays {
    let song = open.stage().song();
    let [bass, tune] = ["Bass", "Tune"].map(|name| track(song, name));
    open.play().unwrap();
    let mut plays = Plays {
        open,
        bass,
        tune,
        so_far: 0,
    };
    plays.on(LONG * 3 / 2);
    plays
}

impl Plays {
    fn on(&mut self, samples: usize) -> Vec<[f32; 2]> {
        let mut sound = vec![];
        let take = |piece: &[[f32; 2]]| sound.extend_from_slice(piece);
        self.open.go_on(samples, take).unwrap();
        self.so_far += samples;
        sound
    }

    fn cue(&mut self, act: Act, when: When) {
        self.open.cue("it", vec![act], person().at(when)).unwrap();
    }

    fn own(&self, track: Id, part: Part) -> Id {
        let records = self.open.stage().song().records();
        records.own_node(track, part).unwrap()
    }

    fn rendered(&self, what: What) -> Vec<[f32; 2]> {
        let mut sound = vec![];
        let render = self.open.to_hear(what);
        let went = render.run(|piece| sound.extend_from_slice(piece)).unwrap();
        assert_eq!(went.off, []);
        sound
    }

    fn measured(&self) -> Vec<[f32; 2]> {
        let stage = self.open.stage();
        let playing = Arc::new(stage.playing_now(stage.song().records()));
        let only = playing.soloed.clone();
        self.rendered(What::Now {
            playing,
            tracks: vec![],
            only,
        })
    }

    /// What was measured is what's then played, and not these four bars as they're written. `first` is the one they begin with.
    #[track_caller]
    fn is_what_plays(mut self, first: i64) {
        let measured = self.measured();
        let written = self.rendered(What::Bars {
            from: Ticks((first - 1) * BAR),
            to: Ticks((first + 3) * BAR),
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        });
        assert_eq!(measured.len(), 4 * LONG);
        let begins = self.so_far.next_multiple_of(LONG);
        self.on(begins - self.so_far);
        let real = self.on(4 * LONG);
        let far = |other: &[[f32; 2]]| {
            let both = real.as_flattened().iter().zip(other.as_flattened());
            both.map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
        };
        let (differs, other) = (far(&measured), far(&written));
        println!("{differs} from what plays, and what's written {other}");
        assert!(other > 1.0, "{other}");
        assert!(differs < other / 50.0, "{differs}, and {other}");
    }
}

/// It's of five beats, so it has to be as far into its loop as it is for whoever listens.
#[test]
fn a_launched_clip_is_in_it() {
    let mut song = plays_song();
    let to = ClipAt::Grid {
        track: track(&song, "Tune"),
        row: RowAt::New("Row 1".into()),
    };
    let clip = put(&mut song, 5, to);
    let mut plays = has_played(OpenSong::new(song, Moves::Steps));
    plays.cue(Act::Launch { clip }, When::Bar);
    plays.on(LONG);
    plays.is_what_plays(4);
}

#[test]
fn a_solo_is_in_it() {
    let mut plays = plays();
    let track = plays.bass;
    plays.cue(Act::Solo { track }, When::Now);
    plays.on(LONG);
    plays.is_what_plays(4);
}

#[test]
fn a_knob_thats_held_is_in_it() {
    let mut plays = plays();
    let level = plays.own(plays.tune, Part::Level);
    let quiet = Step::set(level, "set.level", -30.0);
    plays.open.turns(vec![quiet], person()).unwrap();
    plays.on(LONG);
    plays.is_what_plays(4);
}

/// Four bars from bar 3 on. It's measured from bar 4, so it ends in the middle.
#[test]
fn a_ramp_that_ends_partway_is_in_it() {
    let mut plays = plays();
    let node = plays.own(plays.tune, Part::Level);
    let ramp = Act::Ramp {
        node,
        setting: "level".into(),
        to: -40.0,
        over: Long::Bars(4),
    };
    plays.cue(ramp, When::Bar);
    plays.on(LONG);
    plays.is_what_plays(4);
}

/// Three bars go round, and it's measured from the first of them on, so what rings into that is the last one's.
#[test]
fn bars_that_go_round_come_round_in_it() {
    let mut plays = plays();
    let (from, to) = (Ticks(0), Ticks(3 * BAR));
    plays.cue(Act::Loop(Loops::These { from, to }), When::Now);
    plays.on(LONG);
    plays.is_what_plays(1);
}

#[test]
fn a_tempo_thats_moved_is_in_it() {
    let mut plays = plays();
    let over = Long::Bars(1);
    plays.cue(Act::RampTempo { to: 90.0, over }, When::Now);
    plays.on(3 * LONG);
    let long = plays.measured().len();
    let should = 4 * LONG * 120 / 90;
    assert!(long.abs_diff(should) < 3, "{long}, and {should}");
}

/// It gives other notes than what's written, and the same ones each time.
#[test]
fn a_players_loop_is_in_it_again_and_again() {
    let mut song = plays_song();
    let tune = track(&song, "Tune");
    let clip = song.records().naming_of(tune, Kind::Clip).next().unwrap();
    let player = song.new_id(Kind::Player);
    let code = "function loop() { return [{at: 0.5, pitch: 64, length: 1, velocity: 90}] }";
    let fields: [(&str, Value); 5] = [
        ("name", "Player".into()),
        ("on", clip.into()),
        ("code", code.into()),
        ("seed", 1i64.into()),
        ("by", "Agent".into()),
    ];
    edit(&mut song, vec![Step::make(player, fields)]);
    let helper = players::Helper {
        program: env!("CARGO_BIN_EXE_dawai").into(),
        words: vec!["run-players".into()],
    };
    let mut plays = has_played(OpenSong::new(song, Moves::Steps).runs_players_by(helper));
    plays.cue(Act::StartPlayer { player }, When::Now);
    plays.on(2 * LONG);
    plays.is_what_plays(5);
}
