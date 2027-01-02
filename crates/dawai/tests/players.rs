//! Players in the open song, with their code really run in a helper, on a clock that only moves when it's told to. A player that gives
//! back what's written has to sound exactly like the clip without one, so that's what most of these compare with.
use dawai::{Moves, OpenSong, RATE, What, test_song};
use players::Helper;
use song::{By, Id, Kind, Song, Step, Value, Who};
use stage::{Act, Ask, Ended, FirstLoops, Gave, Performed, PlayerIs, SetsTried, When, sets_tried};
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
    let (mut song, clip) = a_song();
    // Or it would stop by itself.
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(400.0));
    song.edit(vec![end], agent().by).unwrap();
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
            stage::To::Clip(notes) => gives(Some(notes.clone())),
            _ => panic!("it's on a clip"),
        });
        let gave: Vec<_> = gave.collect();
        let (clip, _) = loops.on_clip.unwrap();
        let sound = |given: Option<Performed>| {
            let launched = (in_the_grid && given.is_none()).then_some(clip);
            let what = What::Bars {
                from: loops.from,
                to: loops.to,
                tracks: vec![track],
                only_these: false,
                launched: launched.into_iter().collect(),
                given,
            };
            rendered(&song, what)
        };
        let written = sound(None);
        assert!(loudest(&written) > 0.01);
        same(&written, &sound(Some(loops.performed(records, &gave))));

        // Each loop has its own notes, in its own place.
        let mut other = gave.clone();
        other[0].0.notes = Some(vec![]);
        other[1].0.notes.as_mut().unwrap().truncate(1);
        let performed = loops.performed(records, &other[..2]);
        let given = performed.players[&track].given.iter();
        let at = given.flat_map(|one| one.notes.iter().map(|note| one.from.0 + note.at.0));
        let at: Vec<i64> = at.collect();
        assert_eq!(at, [loops.from.0 - 2000 + 3840]);
    }
}

fn gives(notes: Option<Vec<stage::PlayersNote>>) -> (Gave, SetsTried) {
    let gave = Gave {
        notes,
        ..Gave::default()
    };
    (gave, SetsTried::default())
}

fn rendered(song: &OpenSong, what: What) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let rendered = song
        .to_hear(what)
        .run(|piece| sound.extend_from_slice(piece));
    assert_eq!(rendered.unwrap().off, []);
    sound
}

/// A loud note on the same track that rings for a second, up to where the player's clip begins.
#[test]
fn a_clip_right_before_the_players_isnt_in_its_first_loops() {
    let sound = |with_one_before: bool| {
        let (mut song, first) = a_song();
        let track = song.records().get(first).unwrap().owner().unwrap();
        let mut steps = vec![Step::set(first, "at", Ticks(7680))];
        if with_one_before {
            let clip = song.new_id(Kind::Clip);
            let fields: [(&str, Value); 6] = [
                ("in", track.into()),
                ("name", "Before".into()),
                ("at", Ticks(3840).into()),
                ("for", Ticks(3840).into()),
                ("loop", Ticks(3840).into()),
                ("from", Ticks(0).into()),
            ];
            steps.push(Step::make(clip, fields));
            let note: [(&str, Value); 5] = [
                ("in", clip.into()),
                ("at", Ticks(0).into()),
                ("len", Ticks(3840).into()),
                ("pitch", 40i64.into()),
                ("vel", 127i64.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), note));
        }
        song.edit(steps, agent().by).unwrap();
        let (song, player) = with_player(&song, first, SAME);
        let song = open(&song);
        let records = song.stage().song().records();
        let loops = song.stage().first_loops(records, player).unwrap();
        let gave: Vec<_> = loops.asks.iter().map(|_| gives(None)).collect();
        let bars = |given| What::Bars {
            from: loops.from,
            to: loops.to,
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given,
        };
        let given = rendered(&song, bars(Some(loops.performed(records, &gave))));
        (given, rendered(&song, bars(None)))
    };
    let ((alone, _), (after, written)) = (sound(false), sound(true));
    assert!(loudest(&alone) > 0.01);
    same(&alone, &after);
    // It does ring there in the song.
    assert!(alone != written);
}

const BAR: i64 = 3840;

/// The song for tests with 12 bars of its two clips, a player on one of these, and the filter of its bass.
fn long_song(on: impl Fn(Id) -> (Id, Option<&'static str>), code: &str) -> (OpenSong, Id, Id) {
    let mut song = test_song(1).unwrap();
    let records = song.records();
    let clips = records.of(Kind::Clip).map(|(id, _)| id);
    let mut steps: Vec<Step> = clips
        .map(|clip| Step::set(clip, "for", Ticks(12 * BAR)))
        .collect();
    let bass = |id: &Id| {
        let track = records.track_of(*id);
        track.and_then(|track| records.name(track)) == Some("Bass")
    };
    let is_filter = |id: &Id| records.value(*id, "is") == Some("filter".into());
    let nodes = records.of(Kind::Node).map(|(id, _)| id);
    let filters: Vec<Id> = nodes.filter(|id| is_filter(id) && bass(id)).collect();
    let filter = filters[0];
    let player = song.new_id(Kind::Player);
    let (on, setting) = on(filter);
    let fields: [(&str, Value); 5] = [
        ("name", "Player".into()),
        ("on", on.into()),
        ("code", code.into()),
        ("seed", 1i64.into()),
        ("by", "Agent".into()),
    ];
    let setting = setting.map(|setting| ("setting", setting.into()));
    steps.push(Step::make(player, fields.into_iter().chain(setting)));
    song.edit(steps, agent().by).unwrap();
    (open(&song), player, filter)
}

/// Bars counted from 1, both of them in it.
fn bars((first, last): (i64, i64), given: Option<Performed>) -> What {
    What::Bars {
        from: Ticks((first - 1) * BAR),
        to: Ticks(last * BAR),
        tracks: vec![],
        only_these: false,
        launched: vec![],
        given,
    }
}

fn loops_in(song: &OpenSong, player: Id, (first, last): (i64, i64)) -> FirstLoops {
    let records = song.stage().song().records();
    let bars = (Ticks((first - 1) * BAR), Ticks(last * BAR));
    song.stage().first_loops_in(records, player, bars).unwrap()
}

/// Also where the bars begin partway in the four that a loop is for: what's written before them rings into them.
#[test]
fn one_on_the_song_that_gives_whats_written_sounds_as_those_bars_do() {
    let (song, player, _) = long_song(|_| (Id::SONG, None), "");
    let records = song.stage().song().records();
    for (which, begins) in [((1, 8), [1, 5]), ((5, 12), [5, 9]), ((6, 9), [5, 9])] {
        let loops = loops_in(&song, player, which);
        let all: Vec<(u64, i64)> = loops.asks.iter().map(|ask| (ask.n, ask.bar)).collect();
        assert_eq!(all, [(1, begins[0]), (2, begins[1])]);
        let written = rendered(&song, bars(which, None));
        assert!(loudest(&written) > 0.01);
        // In the second one it leaves the first track out.
        let gave = loops.asks.iter().map(|ask| {
            let mut tracks = ask.tracks.to_vec();
            tracks.truncate(3 - ask.n as usize);
            let gave = Gave {
                tracks,
                ..Gave::default()
            };
            (gave, SetsTried::default())
        });
        let gave: Vec<_> = gave.collect();
        let given = loops.performed(records, &gave);
        same(&written, &rendered(&song, bars(which, Some(given))));
        let mut silent = gave.clone();
        for (gave, _) in &mut silent {
            for (_, notes) in &mut gave.tracks {
                notes.clear();
            }
        }
        let given = loops.performed(records, &silent);
        assert!(written != rendered(&song, bars(which, Some(given))));
    }
}

#[test]
fn a_setting_is_the_songs_until_a_loop_sets_it_and_stays_where_a_loop_leaves_it() {
    let on = |filter| (filter, Some("cutoff"));
    let (mut song, player, filter) = long_song(on, "");
    let loops = loops_in(&song, player, (1, 8));
    let sound = |song: &OpenSong, sets: [Option<f64>; 2]| {
        let gave = sets.map(|to| {
            let points = |to: f64| [(Ticks(0), to.into(), stage::PointThen::Hold)].into();
            let sets = SetsTried {
                sets: to
                    .map(|to| (filter, "cutoff".to_string(), points(to)))
                    .into_iter()
                    .collect(),
                put_right: vec![],
            };
            (Gave::default(), sets)
        });
        let given = loops.performed(song.stage().song().records(), &gave);
        rendered(song, bars((1, 8), Some(given)))
    };
    let written = rendered(&song, bars((1, 8), None));
    same(&written, &sound(&song, [None, None]));
    let both = sound(&song, [Some(1_500.0), Some(1_500.0)]);
    same(&both, &sound(&song, [Some(1_500.0), None]));
    let second = sound(&song, [None, Some(1_500.0)]);
    // The setting slides there just before.
    let half = written.len() / 2;
    same(&written[..half - 480], &second[..half - 480]);
    assert!(written[half..] != second[half..]);
    // As with a setting that stands there.
    song.edit(vec![Step::set(filter, "set.cutoff", 1_500.0)], agent())
        .unwrap();
    same(&both, &rendered(&song, bars((1, 8), None)));
}

/// The first of its loops leaves out the bass, and each has other notes and another sweep, by which loop it is and by the bar.
const TURNS: &str = "function loop({n, bar, tracks}) { return {Tune: tracks.Tune.slice(0, 2 * n + bar), ...(n == 1 ? {} : {Bass: tracks.Bass.slice(3)}), set: {'Bass/filter.cutoff': [{at: 0, value: 100 * n + 20 * bar, then: 'line'}, {at: 16, value: 4000 / n}]}} }";

#[test]
fn started_for_real_at_the_same_bar_it_sounds_the_same() {
    let (mut song, player, filter) = long_song(|_| (Id::SONG, None), TURNS);
    let loops = loops_in(&song, player, (5, 12));
    let (tell, told) = std::sync::mpsc::channel();
    let tells = Box::new(move |went| tell.send(went).unwrap());
    tools::Dawai::tries_players(&mut song, loops.asks.clone(), tells).unwrap();
    let went = told.recv().unwrap().into_iter();
    let records = song.stage().song().records();
    let finds = |_: &song::Records, names: &[&str]| {
        assert_eq!(names, ["Bass/filter.cutoff"]);
        vec![Ok((filter, "cutoff".to_string()))]
    };
    let gave = went.map(|gave| {
        let gave = gave.unwrap();
        let sets = sets_tried(records, player, &gave, &finds).unwrap();
        (gave, sets)
    });
    let gave: Vec<_> = gave.collect();
    let given = loops.performed(records, &gave);
    let measured = rendered(&song, bars((5, 12), Some(given)));
    let written = rendered(&song, bars((5, 12), None));

    // What's written plays for four bars before, and then it's started.
    let at = |bar: i64| {
        let map = stage::time_map(song.stage().song().records());
        let sample = map.seconds(Ticks((bar - 1) * BAR)).0 * f64::from(RATE);
        sample.round() as usize
    };
    let (begins, ends) = (at(5), at(13));
    song.cue(
        "play",
        vec![Act::Play { from: None }],
        agent().at(When::Now),
    )
    .unwrap();
    song.cue(
        "start",
        vec![Act::StartPlayer { player }],
        agent().at(When::AtBar(5)),
    )
    .unwrap();
    let real = played(&mut song, ends);
    let real = &real[begins..];
    assert_eq!(real.len(), measured.len());
    let sum = |a: &[[f32; 2]], b: &[[f32; 2]]| {
        let each = a.iter().zip(b).map(|(a, b)| (a[0] - b[0]).powi(2));
        each.sum::<f32>().sqrt()
    };
    let (differs, other) = (sum(real, &measured), sum(real, &written));
    println!("{differs} from the real one, and what's written {other}");
    assert!(differs < other / 100.0, "{differs}, and {other}");
}
