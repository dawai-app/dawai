//! Players in the open song, with their code really run in a helper, on a clock that only moves when it's told to. A player that gives
//! back what's written has to sound exactly like the clip without one, so that's what most of these compare with.
use dawai::{Moves, OpenSong, RATE, test_song};
use players::Helper;
use song::{By, Id, Kind, Song, Step, Value, Who};
use stage::{Act, Ask, Ended, PlayerIs, When};
use time::Ticks;

const SECOND: usize = RATE as usize;
const SAME: &str = "function loop({notes}) { return notes }";

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

/// The song for tests, with the first clip going round every beat, and long tails on its track.
fn a_song() -> (Song, Id) {
    let mut song = test_song(1).unwrap();
    let records = song.records();
    let clip = records.of(Kind::Clip).next().unwrap().0;
    let track = records.get(clip).unwrap().owner().unwrap();
    let is_filter = |id: &Id| records.value(*id, "is") == Some("filter".into());
    let nodes = records.of(Kind::Node).map(|(id, _)| id);
    let of_it = nodes.filter(|id| records.track_of(*id) == Some(track));
    let filter = of_it.filter(is_filter).next().unwrap();
    let voices = records.get(filter).unwrap().owner().unwrap();
    let steps = vec![
        Step::set(clip, "loop", Value::Time(Ticks(960))),
        Step::set(voices, "set.release", 1_000.0),
    ];
    song.edit(steps, agent().by).unwrap();
    (song, clip)
}

fn with_player(song: &Song, clip: Id, code: &str) -> (Song, Id) {
    let mut song = song.clone();
    let player = song.new_id(Kind::Player);
    let fields: [(&str, Value); 5] = [
        ("name", "Player".into()),
        ("on", clip.into()),
        ("code", code.into()),
        ("seed", 1i64.into()),
        ("by", "Agent".into()),
    ];
    let made = vec![Step::make(player, fields)];
    song.edit(made, agent().by).unwrap();
    (song, player)
}

fn open(song: &Song) -> OpenSong {
    let helper = Helper {
        program: env!("CARGO_BIN_EXE_dawai").into(),
        words: vec!["run-players".into()],
    };
    OpenSong::new(song.clone(), Moves::Steps).runs_players_by(helper)
}

fn does(open: &mut OpenSong, act: Act) {
    open.cue("it", vec![act], agent().at(When::Now)).unwrap();
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

#[track_caller]
fn same(a: &[[f32; 2]], b: &[[f32; 2]]) {
    assert_eq!(a.len(), b.len());
    let differs = a.iter().zip(b).position(|(a, b)| a != b);
    assert_eq!(differs, None);
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let each = sound.as_flattened().iter();
    each.fold(0.0, |most, one| one.abs().max(most))
}

/// Each tail rings over several of the loops after it.
#[test]
fn a_long_tail_on_a_clip_of_one_beat_sounds_as_if_it_was_written() {
    let (song, clip) = a_song();
    let (with, player) = with_player(&song, clip, SAME);
    let (mut open, mut twin) = (self::open(&with), self::open(&song));
    does(&mut open, Act::StartPlayer { player });
    open.play().unwrap();
    twin.play().unwrap();
    let mut goes = |open: &mut OpenSong| {
        same(
            &played(open, 9 * SECOND / 2),
            &played(&mut twin, 9 * SECOND / 2),
        )
    };
    goes(&mut open);
    let is = open.stage().player(player);
    let PlayerIs::Running {
        in_loop: Some(one), ..
    } = is
    else {
        panic!("{is:?}");
    };
    assert!(one.n > 5, "{one:?}");
    // The clip ends in here, and its last tail rings on.
    goes(&mut open);
    let is = open.stage().player(player);
    assert!(
        matches!(is, PlayerIs::Running { in_loop: None, .. }),
        "{is:?}"
    );
    assert_eq!(open.how_are_you().late, Default::default());
}

#[test]
fn one_that_gets_stuck_leaves_whats_written_and_is_stopped_after_three() {
    let (song, clip) = a_song();
    let code = "function loop({n, notes}) { while (n > 1); return notes }";
    let (with, player) = with_player(&song, clip, code);
    let (mut open, mut twin) = (self::open(&with), self::open(&song));
    does(&mut open, Act::StartPlayer { player });
    open.play().unwrap();
    twin.play().unwrap();
    same(
        &played(&mut open, 5 * SECOND),
        &played(&mut twin, 5 * SECOND),
    );
    let is = open.stage().player(player);
    let stopped = matches!(
        is,
        PlayerIs::Ended {
            how: Ended::OutOfTime,
            ..
        }
    );
    assert!(stopped, "{is:?}");
}

#[test]
fn stopping_it_ends_what_it_has_sounding() {
    let (mut song, clip) = a_song();
    let notes = song.records().naming_of(clip, Kind::Note);
    let mut steps: Vec<Step> = notes.map(Step::Remove).collect();
    // Only the other track's, so that nothing else is heard.
    let others = song.records().of(Kind::Clip).map(|(id, _)| id);
    steps.extend(others.filter(|id| *id != clip).map(Step::Remove));
    steps.push(Step::set(clip, "loop", Value::Time(Ticks(4 * 960))));
    let voices = song.records().of(Kind::Node).map(|(id, _)| id);
    let is_long = |id: &Id| song.records().value(*id, "set.release") == Some(1_000.0.into());
    steps.extend(
        voices
            .filter(is_long)
            .map(|id| Step::set(id, "set.release", 50.0)),
    );
    song.edit(steps, agent().by).unwrap();
    let code = "function loop() { return [{at: 0, pitch: 45, length: 4, velocity: 100}] }";
    let (with, player) = with_player(&song, clip, code);
    let mut open = self::open(&with);
    does(&mut open, Act::StartPlayer { player });
    open.play().unwrap();
    assert!(loudest(&played(&mut open, SECOND)) > 0.01);
    does(&mut open, Act::EndPlayer { player });
    played(&mut open, SECOND / 2);
    assert_eq!(loudest(&played(&mut open, SECOND / 4)), 0.0);
}

/// What the clip in [`one_after_another`] has.
#[derive(Clone, Copy)]
enum First {
    /// A player on it, and this written under it, which isn't heard.
    Played(&'static [[f64; 3]]),
    /// What that player gives, written.
    Written,
}

/// The last note of a loop of four beats, ending with it: where it begins, how long it is, and its pitch.
const LAST: [f64; 3] = [2.0, 2.0, 45.0];
const LAST_ONE: &str = "function loop() { return [{at: 2, pitch: 45, length: 2, velocity: 100}] }";

/// A clip of four beats that goes once round, with a player on it that gives [`LAST`] or with that written. After it, if there's
/// anything to follow, a clip that goes on in the same four beats, so what's written there on beat 3 is held over the edge.
fn one_after_another(first: First, then: &[[f64; 3]]) -> OpenSong {
    let (mut song, clip) = a_song();
    let records = song.records();
    let track = records.get(clip).unwrap().owner().unwrap();
    let notes = records.naming_of(clip, Kind::Note);
    let mut steps: Vec<Step> = notes.map(Step::Remove).collect();
    // Nothing else is heard.
    let others = records.of(Kind::Clip).map(|(id, _)| id);
    steps.extend(others.filter(|id| *id != clip).map(Step::Remove));
    let beats = |beats: f64| Value::from(Ticks::from_quarters(beats));
    steps.push(Step::set(clip, "loop", beats(4.0)));
    steps.push(Step::set(clip, "for", beats(4.0)));
    let written = match first {
        First::Played(under) => under,
        First::Written => &[LAST],
    };
    let mut all = vec![(clip, written)];
    if !then.is_empty() {
        let next = song.new_id(Kind::Clip);
        let fields: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "Next".into()),
            ("at", beats(4.0)),
            ("for", beats(4.0)),
            ("loop", beats(8.0)),
            ("from", beats(4.0)),
        ];
        steps.push(Step::make(next, fields));
        all.push((next, then));
    }
    for (clip, notes) in all {
        for [at, long, pitch] in notes {
            let fields: [(&str, Value); 5] = [
                ("in", clip.into()),
                ("at", beats(*at)),
                ("for", beats(*long)),
                ("pitch", (*pitch).into()),
                ("velocity", 100.0.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), fields));
        }
    }
    song.edit(steps, agent().by).unwrap();
    let mut open = match first {
        First::Written => self::open(&song),
        First::Played(_) => {
            let (with, player) = with_player(&song, clip, LAST_ONE);
            let mut open = self::open(&with);
            does(&mut open, Act::StartPlayer { player });
            open
        }
    };
    open.play().unwrap();
    open
}

/// The song has 91 beats a minute, so the clip ends after 2.64 s.
fn the_same_over_the_edge(then: &[[f64; 3]], under: &'static [[f64; 3]]) {
    let mut open = one_after_another(First::Played(under), then);
    let mut twin = one_after_another(First::Written, then);
    let (a, b) = (played(&mut open, 5 * SECOND), played(&mut twin, 5 * SECOND));
    // It rings, or there's nothing to compare.
    assert!(loudest(&b[27 * SECOND / 10..3 * SECOND]) > 0.01);
    same(&a, &b);
}

/// What a player gave isn't written anywhere, and still rings out as if it was.
#[test]
fn the_last_note_of_a_player_rings_out_after_its_clip() {
    the_same_over_the_edge(&[], &[]);
}

/// Under the player the same note is written, but nobody heard that begin.
#[test]
fn a_note_held_into_the_next_clip_is_heard_after_a_player() {
    the_same_over_the_edge(&[[3.0, 3.0, 57.0]], &[[3.0, 1.0, 57.0]]);
}
