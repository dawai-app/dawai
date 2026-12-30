//! The song stops where the playhead comes to its end, and stays there. "At the end of the song" in plan/core.md has the rules.
//!
//! What's said of what's to come goes by it too: what waits for later, and the next bars.
//!
//! The song here ends after eight bars, where its two clips do.
use common::{by, movers::*};
use nodes as _;
use players::Gave;
use song::random::Dice;
use song::{ClipAt, Id, Kind, NewClip, Part, RowAt, Song, Step};
use stage::{Act, Ask, Long, Loops, Stage, Told, What, When};
use time::Ticks;

mod common;

const END: i64 = 8;

fn person() -> Ask {
    Ask::person(by("p1"))
}

fn agent(when: When) -> Ask {
    Ask::agent(by("a1")).at(when)
}

/// Where a bar begins, counted from 1.
fn start(bar: i64) -> Ticks {
    Ticks((bar - 1) * BAR)
}

/// These bars, with both of them in it.
fn bars(first: i64, last: i64) -> Act {
    let (from, to) = (start(first), start(last + 1));
    Act::Loop(Loops::These { from, to })
}

fn silence(_: usize, _: u64) -> Went {
    Some(Ok(Gave::default()))
}

fn sets_the_end(bar: i64) -> Step {
    Step::set(Id::SONG, "end", start(bar))
}

/// An empty clip of one bar.
fn a_clip(t: &mut Tried, to: ClipAt) -> (Id, Vec<Step>) {
    let clip = NewClip {
        name: "More".into(),
        repeats: Ticks(BAR),
        from: Ticks(0),
        notes: vec![],
        curves: vec![],
        signature: None,
        to,
    };
    t.stage.make_steps(|song| {
        let mut draft = song.draft();
        let clip = draft.put_clip(clip).unwrap().clip;
        (clip, draft.steps().to_vec())
    })
}

fn in_the_grid(t: &mut Tried) -> Id {
    let (track, row) = (t.tracks[0], RowAt::New("Row 1".into()));
    let (clip, steps) = a_clip(t, ClipAt::Grid { track, row });
    t.stage.edit(steps, person()).unwrap();
    clip
}

/// A clip in this bar, and a level that would be heard before that. So an agent's waits until it's time.
fn more_in(t: &mut Tried, bar: i64) -> Vec<Step> {
    let to = ClipAt::Song {
        track: t.tracks[0],
        at: start(bar),
        long: None,
    };
    let (_, mut steps) = a_clip(t, to);
    let records = t.stage.song().records();
    let level = records.own_node(t.tracks[0], Part::Level).unwrap();
    steps.push(Step::set(level, "set.level", -9.0));
    steps
}

/// It's stopped by itself after so many bars, on the exact sample, and stands here.
#[track_caller]
fn has_ended(stage: &Stage, bars: f64, song: Ticks) {
    assert!(!stage.is_playing(), "it plays on");
    let after = (bars * SAMPLES as f64).round() as i64;
    assert_eq!((stage.played(), stage.now().song), (after, song));
}

/// It would have stopped by now.
#[track_caller]
fn plays(stage: &Stage) {
    assert!(stage.is_playing(), "it stopped at {:?}", stage.now());
}

fn far(t: &Tried) -> f64 {
    t.stage.played() as f64 / SAMPLES as f64
}

#[test]
fn it_stops_on_the_exact_sample_with_an_end_that_is_set_and_without_one() {
    let mut t = tried(false);
    let before = t.stage.log_since(0).last().unwrap().number;
    let landed = t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));
    assert!(landed.iter().all(|landed| landed.stopped_by.is_none()));
    // One entry in the log, by nobody, and the song is as it was.
    let since: Vec<_> = t.stage.log_since(before).collect();
    assert_eq!(since.len(), 1, "{since:?}");
    let noted = since[0].noted.unwrap();
    assert_eq!((&noted.what, &noted.by), (&What::Landing, &None));

    // Before the last clip is over, in the middle of a bar, and after it.
    for (end, after) in [(Ticks(5_000), 5_000.0 / BAR as f64), (start(12), 11.0)] {
        let mut t = tried(false);
        t.edits(Step::set(Id::SONG, "end", end));
        t.stage.play_to(20 * SAMPLES);
        has_ended(&t.stage, after, end);
    }

    // Nothing is on the timeline, so there's no end.
    let mut stage = Stage::new(Song::new(translator::nodes()), 48_000.0);
    stage.play();
    stage.play_to(500 * SAMPLES);
    plays(&stage);
}

#[test]
fn bars_that_go_round_keep_it_going() {
    let mut t = tried(false);
    t.stage.play_to(7 * SAMPLES + 100);
    t.cue(vec![bars(8, 8)]);
    t.stage.play_to(20 * SAMPLES + 100);
    plays(&t.stage);
    t.cue(vec![Act::Loop(Loops::Off)]);
    t.stage.play_to(40 * SAMPLES);
    has_ended(&t.stage, 21.0, start(9));

    // Also after the end, and once they're off it stops right where it is.
    let mut t = tried(false);
    t.stage.play_to(100);
    t.stage.cue("loop", vec![bars(11, 12)], person()).unwrap();
    t.stage.play_to(20 * SAMPLES + 100);
    plays(&t.stage);
    let now = t.stage.now().song;
    assert!(start(11) < now && now < start(13));
    let after = far(&t);
    t.cue(vec![Act::Loop(Loops::Off)]);
    has_ended(&t.stage, after, now);

    // The song comes to them before its end, or right at it.
    for (first, last) in [(6, 7), (7, 12), (END + 1, END + 1)] {
        let mut t = tried(false);
        t.stage
            .cue("loop", vec![bars(first, last)], person())
            .unwrap();
        t.stage.jump(start(2));
        t.stage.play_to(30 * SAMPLES);
        plays(&t.stage);
        assert!(t.stage.goes_round_now().is_some());
    }
    // It doesn't come to those after it.
    let mut t = tried(false);
    t.stage.play_to(100);
    t.cue(vec![bars(11, 12)]);
    t.stage.jump(start(8));
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 1.0 + 100.0 / SAMPLES as f64, start(9));

    // Somewhere else they don't.
    let mut t = tried(false);
    t.stage.play_to(100);
    t.cue(vec![bars(1, 2)]);
    t.stage.jump(start(8));
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 1.0 + 100.0 / SAMPLES as f64, start(9));
}

#[test]
fn a_launched_clip_keeps_it_going_until_it_is_stopped() {
    let mut t = tried(false);
    let clip = in_the_grid(&mut t);
    // Right on the end: what's due there lands first.
    let launch = vec![Act::Launch { clip }];
    let ask = agent(When::AtBar(END + 1));
    t.stage.cue("launch", launch, ask).unwrap();
    t.stage.play_to(20 * SAMPLES);
    plays(&t.stage);
    assert_eq!(t.stage.now().song, start(21));
    t.cue(vec![Act::Back { track: None }]);
    has_ended(&t.stage, 20.0, start(21));
}

#[test]
fn a_player_on_the_song_keeps_it_going_and_one_on_a_clip_does_not() {
    let mut t = tried(false);
    let player = t.stage.make_steps(|song| song.new_id(Kind::Player));
    let fields = [
        ("on", Id::SONG.into()),
        ("name", "All".into()),
        ("code", "// 2".into()),
        ("seed", 7i64.into()),
        ("by", "Agent".into()),
    ];
    t.edits(make(player, &fields));
    t.cue(vec![Act::StartPlayer { player }]);
    t.plays_on(20.5, silence);
    plays(&t.stage);
    let now = t.stage.now().song;
    t.cue(vec![Act::EndPlayer { player }]);
    has_ended(&t.stage, 20.5, now);

    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(6.0, silence);
    assert!(t.runs(0));
    t.plays_on(20.0, silence);
    has_ended(&t.stage, 8.0, start(9));
}

#[test]
fn a_hand_a_ramp_and_a_change_that_waits_do_not() {
    let mut t = tried(false);
    t.stage.play_to(6 * SAMPLES);
    let ramp = Act::Ramp {
        node: t
            .stage
            .song()
            .records()
            .own_node(Id::MAIN, Part::Level)
            .unwrap(),
        setting: "level".into(),
        to: (-20.0).into(),
        over: Long::Bars(8),
    };
    t.cue(vec![ramp]);
    // It isn't let go.
    t.turns(300.0);
    let more = more_in(&mut t, 20);
    let waits = t.stage.edit(more, agent(When::AtBar(12))).unwrap().unwrap();
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));
    // It goes on waiting, and the song hasn't got its clip yet.
    let waiting: Vec<u64> = t.stage.waiting().iter().map(|one| one.number).collect();
    assert_eq!(waiting, [waits.number]);
}

/// The next Play would be stopped or moved by those.
#[test]
fn cues_that_would_play_or_stop_it_are_taken_out_and_the_others_wait() {
    let mut t = tried(false);
    let clip = in_the_grid(&mut t);
    let mut cue = |act: Act, bar| {
        let asked = t.stage.cue("it", vec![act], agent(When::AtBar(bar)));
        asked.unwrap().number
    };
    let stop = cue(Act::Stop, 11);
    let jump = cue(
        Act::Play {
            from: Some(start(2)),
        },
        12,
    );
    let launch = cue(Act::Launch { clip }, 13);
    t.stage.take_news();
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));
    let waiting: Vec<u64> = t.stage.waiting().iter().map(|one| one.number).collect();
    assert_eq!(waiting, [launch]);
    let news = t.stage.take_news().into_iter();
    let told = news.filter(|one| one.what == Told::SongEnded);
    let told: Vec<u64> = told.map(|one| one.number).collect();
    assert_eq!(told, [stop, jump]);
}

#[test]
fn a_clip_that_lands_before_the_end_or_on_it_moves_it_and_a_later_one_does_not() {
    for bar in [5, END + 1] {
        let mut t = tried(false);
        let more = more_in(&mut t, 12);
        t.stage.edit(more, agent(When::AtBar(bar))).unwrap();
        t.stage.play_to(20 * SAMPLES);
        has_ended(&t.stage, 12.0, start(13));
    }
    let mut t = tried(false);
    let more = more_in(&mut t, 12);
    t.stage.edit(more, agent(When::AtBar(END + 2))).unwrap();
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));

    // Once the song has stopped, somebody puts more there. The playhead stands before that, and Play goes on.
    let more = more_in(&mut t, 14);
    t.stage.edit(more, person()).unwrap();
    assert!(!t.stage.is_playing());
    t.stage.play();
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.stage.now().song.0 / BAR, 8);
    t.stage.play_to(30 * SAMPLES);
    has_ended(&t.stage, 14.0, start(15));
}

#[test]
fn an_end_that_comes_to_lie_behind_stops_it_right_there() {
    let half = 4.5;
    let here = Ticks(4 * BAR + BAR / 2);
    // Somebody moves it back.
    let mut t = tried(false);
    t.plays_on(half, silence);
    t.edits(sets_the_end(3));
    has_ended(&t.stage, half, here);

    // The clips after that go.
    let mut t = tried(false);
    t.plays_on(half, silence);
    let gone = t.clips.map(|clip| Step::set(clip, "for", Ticks(BAR)));
    t.stage.edit(gone.into(), person()).unwrap();
    has_ended(&t.stage, half, here);

    // It jumps past it.
    let mut t = tried(false);
    t.plays_on(half, silence);
    t.cue(vec![Act::Play {
        from: Some(start(30)),
    }]);
    has_ended(&t.stage, half, start(30));
}

#[test]
fn play_at_the_end_or_after_it_begins_at_the_marker() {
    let mut t = tried(false);
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));
    // A person's.
    t.stage.play();
    t.stage.play_to(9 * SAMPLES);
    assert_eq!((t.stage.is_playing(), t.stage.now().song), (true, start(2)));
    // From long after the end, and an agent's.
    t.stage.pause();
    t.stage.jump(start(30));
    t.cue(vec![Act::Play { from: None }]);
    t.stage.play_to(11 * SAMPLES);
    assert_eq!((t.stage.is_playing(), t.stage.now().song), (true, start(3)));
    t.stage.pause();

    // Unless something keeps it going there.
    t.stage.moves_the_play_marker(start(30));
    let clip = in_the_grid(&mut t);
    let both = vec![Act::Play { from: None }, Act::Launch { clip }];
    t.cue(both);
    t.stage.play_to(13 * SAMPLES);
    assert_eq!(
        (t.stage.is_playing(), t.stage.now().song),
        (true, start(32))
    );
}

/// What the list says of one that waits: the bar it lands at, and the one the song ends at before it does.
#[track_caller]
fn said(stage: &Stage, number: u64) -> (Option<i64>, Option<i64>) {
    let all = stage.waiting();
    let one = all.iter().find(|one| one.number == number).unwrap();
    let bar = |at: Ticks| at.0 / BAR + 1;
    (one.lands.map(|at| bar(at.song)), one.ends_first.map(bar))
}

/// An agent's edit that waits for this bar and leaves the song's end alone.
fn waits_for(t: &mut Tried, bar: i64) -> u64 {
    let level = t.stage.song().records();
    let level = level.own_node(t.tracks[1], Part::Level).unwrap();
    let step = Step::set(level, "set.level", -(bar as f64));
    let asked = t.stage.edit(vec![step], agent(When::AtBar(bar)));
    asked.unwrap().unwrap().number
}

fn next_bars(stage: &Stage) -> Vec<i64> {
    stage.next_bars(8).iter().map(|one| one.bar).collect()
}

#[test]
fn what_waits_past_the_end_says_so_until_the_song_gets_there() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let on_it = waits_for(&mut t, END + 1);
    let late = waits_for(&mut t, 12);
    // What's due right at the end still lands.
    assert_eq!(said(&t.stage, on_it), (Some(9), None));
    assert_eq!(said(&t.stage, late), (None, Some(9)));
    // The end moves on, and back.
    t.edits(sets_the_end(20));
    assert_eq!(said(&t.stage, late), (Some(12), None));
    t.edits(sets_the_end(11));
    assert_eq!(said(&t.stage, late), (None, Some(11)));
    // Bars that go round before the end keep the song from it, and from the edit.
    t.cue(vec![bars(1, 2)]);
    assert_eq!(said(&t.stage, late), (None, None));
    t.cue(vec![Act::Loop(Loops::Off)]);
    assert_eq!(said(&t.stage, late), (None, Some(11)));
    // It has kept its moment all along.
    t.edits(sets_the_end(20));
    let landed = t.stage.play_to(13 * SAMPLES);
    let landed: Vec<u64> = landed.into_iter().flat_map(|one| one.edits).collect();
    assert_eq!(landed, [on_it, late]);
}

#[test]
fn a_clip_or_a_launch_that_waits_before_the_end_is_counted() {
    // A clip that lands before the end, or right on it, and makes the song longer.
    for bar in [5, END + 1] {
        let mut t = tried(false);
        t.stage.play_to(100);
        let more = more_in(&mut t, 12);
        let more = t.stage.edit(more, agent(When::AtBar(bar))).unwrap();
        let [comes, late] = [13, 14].map(|bar| waits_for(&mut t, bar));
        assert_eq!(said(&t.stage, comes), (Some(13), None), "bar {bar}");
        assert_eq!(said(&t.stage, late), (None, Some(13)), "bar {bar}");
        t.stage.cancel(more.unwrap().number, by("p1")).unwrap();
        assert_eq!(said(&t.stage, comes), (None, Some(9)), "bar {bar}");
    }

    // An end that will be further forward.
    let mut t = tried(false);
    t.stage.play_to(100);
    let ends = vec![sets_the_end(7)];
    t.stage.edit(ends, agent(When::AtBar(3))).unwrap();
    let [comes, late] = [7, 8].map(|bar| waits_for(&mut t, bar));
    let ends = said(&t.stage, late);
    // Unless nobody can hear that edit, and it has landed already.
    assert_eq!(
        (said(&t.stage, comes), ends),
        ((Some(7), None), (None, Some(7)))
    );

    // A launch, and what follows it goes back to the song.
    let mut t = tried(false);
    let clip = in_the_grid(&mut t);
    t.stage.play_to(100);
    let mut cue = |act: Act, bar| {
        let asked = t.stage.cue("it", vec![act], agent(When::AtBar(bar)));
        asked.unwrap().number
    };
    cue(Act::Launch { clip }, 4);
    let back = cue(Act::Back { track: None }, 15);
    let late = waits_for(&mut t, 16);
    assert_eq!(said(&t.stage, back), (Some(15), None));
    assert_eq!(said(&t.stage, late), (None, Some(15)));
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 14.0, start(15));
}

/// A time that turns out wrong does less harm.
#[test]
fn while_a_recording_loads_that_comes_with_a_clip_nobody_is_sure() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let mut steps = more_in(&mut t, 9);
    let sample = t.stage.make_steps(|song| song.new_id(Kind::Sample));
    let fields = [
        ("name", "Rain".into()),
        ("file", "rain.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    steps.push(make(sample, &fields));
    t.stage.edit(steps, agent(When::AtBar(3))).unwrap();
    let late = waits_for(&mut t, 12);
    assert_eq!(said(&t.stage, late), (Some(12), None));
    // Also once its moment has come.
    t.stage.play_to(3 * SAMPLES);
    assert_eq!(said(&t.stage, late), (Some(12), None));
    t.stage.loaded(&["rain.wav"]);
    assert_eq!(said(&t.stage, late), (None, Some(10)));
}

/// As Play would go.
#[test]
fn while_nothing_plays_it_goes_by_the_marker() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let [comes, late] = [6, 12].map(|bar| waits_for(&mut t, bar));
    t.stage.pause();
    assert_eq!(said(&t.stage, comes), (Some(6), None));
    assert_eq!(said(&t.stage, late), (None, Some(9)));
    t.stage.moves_the_play_marker(start(7));
    assert_eq!(said(&t.stage, late), (None, Some(9)));
    assert_eq!(next_bars(&t.stage), [7, 8]);
    t.edits(sets_the_end(20));
    assert_eq!(said(&t.stage, late), (Some(12), None));
    // It has stopped at its end, and Play would begin before that.
    let mut t = tried(false);
    t.stage.play_to(100);
    let late = waits_for(&mut t, 12);
    t.stage.play_to(20 * SAMPLES);
    has_ended(&t.stage, 8.0, start(9));
    assert_eq!(said(&t.stage, late), (None, Some(9)));
}

#[test]
fn the_next_bars_stop_at_the_end() {
    let mut t = tried(false);
    t.stage.play_to(4 * SAMPLES + 100);
    let next = t.stage.next_bars(8);
    let told: Vec<_> = next.iter().map(|one| (one.bar, one.running)).collect();
    assert_eq!(told, [6, 7, 8].map(|bar| (bar, start(bar))));
    t.edits(sets_the_end(10));
    assert_eq!(next_bars(&t.stage), [6, 7, 8, 9]);
    // A clip that waits, and one that nobody has launched yet.
    let more = more_in(&mut t, 11);
    t.edits(Step::Set {
        id: Id::SONG,
        field: "end".into(),
        to: None,
    });
    assert_eq!(next_bars(&t.stage), [6, 7, 8]);
    t.stage.edit(more, agent(When::AtBar(8))).unwrap();
    assert_eq!(next_bars(&t.stage), [6, 7, 8, 9, 10, 11]);
    let clip = in_the_grid(&mut t);
    let launch = vec![Act::Launch { clip }];
    t.stage.cue("it", launch, agent(When::AtBar(10))).unwrap();
    assert_eq!(next_bars(&t.stage), [6, 7, 8, 9, 10, 11, 12, 13]);
    // It's at the end right after its last bar begins.
    let mut t = tried(false);
    t.stage.play_to(7 * SAMPLES + 100);
    assert_eq!(next_bars(&t.stage), Vec::<i64>::new());
}

/// Some of all that can wait, before the end and after it. What the list and the next bars say of it is what then happens.
#[test]
fn what_is_foretold_is_what_happens() {
    let (mut late, mut moved, mut kept) = (0, 0, 0);
    for seed in 0..400 {
        let mut dice = Dice::new(seed);
        let mut t = tried(false);
        let clip = in_the_grid(&mut t);
        t.stage.play_to(dice.whole(0, 5 * SAMPLES));
        // Where the song goes is known too, but the list goes by where it is now.
        let mut goes = false;
        // Each is for a later bar than the one before, or an older one would have nothing left to do.
        let mut bar = 5;
        for _ in 0..dice.whole(2, 7) {
            bar += dice.whole(1, 4);
            let when = agent(When::AtBar(bar));
            let act = match dice.whole(0, 9) {
                0..=2 => {
                    waits_for(&mut t, bar);
                    continue;
                }
                3 | 4 => {
                    let more = more_in(&mut t, dice.whole(9, 24));
                    t.stage.edit(more, when).unwrap();
                    continue;
                }
                5 => {
                    let mut steps = more_in(&mut t, 30);
                    steps.retain(|step| matches!(step, Step::Set { .. }));
                    steps.push(sets_the_end(dice.whole(6, 20)));
                    t.stage.edit(steps, when).unwrap();
                    continue;
                }
                6 | 7 => Act::Launch { clip },
                8 => Act::Back { track: None },
                _ if dice.one_in(2) => bars(dice.whole(2, 9), dice.whole(9, 12)),
                _ => Act::Play {
                    from: Some(start(dice.whole(1, 12))),
                },
            };
            goes |= matches!(act, Act::Loop(_) | Act::Play { .. });
            // Two loops for one moment are refused.
            let _ = t.stage.cue("it", vec![act], when);
        }
        let waiting = t.stage.waiting();
        let mut ahead = t.stage.clone();
        for bar in t.stage.next_bars(8) {
            while ahead.now().running < bar.running {
                assert!(ahead.is_playing(), "seed {seed}: {bar:?}");
                ahead.play_to(ahead.played() + SAMPLES / 64);
            }
            let song = ahead.now().song;
            assert_eq!(song.0 / BAR + 1, bar.bar, "seed {seed}: {bar:?}");
        }
        let bars_told = t.stage.next_bars(300).len();

        let mut ahead = t.stage.clone();
        let landed = ahead.play_to(ahead.played() + 300 * SAMPLES);
        let landed: Vec<u64> = (landed.iter())
            .flat_map(|one| one.edits.iter().chain(&one.cues).copied())
            .collect();
        assert_eq!(bars_told < 300, !ahead.is_playing(), "seed {seed}");
        for one in &waiting {
            let has_landed = landed.contains(&one.number);
            if let Some(ends) = one.ends_first {
                assert!(!has_landed, "seed {seed}: {one:?}");
                assert_eq!((ahead.is_playing(), ahead.now().song), (false, ends));
                late += 1;
                moved += i32::from(ends != start(END + 1));
            } else if one.lands.is_some() && !goes {
                assert!(has_landed, "seed {seed}: {one:?}");
                kept += i32::from(one.lands.unwrap().song > start(END + 1));
            }
        }
    }
    // It has met them all.
    assert!(
        late > 100 && moved > 50 && kept > 50,
        "{late}, {moved}, {kept}"
    );
}
