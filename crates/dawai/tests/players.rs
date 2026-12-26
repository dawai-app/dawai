//! Players in the open song, with their code really run in a helper, on a clock that only moves when it's told to. A player that gives
//! back what's written has to sound exactly like the clip without one, so that's what most of these compare with.
use dawai::{Moves, OpenSong, RATE, What, test_song};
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

/// A clip's notes: where each begins, how long it is, and its pitch.
type Beats = [[f64; 3]];

/// The last note of a loop of four beats, ending with it.
const LAST: [f64; 3] = [2.0, 2.0, 45.0];
const LAST_ONE: &str = "function loop() { return [{at: 2, pitch: 45, length: 2, velocity: 100}] }";

/// A clip of four beats that goes round after this many, with a player on it if there's code. After it, if there's anything to
/// follow, a clip that begins four beats in, so what's written there on beat 3 is held over the edge.
fn one_after_another(round: f64, written: &Beats, code: Option<&str>, then: &Beats) -> OpenSong {
    let (mut song, clip) = a_song();
    let records = song.records();
    let track = records.get(clip).unwrap().owner().unwrap();
    let notes = records.naming_of(clip, Kind::Note);
    let mut steps: Vec<Step> = notes.map(Step::Remove).collect();
    // Nothing else is heard.
    let others = records.of(Kind::Clip).map(|(id, _)| id);
    steps.extend(others.filter(|id| *id != clip).map(Step::Remove));
    let beats = |beats: f64| Value::from(Ticks::from_quarters(beats));
    steps.push(Step::set(clip, "loop", beats(round)));
    steps.push(Step::set(clip, "for", beats(4.0)));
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
                ("len", beats(*long)),
                ("pitch", (*pitch as i64).into()),
                ("vel", 100i64.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), fields));
        }
    }
    song.edit(steps, agent().by).unwrap();
    let player = code.map(|code| {
        let (with, player) = with_player(&song, clip, code);
        song = with;
        player
    });
    let mut open = self::open(&song);
    if let Some(player) = player {
        does(&mut open, Act::StartPlayer { player });
    }
    open.play().unwrap();
    open
}

/// The song has 91 beats a minute, so the clip ends after 2.64 s.
fn over_the_edge(mut open: OpenSong) -> Vec<[f32; 2]> {
    let sound = played(&mut open, 5 * SECOND);
    // It rings, or there's nothing to compare.
    assert!(loudest(&sound[27 * SECOND / 10..3 * SECOND]) > 0.01);
    sound
}

/// What a player gave isn't written anywhere, and still rings out as if it was.
#[test]
fn the_last_note_of_a_player_rings_out_after_its_clip() {
    let open = one_after_another(4.0, &[], Some(LAST_ONE), &[]);
    let twin = one_after_another(4.0, &[LAST], None, &[]);
    same(&over_the_edge(open), &over_the_edge(twin));
}

/// Under the player the same note is written, but nobody heard that begin.
#[test]
fn a_note_held_into_the_next_clip_is_heard_after_a_player() {
    let then = [[3.0, 3.0, 57.0]];
    let open = one_after_another(4.0, &[[3.0, 1.0, 57.0]], Some(LAST_ONE), &then);
    let twin = one_after_another(4.0, &[LAST], None, &then);
    same(&over_the_edge(open), &over_the_edge(twin));
}

/// Its own note rings out, and the next clip plays the rest of the one it holds: both are heard, though they began as one.
#[test]
fn a_players_note_doesnt_go_on_as_the_same_note_in_the_next_clip() {
    let then = [[2.0, 4.0, 45.0]];
    let both = over_the_edge(one_after_another(4.0, &[], Some(LAST_ONE), &then));
    let first = over_the_edge(one_after_another(4.0, &[LAST], None, &[]));
    let second = over_the_edge(one_after_another(4.0, &[], None, &then));
    for (i, both) in both.iter().enumerate() {
        for side in [0, 1] {
            let wants = first[i][side] + second[i][side];
            assert!(
                (both[side] - wants).abs() < 1e-4,
                "{both:?}, not {wants} on {i}"
            );
        }
    }
}

/// In the last loop the player got stuck, so its clip's own note goes on into the next one.
#[test]
fn whats_written_goes_on_into_the_next_clip_after_a_player_thats_late() {
    let code = "function loop({n, notes}) { while (n > 1); return notes }";
    let (written, then) = ([[1.0, 1.0, 57.0]], [[3.0, 3.0, 57.0]]);
    let open = one_after_another(2.0, &written, Some(code), &then);
    let twin = one_after_another(2.0, &written, None, &then);
    same(&over_the_edge(open), &over_the_edge(twin));
}

/// One clip on a track that has nothing else. It begins partway in its loop, in a held note, and a note goes on past the loop's end.
fn with_a_clip(in_the_grid: bool) -> (OpenSong, Id, Id) {
    let (mut song, first) = a_song();
    let track = song.records().get(first).unwrap().owner().unwrap();
    let old: Vec<Step> = (song.records().of(Kind::Clip))
        .map(|(id, _)| Step::Remove(id))
        .collect();
    song.edit(old, agent().by).unwrap();
    let (clip, row) = (song.new_id(Kind::Clip), song.new_id(Kind::Row));
    let mut fields: Vec<(&str, Value)> = vec![
        ("in", track.into()),
        ("name", "Held".into()),
        ("loop", Ticks(3840).into()),
        ("from", Ticks(2000).into()),
    ];
    let mut steps = vec![];
    match in_the_grid {
        true => {
            let of_row: [(&str, Value); 2] = [("name", "Loops".into()), ("order", 9.0.into())];
            steps.push(Step::make(row, of_row));
            fields.push(("row", row.into()));
        }
        false => fields.extend([("at", Ticks(7680).into()), ("for", Ticks(9000).into())]),
    }
    steps.push(Step::make(clip, fields));
    for (at, long, pitch) in [(0, 480, 36), (1920, 3000, 40), (3600, 480, 43)] {
        let note: [(&str, Value); 5] = [
            ("in", clip.into()),
            ("at", Ticks(at).into()),
            ("len", Ticks(long).into()),
            ("pitch", i64::from(pitch).into()),
            ("vel", 100i64.into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Note), note));
    }
    song.edit(steps, agent().by).unwrap();
    let (song, player) = with_player(&song, clip, SAME);
    (open(&song), track, player)
}

#[test]
fn the_first_loops_of_one_that_gives_whats_written_sound_as_the_clip_does() {
    for in_the_grid in [false, true] {
        let (song, track, player) = with_a_clip(in_the_grid);
        let records = song.stage().song().records();
        let loops = song.stage().first_loops(records, player).unwrap();
        // On the timeline two whole loops fit, counted from where the first would begin.
        let count = if in_the_grid { 4 } else { 2 };
        assert_eq!(loops.asks.len(), count);
        let gave = loops.asks.iter().map(|ask| match &ask.to {
            stage::To::Clip(notes) => stage::Gave {
                notes: Some(notes.clone()),
                ..Default::default()
            },
            _ => panic!("it's on a clip"),
        });
        let gave: Vec<stage::Gave> = gave.collect();
        let sound = |given| {
            let what = What::Bars {
                from: loops.from,
                to: loops.to,
                tracks: vec![track],
                only_these: false,
                launched: in_the_grid.then_some(loops.clip).into_iter().collect(),
                given,
            };
            let mut sound = vec![];
            let rendered = song
                .to_hear(what)
                .run(|piece| sound.extend_from_slice(piece));
            assert_eq!(rendered.unwrap().off, []);
            sound
        };
        let written = sound(None);
        assert!(loudest(&written) > 0.01);
        same(&written, &sound(Some((track, loops.notes(records, &gave)))));

        // Each loop has its own notes, in its own place.
        let mut other = gave.clone();
        other[0].notes = Some(vec![]);
        other[1].notes.as_mut().unwrap().truncate(1);
        let notes = loops.notes(records, &other[..2]);
        let at: Vec<i64> = notes
            .notes
            .iter()
            .map(|note| notes.from.0 + note.at.0)
            .collect();
        assert_eq!(at, [loops.from.0 - 2000 + 3840]);
    }
}
