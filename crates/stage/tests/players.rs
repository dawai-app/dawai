//! Players that run, in examples where the test says what each loop gives and when that comes. At 120 beats a minute in 4/4 a bar is
//! 3,840 ticks, two seconds and 96,000 samples.
use common::{all_nodes, by, finds, plain};
use players::{Gave, Note, Stopped};
use song::{Id, Kind, Song, Step, Value, Who};
use stage::{Act, Ask, Did, Ended, Landed, LoopPlays, PlayerIs, Ran, Stage, Told, When};
use time::{Next, Ticks};

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;
/// The clip goes round every bar, from the start of the song on, for so many.
const BARS: i64 = 8;

struct Tried {
    stage: Stage,
    track: Id,
    clip: Id,
    players: [Id; 2],
}

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

/// A clip with a kick on its first beat, and two players on it that aren't started.
fn tried() -> Tried {
    let mut song = Song::new(all_nodes());
    let (track, mut steps) = song.new_track("Drums", 1, 1.0);
    let clip = song.new_id(Kind::Clip);
    let kick = song.new_id(Kind::Note);
    let players = [0, 1].map(|_| song.new_id(Kind::Player));
    let of_clip = [
        ("in", track.into()),
        ("name", "Beat".into()),
        ("loop", time(BAR)),
        ("from", time(0)),
        ("at", time(0)),
        ("for", time(BARS * BAR)),
    ];
    let of_note = [
        ("in", clip.into()),
        ("at", time(0)),
        ("pitch", 36i64.into()),
        ("len", time(240)),
        ("vel", 100i64.into()),
    ];
    let code = |player| format!("function loop() {{ return [] }} // {player}");
    steps.extend([
        Step::make(clip, of_clip),
        Step::make(kick, of_note),
        a_player(players[0], clip, &code(1)),
        a_player(players[1], clip, &code(2)),
        // So that it plays on after the clip.
        Step::set(Id::SONG, "end", time(100 * BAR)),
    ]);
    song.edit(steps, by("person")).unwrap();
    Tried {
        stage: Stage::new(song, 48_000.0),
        track,
        clip,
        players,
    }
}

fn a_player(id: Id, on: Id, code: &str) -> Step {
    let name = ("name", "Hats".into());
    let more = [
        ("code", code.into()),
        ("seed", 7i64.into()),
        ("by", "Agent".into()),
    ];
    Step::make(id, [name, ("on", on.into())].into_iter().chain(more))
}

fn note(at: f64, length: f64, pitch: f64) -> Note {
    Note {
        at,
        pitch,
        length,
        velocity: 90.0,
    }
}

fn gives(notes: &[Note]) -> Result<Gave, Stopped> {
    Ok(Gave {
        notes: Some(notes.to_vec()),
        ..Gave::default()
    })
}

fn error() -> Result<Gave, Stopped> {
    Err(Stopped::Failed {
        message: "x is not defined".into(),
        line: Some(3),
    })
}

fn out_of_time() -> Result<Gave, Stopped> {
    Err(Stopped::OutOfTime {
        message: "It used 50 ms.".into(),
        line: None,
    })
}

/// What was asked for: its number for the stage, the loop, and the bar that begins in.
type Asked = (u64, u64, i64);

impl Tried {
    fn cue(&mut self, act: Act, when: When) -> Option<Landed> {
        let ask = Ask::agent(by("agent")).at(when);
        self.stage.cue("it", vec![act], ask).unwrap().landed
    }

    fn starts(&mut self, which: usize, when: When) {
        let player = self.players[which];
        self.cue(Act::StartPlayer { player }, when);
    }

    fn asked(&mut self) -> Vec<Asked> {
        let asks = self.stage.loops_to_run();
        asks.iter().map(|(id, ask)| (*id, ask.n, ask.bar)).collect()
    }

    /// Plays on up to this sample as dawai does, a little at a time. Whatever is asked for is answered with this at once.
    fn plays_on(&mut self, sample: i64, answer: impl Fn(u64) -> Option<Result<Gave, Stopped>>) {
        while self.stage.played() < sample {
            assert!(self.stage.is_playing(), "the song has stopped");
            self.answers(&answer);
            let next = self.stage.played() + 480;
            while self.stage.play_to_next(next.min(sample)).is_some() {
                self.answers(&answer);
            }
        }
        self.answers(&answer);
    }

    fn answers(&mut self, answer: &impl Fn(u64) -> Option<Result<Gave, Stopped>>) {
        loop {
            let asked = self.asked();
            if asked.is_empty() {
                return;
            }
            for (id, n, _) in asked {
                if let Some(went) = answer(n) {
                    self.stage.loop_came(id, went, &finds);
                }
            }
        }
    }

    fn is(&self, which: usize) -> PlayerIs {
        self.stage.player(self.players[which])
    }

    /// Which loop plays, and whether that's the player's.
    fn in_loop(&self, which: usize) -> Option<(u64, bool)> {
        match self.is(which) {
            PlayerIs::Running { in_loop, .. } => {
                in_loop.map(|one| (one.n, matches!(one.plays, LoopPlays::Given(_))))
            }
            other => panic!("it's {other:?}"),
        }
    }

    /// What the translator is told for the track: from where on it isn't over, and each note's place and length.
    fn sounds(&self) -> (i64, Option<Vec<(i64, i64)>>) {
        let performed = self.stage.performed(Ticks(0));
        let by = &performed.players[&self.track];
        let notes = by.given.first().map(|given| {
            assert_eq!(given.clip, Some(self.clip));
            given.notes.iter().map(|n| (n.at.0, n.long.0)).collect()
        });
        (by.over.0, notes)
    }

    fn told(&mut self) -> Vec<Told> {
        let news = self.stage.take_news().into_iter();
        let is_moved = |told: &Told| matches!(told, Told::Moved { .. });
        news.map(|news| news.what)
            .filter(|told| !is_moved(told))
            .collect()
    }
}

fn hat(_: u64) -> Option<Result<Gave, Stopped>> {
    Some(gives(&[note(1.0, 0.5, 42.0)]))
}

#[test]
fn its_loops_play_in_place_of_the_clip_until_its_stopped() {
    let mut t = tried();
    t.stage.play();
    t.stage.play_to(480);
    t.starts(0, When::Bar);
    let bars = std::cell::RefCell::new(vec![]);
    t.plays_on(SAMPLES / 2, hat);
    assert_eq!(t.is(0), PlayerIs::NotStarted, "it waits for the bar");
    t.plays_on(SAMPLES, hat);
    let answer = |n| {
        bars.borrow_mut().push(n);
        hat(n)
    };
    t.plays_on(2 * SAMPLES + 10, answer);
    assert_eq!(t.in_loop(0), Some((2, true)));
    // Every loop is asked for once, and has the track to itself from its own first tick on.
    assert_eq!(*bars.borrow(), [2]);
    assert_eq!(t.sounds(), (2 * BAR, Some(vec![(960, 480)])));
    assert_eq!(t.told(), []);
    let player = t.players[0];
    let landed = t.cue(Act::EndPlayer { player }, When::Now).unwrap();
    // What it has sounding is let go.
    assert_eq!(
        (landed.afresh, landed.loops),
        (vec![t.track], vec![t.track])
    );
    assert_eq!(t.sounds().1, None);
    let ended = t.is(0);
    assert!(
        matches!(&ended, PlayerIs::Ended { how: Ended::By(who), .. } if *who == by("agent").who),
        "{ended:?}"
    );
    // Nothing of this is in the song.
    assert_eq!(plain(t.stage.song().records()), plain(t.stage.sound()));
}

#[test]
fn it_says_which_bar_each_loop_begins_in_also_when_the_song_goes_back() {
    let mut t = tried();
    t.stage.play();
    let bars = stage::Loops::These {
        from: Ticks(BAR),
        to: Ticks(3 * BAR),
    };
    t.stage.jump(Ticks(BAR));
    t.cue(Act::Loop(bars), When::Now);
    t.starts(0, When::Now);
    let mut all = vec![];
    while t.stage.played() < 4 * SAMPLES {
        assert!(t.stage.is_playing(), "the song has stopped");
        for (id, n, bar) in t.asked() {
            all.push((n, bar));
            t.stage.loop_came(id, hat(n).unwrap(), &finds);
        }
        let next = t.stage.played() + 480;
        while t.stage.play_to_next(next).is_some() {}
    }
    all.truncate(5);
    assert_eq!(all, [(1, 2), (2, 3), (3, 2), (4, 3), (5, 2)]);
}

#[test]
fn its_first_run_decides_whether_it_starts_and_what_ran_goes_on() {
    let mut t = tried();
    let players = t.players;
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(1_000, hat);
    assert_eq!(t.in_loop(0), Some((1, true)));
    // The other one fails.
    t.starts(1, When::Now);
    let first = t.asked()[0].0;
    assert!(matches!(t.is(1), PlayerIs::Starting { .. }));
    assert_eq!(t.in_loop(0), Some((1, true)), "it isn't decided yet");
    t.stage.loop_came(first, error(), &finds);
    assert_eq!(t.in_loop(0), Some((1, true)));
    let told = t.told();
    let [
        Told::PlayerDidntStart {
            player,
            why,
            goes_on,
        },
    ] = &told[..]
    else {
        panic!("{told:?}");
    };
    assert_eq!((*player, *goes_on), (players[1], Some(players[0])));
    assert!(why.contains("x is not defined"), "{why}");
    assert!(
        matches!(
            t.is(1),
            PlayerIs::Ended {
                how: Ended::DidntStart { busy: false, .. },
                ..
            }
        ),
        "{:?}",
        t.is(1)
    );
    // And now it works.
    t.starts(1, When::Now);
    t.plays_on(2_000, hat);
    assert_eq!(t.in_loop(1), Some((1, true)));
    let PlayerIs::Ended { how, .. } = t.is(0) else {
        panic!("both run");
    };
    assert_eq!(how, Ended::TookOver(players[1]));
    // Starting it again begins with its first loop again.
    t.plays_on(2 * SAMPLES, hat);
    assert_eq!(t.in_loop(1), Some((2, true)));
    t.starts(1, When::Now);
    t.plays_on(2 * SAMPLES + 100, hat);
    assert_eq!(t.in_loop(1).unwrap().0, 1);
    assert_eq!(t.told(), []);
}

#[test]
fn one_whose_first_run_is_out_of_time_or_late_didnt_start_because_its_busy() {
    let late = Err(Stopped::Late("Its helper was killed.".into()));
    for went in [out_of_time(), late] {
        let mut t = tried();
        t.stage.play();
        t.starts(0, When::Now);
        let first = t.asked()[0].0;
        t.stage.loop_came(first, went, &finds);
        let is = t.is(0);
        assert!(
            matches!(
                is,
                PlayerIs::Ended {
                    how: Ended::DidntStart { busy: true, .. },
                    ..
                }
            ),
            "{is:?}"
        );
    }
}

#[test]
fn a_start_waits_for_play_and_a_stop_doesnt() {
    let mut t = tried();
    t.starts(0, When::Now);
    assert!(matches!(t.is(0), PlayerIs::Starting { .. }));
    // It's run ahead, so that it's there from the first sample.
    let asked = t.asked();
    assert_eq!(asked.len(), 1);
    t.stage.loop_came(asked[0].0, hat(1).unwrap(), &finds);
    t.stage.play();
    t.stage.land_whats_due_here();
    assert_eq!(t.in_loop(0), Some((1, true)));
    assert_eq!(t.sounds().1, Some(vec![(960, 480)]));
    t.stage.pause();
    let player = t.players[0];
    t.cue(Act::EndPlayer { player }, When::Now);
    assert!(matches!(t.is(0), PlayerIs::Ended { .. }));
}

#[test]
fn three_loops_in_a_row_that_run_out_of_time_stop_it_and_one_doesnt() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    let once = |n| match n {
        2 | 4 | 5 | 6 => Some(out_of_time()),
        _ => hat(n),
    };
    t.plays_on(SAMPLES + 100, once);
    assert_eq!(t.in_loop(0), Some((2, false)));
    assert_eq!(t.sounds().1, None, "what's written plays");
    t.plays_on(2 * SAMPLES + 100, once);
    assert_eq!(t.in_loop(0), Some((3, true)));
    t.plays_on(4 * SAMPLES + 100, once);
    assert_eq!((t.in_loop(0), t.told()), (Some((5, false)), vec![]));
    t.plays_on(5 * SAMPLES + 100, once);
    let how = Ended::OutOfTime;
    assert!(matches!(
        t.is(0),
        PlayerIs::Ended {
            how: Ended::OutOfTime,
            ..
        }
    ));
    let player = t.players[0];
    assert_eq!(t.told(), [Told::PlayerEnded { player, how }]);
}

#[test]
fn three_that_never_came_stop_it_too() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    let only_first = |n| hat(n).filter(|_| n == 1);
    t.plays_on(2 * SAMPLES + 100, only_first);
    assert_eq!(t.in_loop(0), Some((3, false)));
    t.plays_on(3 * SAMPLES + 100, only_first);
    assert!(matches!(
        t.is(0),
        PlayerIs::Ended {
            how: Ended::Late,
            ..
        }
    ));
}

/// Another track, with a clip of a bar that plays for so many bars, and a player on it.
fn another(t: &mut Tried, name: &str, bars: i64) -> Id {
    let (player, steps) = t.stage.make_steps(|song| {
        let (track, mut steps) = song.new_track(name, 2, 1.0);
        let (clip, player) = (song.new_id(Kind::Clip), song.new_id(Kind::Player));
        let of_clip = [
            ("in", track.into()),
            ("name", name.into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(bars * BAR)),
        ];
        steps.push(Step::make(clip, of_clip));
        steps.push(a_player(player, clip, "function loop() { return [] }"));
        (player, steps)
    });
    t.stage.edit(steps, Ask::person(by("person"))).unwrap();
    player
}

/// Players run one at a time, as here. On a busy computer a stuck one is only stopped after longer than a loop is asked for ahead.
#[test]
fn a_stuck_one_is_stopped_and_those_that_wait_for_it_go_on() {
    const STUCK: i64 = 36_000; // 0.75 s
    let mut t = tried();
    let good = ["Hats", "Pads"].map(|name| another(&mut t, name, 20));
    t.stage.play();
    t.starts(0, When::Now);
    for player in good {
        t.cue(Act::StartPlayer { player }, When::Now);
    }
    let (mut line, mut running) = (std::collections::VecDeque::new(), None);
    let mut waited = false;
    while t.stage.played() < 11 * SAMPLES + SAMPLES / 2 {
        assert!(t.stage.is_playing(), "the song has stopped");
        for (id, ask) in t.stage.loops_to_run() {
            let is_stuck = ask.code.ends_with("// 1") && ask.n > 2;
            line.push_back((id, is_stuck));
        }
        for id in t.stage.loops_let_go() {
            let before = line.len();
            line.retain(|one| one.0 != id);
            if line.len() < before {
                t.stage.loop_came(id, Err(Stopped::LetGo), &finds);
            }
        }
        let now = t.stage.played();
        if let Some((id, is_stuck, _)) = running.take_if(|(_, _, until)| *until <= now) {
            let went = if is_stuck {
                out_of_time()
            } else {
                hat(1).unwrap()
            };
            t.stage.loop_came(id, went, &finds);
        }
        if running.is_none()
            && let Some((id, is_stuck)) = line.pop_front()
        {
            running = Some((id, is_stuck, now + if is_stuck { STUCK } else { 240 }));
        }
        waited |= good.iter().any(|player| {
            let is = t.stage.player(*player);
            matches!(is, PlayerIs::Running { in_loop: Some(one), .. } if one.plays == LoopPlays::WrittenBehind)
        });
        t.stage.play_to(now + 480);
    }
    let PlayerIs::Ended { how, at } = t.is(0) else {
        panic!("{:?}", t.is(0))
    };
    assert!(matches!(how, Ended::Late | Ended::OutOfTime), "{how:?}");
    // Its third, fourth and fifth loop.
    assert!(at.song.0 < 5 * BAR, "{at:?}");
    assert!(waited, "nobody waited for it, so this shows nothing");
    for player in good {
        let is = t.stage.player(player);
        let PlayerIs::Running {
            in_loop: Some(one), ..
        } = &is
        else {
            panic!("{is:?}")
        };
        assert!(
            one.n > 10 && matches!(one.plays, LoopPlays::Given(_)),
            "{one:?}"
        );
    }
    let told = t.told();
    assert!(
        matches!(&told[..], [Told::PlayerEnded { player, .. }] if *player == t.players[0]),
        "{told:?}"
    );
}

#[test]
fn an_error_stops_it_at_once_but_one_in_new_code_only_where_thats_heard() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(SAMPLES / 4, hat);
    // It lands on the bar, and its loop is asked for before that.
    let steps = vec![Step::set(t.players[0], "code", "x")];
    t.stage.edit(steps, Ask::agent(by("agent"))).unwrap();
    let breaks = |n| if n == 1 { hat(n) } else { Some(error()) };
    t.plays_on(SAMPLES - 100, breaks);
    assert_eq!(t.in_loop(0), Some((1, true)));
    t.plays_on(SAMPLES + 100, breaks);
    let PlayerIs::Ended { how, at } = t.is(0) else {
        panic!("it goes on");
    };
    assert!(matches!(how, Ended::Failed { n: 2, .. }), "{how:?}");
    assert_eq!(at.song, Ticks(BAR));
    assert_eq!(t.sounds().1, None);

    // Of code that's heard already nobody has to wait for more.
    t.starts(1, When::Now);
    t.plays_on(2 * SAMPLES - 100, breaks);
    assert!(matches!(
        t.is(1),
        PlayerIs::Ended {
            how: Ended::Failed { n: 2, .. },
            ..
        }
    ));
}

/// The jumps come quicker than any answer, so nothing of these loops can count as late.
#[test]
fn quick_jumps_by_hand_dont_stop_it_and_a_held_chord_is_heard_after_them() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    let chord = |_| Some(gives(&[note(0.0, 4.0, 60.0)]));
    t.plays_on(SAMPLES / 4, chord);
    // Only the loop from before these jumps is the player's.
    let jumped = t.stage.now().running.0;
    for bar in [4, 1, 5, 2] {
        // A beat into the bar, so the kick on the first isn't hit.
        t.stage.jump(Ticks(bar * BAR + 960));
        assert_eq!(t.in_loop(0).unwrap().1, false, "{bar}");
        t.asked();
        t.stage.play_to(t.stage.played() + 2_000);
    }
    t.stage.jump(Ticks(3 * BAR + 960));
    let id = t.asked().last().unwrap().0;
    let played = t.stage.played();
    t.stage.play_to(played + 2_000);
    let landed = t.stage.loop_came(id, chord(0).unwrap(), &finds).unwrap();
    // Nothing has begun since, so what it holds there plays the rest.
    assert_eq!(landed.afresh, [t.track]);
    assert_eq!(t.sounds(), (jumped, Some(vec![(0, BAR)])));
    assert_eq!(t.told(), []);
}

#[test]
fn a_loop_that_comes_after_something_has_begun_only_adds_what_is_still_to_come() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    let four = [0.0, 1.0, 2.0, 3.0].map(|at| note(at, 0.5, 36.0));
    let answer = |_| Some(gives(&four));
    t.plays_on(SAMPLES / 4, answer);
    // Right before the bar, so its kick has begun by the time the answer is there.
    t.stage.jump(Ticks(4 * BAR));
    let id = t.asked()[0].0;
    t.stage.play_to(t.stage.played() + SAMPLES / 4 + 1_000);
    let landed = t.stage.loop_came(id, gives(&four), &finds).unwrap();
    assert_eq!((landed.afresh, landed.loops), (vec![], vec![t.track]));
    // The written kick to its end, and the player's from here on.
    let notes = vec![(0, 240), (1_920, 480), (2_880, 480)];
    assert_eq!(t.sounds().1, Some(notes));
}

/// What was played ahead and nobody heard is taken off the clock again.
#[test]
fn a_loop_nobody_heard_keeps_its_number() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(SAMPLES - 480, hat);
    let before = t.sounds();
    t.plays_on(SAMPLES + 480, hat);
    assert_eq!(t.in_loop(0), Some((2, true)));
    t.stage.pause();
    let (tick, running) = (Ticks(BAR - 10), Ticks(BAR - 10));
    t.stage.was_heard_to(time::Next { tick, running });
    assert_eq!((t.in_loop(0), t.sounds()), (Some((1, true)), before));
    // It's ready, though it can't be asked for in time any more.
    t.stage.play();
    t.plays_on(t.stage.played() + 1_000, |n| hat(n).filter(|_| n != 2));
    assert_eq!(t.in_loop(0), Some((2, true)));
}

#[test]
fn taking_it_out_stops_it_and_undoing_that_doesnt_start_it() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(1_000, hat);
    let person = || Ask::person(by("person"));
    let gone = vec![Step::Remove(t.players[0])];
    let asked = t.stage.edit(gone, person()).unwrap().unwrap();
    assert_eq!(asked.landed.unwrap().afresh, [t.track]);
    assert_eq!(t.sounds().1, None);
    t.stage.undo(asked.number, person()).unwrap();
    assert_eq!(t.is(0), PlayerIs::NotStarted);
}

#[test]
fn a_launched_clips_player_goes_on_through_a_jump() {
    let mut t = tried();
    t.stage.play();
    let clip = t.clip;
    t.cue(Act::Launch { clip }, When::Now);
    t.starts(0, When::Now);
    t.plays_on(SAMPLES / 2, hat);
    let before = t.sounds();
    t.stage.jump(Ticks(5 * BAR + 100));
    assert_eq!((t.in_loop(0), t.sounds()), (Some((1, true)), before));
    // It goes by the running clock.
    t.plays_on(SAMPLES + 100, hat);
    assert_eq!(t.in_loop(0), Some((2, true)));
    assert_eq!(t.sounds().0, BAR);
}

/// Each loop in the log's record: its number, from where to where it was heard, and whether the notes were the player's.
fn record(t: &Tried) -> Vec<(u64, i64, Option<i64>, bool)> {
    let loops = t.stage.loops_played();
    let each = loops.map(|one| {
        assert_eq!((one.track, one.clip), (t.track, Some(t.clip)));
        let until = one.until.map(|until| until.0);
        (one.n, one.from.0, until, one.notes.is_some())
    });
    each.collect()
}

/// What the log says of players, the oldest first, with whether somebody did it.
fn in_the_log(t: &Tried) -> Vec<(bool, Ran, Ran)> {
    let mut all = vec![];
    for entry in t.stage.log_since(0) {
        for did in entry.noted.iter().flat_map(|noted| &noted.did) {
            if let Did::Player { was, now, .. } = did {
                all.push((entry.by().is_some(), was.clone(), now.clone()));
            }
        }
    }
    all
}

#[test]
fn the_log_has_each_loop_it_gave_and_who_started_and_stopped_it() {
    let mut t = tried();
    t.stage.play();
    t.stage.play_to(480);
    t.starts(0, When::Bar);
    // The third loop isn't there in time.
    let answer = |n| match n {
        3 => Some(out_of_time()),
        n => hat(n),
    };
    t.plays_on(4 * SAMPLES + SAMPLES / 2, answer);
    let player = t.players[0];
    t.cue(Act::EndPlayer { player }, When::Now);
    let half = 4 * BAR + BAR / 2;
    let says = [
        (1, BAR, Some(2 * BAR), true),
        (2, 2 * BAR, Some(3 * BAR), true),
        (3, 3 * BAR, Some(4 * BAR), false),
        (4, 4 * BAR, Some(half), true),
    ];
    assert_eq!(record(&t), says);
    let one = t.stage.loops_played().nth(1).unwrap();
    let notes = one.notes.as_ref().unwrap();
    assert_eq!((notes.len(), notes[0].at.0, notes[0].key), (1, 960, 42));
    assert_eq!((one.begins.0, one.over.0), (2 * BAR, 2 * BAR));
    let log = in_the_log(&t);
    let Ran::Yes { cue, .. } = log[0].2 else {
        panic!("{log:?}")
    };
    let runs = |is_late| Ran::Yes {
        by: by("agent").who,
        cue,
        is_late,
    };
    let stopped = Ran::Ended(Ended::By(by("agent").who));
    let should = [
        (false, Ran::No, runs(false)),
        (false, runs(false), runs(true)),
        (false, runs(true), runs(false)),
        (true, runs(false), stopped.clone()),
    ];
    assert_eq!(log, should);
    // And walking back finds it as it was.
    let then = t.stage.then();
    assert_eq!(then.players[&player], stopped);
    let then = then.back_to(&t.stage, Ticks(3 * BAR + 10)).unwrap();
    assert_eq!(then.players[&player], runs(true));
    let then = then.back_to(&t.stage, Ticks(BAR - 10)).unwrap();
    assert!(then.players.is_empty());
}

/// Somebody can put one that runs on a clip where another does.
#[test]
fn of_two_that_come_together_on_a_clip_the_one_started_last_goes_on() {
    for first in [0, 1] {
        let mut t = tried();
        let second = 1 - first;
        let (row, other) = t
            .stage
            .make_steps(|song| (song.new_id(Kind::Row), song.new_id(Kind::Clip)));
        let of_clip = [
            ("in", t.track.into()),
            ("name", "Elsewhere".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("row", row.into()),
        ];
        let steps = vec![
            Step::make(row, [("name", Value::from("Row")), ("order", 1.0.into())]),
            Step::make(other, of_clip),
            Step::set(t.players[1], "on", other),
        ];
        let now = || Ask::person(by("person")).at(When::Now);
        t.stage.edit(steps, now()).unwrap();
        t.stage.play();
        t.starts(first, When::Now);
        t.plays_on(1_000, hat);
        t.starts(second, When::Now);
        t.plays_on(2_000, hat);
        let back = vec![Step::set(t.players[1], "on", t.clip)];
        t.stage.edit(back, now()).unwrap();
        t.plays_on(3_000, hat);
        let PlayerIs::Ended { how, .. } = t.is(first) else {
            panic!("both run");
        };
        assert_eq!(how, Ended::TookOver(t.players[second]));
        assert_eq!(t.in_loop(second), Some((1, true)));
    }
}

#[test]
fn on_a_tiny_loop_whats_written_plays_and_nothing_is_asked_for() {
    for (long, is_asked) in [(59, false), (60, true)] {
        let mut t = tried();
        let steps = vec![Step::set(t.clip, "loop", time(long))];
        let ask = Ask::person(by("person")).at(When::Now);
        t.stage.edit(steps, ask).unwrap();
        t.stage.play();
        t.starts(0, When::Now);
        // Its first run still decides whether it starts.
        assert_eq!(t.asked()[0].1, 1);
        t.stage.loop_came(1, hat(1).unwrap(), &finds);
        t.stage.play_to(1_000);
        assert_eq!(!t.asked().is_empty(), is_asked, "{long}");
        let is = t.is(0);
        let PlayerIs::Running { too_short, .. } = is else {
            panic!("{is:?}")
        };
        assert_eq!(too_short, !is_asked, "{long}");
    }
}

/// Its second loop begins a third of a second after it's started, so that couldn't be asked for half a second ahead.
#[test]
fn a_loop_that_couldnt_be_asked_for_in_time_is_still_waited_for() {
    let mut t = tried();
    t.stage.play();
    t.stage.play_to(SAMPLES - 16_000);
    t.starts(0, When::Now);
    let first = t.asked();
    assert_eq!(first[0].1, 1);
    t.stage.loop_came(first[0].0, hat(1).unwrap(), &finds);
    let mut asked = first.into_iter().chain(t.asked());
    let (second, ..) = asked.find(|(_, n, _)| *n == 2).unwrap();
    t.stage.play_to(SAMPLES + 1_000);
    assert_eq!(t.in_loop(0), Some((2, false)));
    t.stage.loop_came(second, hat(2).unwrap(), &finds);
    assert_eq!(t.in_loop(0), Some((2, true)));
}

/// The first run of a start that waits is asked for before that start lands.
#[test]
fn one_that_runs_goes_on_if_starting_it_again_goes_wrong() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(SAMPLES + 480, hat);
    assert_eq!(t.in_loop(0), Some((2, true)));
    t.starts(0, When::Bar);
    // Its new loops all fail, and those are its first and second.
    let fails = |n| match n {
        1 | 2 => Some(error()),
        n => hat(n),
    };
    t.plays_on(2 * SAMPLES - 480, fails);
    assert_eq!(t.in_loop(0), Some((2, true)));
    t.plays_on(2 * SAMPLES + 480, fails);
    assert_eq!(t.in_loop(0), Some((3, true)));
    let told = t.told();
    assert!(
        matches!(&told[..], [Told::PlayerDidntStart { .. }]),
        "{told:?}"
    );
}

/// Its second loop begins too soon after the start to be asked for in time, so the track waits for it.
#[test]
fn a_loop_its_track_waits_for_stops_it_if_that_fails_also_if_its_to_start_again() {
    let mut t = tried();
    t.stage.play();
    t.stage.play_to(SAMPLES - 16_000);
    t.starts(0, When::Now);
    let first = t.asked();
    t.stage.loop_came(first[0].0, hat(1).unwrap(), &finds);
    let mut asked = first.into_iter().chain(t.asked());
    let (second, ..) = asked.find(|(_, n, _)| *n == 2).unwrap();
    t.stage.play_to(SAMPLES + 1_000);
    assert_eq!(t.in_loop(0), Some((2, false)));
    t.starts(0, When::Bar);
    t.stage.loop_came(second, error(), &finds);
    let is = t.is(0);
    assert!(
        matches!(
            is,
            PlayerIs::Ended {
                how: Ended::Failed { n: 2, .. },
                ..
            }
        ),
        "{is:?}"
    );
}

/// Beside a loop of a million beats this one comes round a million times.
#[test]
fn of_a_very_long_loop_its_given_what_the_tracks_play_in_the_first_256_beats() {
    let mut t = tried();
    let (track, mut steps) = t.stage.make_steps(|song| song.new_track("Hats", 1, 2.0));
    let (clip, hat) = t
        .stage
        .make_steps(|song| (song.new_id(Kind::Clip), song.new_id(Kind::Note)));
    let player = t.players[0];
    let of_clip = [
        ("in", track.into()),
        ("name", "Hats".into()),
        ("loop", time(960)),
        ("from", time(0)),
        ("at", time(0)),
        ("for", time(1_000_000 * 960)),
    ];
    let of_note = [
        ("in", clip.into()),
        ("at", time(0)),
        ("pitch", 42i64.into()),
        ("len", time(240)),
        ("vel", 100i64.into()),
    ];
    steps.extend([
        Step::make(clip, of_clip),
        Step::make(hat, of_note),
        Step::set(t.clip, "loop", time(1_000_000 * 960)),
    ]);
    let ask = Ask::person(by("person")).at(When::Now);
    t.stage.edit(steps, ask).unwrap();
    t.stage.play();
    t.cue(Act::StartPlayer { player }, When::Now);
    let asks = t.stage.loops_to_run();
    let (_, given) = &asks[0].1.tracks[1];
    assert_eq!((given.len(), given[255].at), (256, 255.0));
}

/// Loops with the same beginning share what the tracks play, and an edit can land after one of them began and before the other is
/// come across.
#[test]
fn a_loop_come_across_after_an_edit_landed_is_given_what_the_tracks_play_then() {
    let mut t = tried();
    let kick = t.stage.sound().of(Kind::Note).next().unwrap().0;
    // Its loops begin an eighth before each bar.
    let ask = Ask::person(by("person")).at(When::Now);
    let steps = vec![Step::set(t.clip, "from", time(480))];
    t.stage.edit(steps, ask).unwrap();
    t.stage.play();
    t.starts(0, When::Now);
    let first = t.asked();
    t.stage.loop_came(first[0].0, hat(1).unwrap(), &finds);
    // Nobody asks until the second loop, the edit and the other player are all less than half a second away.
    t.stage.play_to(SAMPLES * 4 / 5);
    let steps = vec![Step::set(kick, "pitch", 40i64)];
    let ask = Ask::agent(by("agent")).at(When::Beat);
    t.stage.edit(steps, ask).unwrap();
    t.starts(1, When::Beat);
    let asks = t.stage.loops_to_run();
    let given = |code: &str, n: u64| {
        let one = asks.iter().map(|(_, ask)| ask);
        let one = one.filter(|ask| ask.code.ends_with(code) && ask.n == n);
        let one = Vec::from_iter(one);
        assert_eq!(one.len(), 1, "{asks:?}");
        one[0].tracks[0].1[0].pitch
    };
    assert_eq!((given("// 1", 2), given("// 2", 1)), (36.0, 40.0));
}

#[test]
fn what_the_tracks_play_is_worked_out_once_for_ten_loops_that_begin_together() {
    let mut song = Song::new(all_nodes());
    let mut starts = vec![];
    for n in 0..10 {
        let (track, mut steps) = song.new_track("Drums", 1, f64::from(n));
        let (clip, player) = (song.new_id(Kind::Clip), song.new_id(Kind::Player));
        let of_clip = [
            ("in", track.into()),
            ("name", "Beat".into()),
            ("loop", time(960)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(BARS * BAR)),
        ];
        steps.push(Step::make(clip, of_clip));
        steps.push(a_player(player, clip, "function loop() { return [] }"));
        song.edit(steps, by("person")).unwrap();
        starts.push(Act::StartPlayer { player });
    }
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    let ask = Ask::agent(by("agent")).at(When::Now);
    stage.cue("all", starts, ask).unwrap();
    let asks = stage.loops_to_run();
    // Their first loops are asked for one by one, as each is started. The second ones are come across in one look.
    let second = asks.iter().filter(|(_, ask)| ask.n == 2);
    let mut worked_out: Vec<_> = second.map(|(_, ask)| ask.tracks.clone()).collect();
    assert_eq!(worked_out.len(), 10);
    worked_out.dedup_by(|one, other| std::sync::Arc::ptr_eq(one, other));
    assert_eq!(worked_out.len(), 1);
}

/// The stage is ahead of what's heard, so a pause right after the clip's end goes back into its last loop.
#[test]
fn its_last_loop_is_over_where_the_clip_ends_and_plays_again_if_a_pause_goes_back_into_it() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    let end = BARS * BAR;
    t.plays_on(BARS * SAMPLES - 480, hat);
    let last = t.in_loop(0);
    assert_eq!(last.map(|(_, given)| given), Some(true));
    let sounds = t.sounds();
    assert_eq!(sounds.0, end - BAR);
    t.plays_on(BARS * SAMPLES + 400, hat);
    assert_eq!((t.in_loop(0), t.sounds()), (None, (end, None)));
    t.stage.pause();
    t.stage.was_heard_to(Next {
        tick: Ticks(end - 7),
        running: Ticks(end - 7),
    });
    assert_eq!((t.in_loop(0), t.sounds()), (last, sounds));
    t.stage.play();
    t.plays_on(t.stage.played() + 960, hat);
    assert_eq!((t.in_loop(0), t.sounds()), (None, (end, None)));
}

/// Its track is silenced and given back within one time round of the clip. It's still the same loop then, late or not, and isn't
/// asked for again.
#[test]
fn a_loop_thats_taken_away_and_comes_back_in_the_same_round_keeps_its_number() {
    let mut t = tried();
    let track = t.track;
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on(SAMPLES + SAMPLES / 4, hat);
    let (n, _) = t.in_loop(0).unwrap();
    for (bar, is_late) in [(1, false), (2, true)] {
        let all = |of| hat(of).filter(|_| of != n + 1);
        let at = bar * SAMPLES + SAMPLES / 4;
        t.plays_on(at, all);
        let is = Some((n + bar as u64 - 1, !is_late));
        assert_eq!(t.in_loop(0), is);
        t.cue(Act::Silence { track }, When::Now);
        t.plays_on(at + SAMPLES / 4, all);
        assert_eq!(t.in_loop(0), None);
        t.cue(Act::Back { track: Some(track) }, When::Now);
        assert_eq!(t.in_loop(0), is);
        assert!(t.asked().iter().all(|(_, of, _)| *of != n + bar as u64 - 1));
    }
    t.plays_on(3 * SAMPLES + 480, hat);
    assert_eq!(t.in_loop(0), Some((n + 2, true)));
}

/// What's written goes on into the next clip, so nothing is over where a loop ends in which that played.
#[test]
fn nothing_is_over_where_a_loop_ends_with_whats_written() {
    let mut t = tried();
    t.stage.play();
    t.starts(0, When::Now);
    t.plays_on((BARS - 3) * SAMPLES + 480, hat);
    let (n, given) = t.in_loop(0).unwrap();
    assert!(given);
    // The last two never come.
    let answer = |of| hat(of).filter(|_| of <= n);
    t.plays_on(BARS * SAMPLES - 480, answer);
    assert_eq!(t.in_loop(0), Some((n + 2, false)));
    t.plays_on(BARS * SAMPLES + 480, answer);
    assert_eq!(t.in_loop(0), None);
    // The one before those was the player's.
    assert_eq!(t.sounds(), ((BARS - 2) * BAR, None));
}

/// What began and landed on which running ticks in six bars: the loops of a player, a clip of five beats that's launched on
/// another track, and an edit that waits for that to come round. `moves` is asked every 10 ms, and says the number of its own cue.
fn begins_and_lands(moves: impl Fn(&mut Stage, i64) -> Option<u64>) -> Vec<(String, i64)> {
    let mut t = tried();
    let ask = Ask::person(by("person"));
    let (bass, mut steps) = t.stage.make_steps(|song| song.new_track("Bass", 1, 2.0));
    let [clip, row] = [Kind::Clip, Kind::Row].map(|kind| t.stage.make_steps(|s| s.new_id(kind)));
    let of_clip = [
        ("in", bass.into()),
        ("name", "Riff".into()),
        ("loop", time(5 * 960)),
        ("from", time(0)),
        ("row", row.into()),
    ];
    let of_row = [("name", "One".into()), ("order", 1.0.into())];
    steps.extend([Step::make(row, of_row), Step::make(clip, of_clip)]);
    t.stage.edit(steps, ask).unwrap();
    t.starts(0, When::Now);
    t.stage.play();
    let mut all = vec![];
    let mut its_own = None;
    let mut lands = |landed: Landed, its_own: Option<u64>| {
        let edits = landed.edits.iter().map(|_| "an edit");
        let cues = landed.cues.iter().filter(|cue| Some(**cue) != its_own);
        let cues = cues.map(|_| "a cue");
        all.extend(
            edits
                .chain(cues)
                .map(|what| (what.to_string(), landed.at.running.0)),
        );
    };
    let mut asked = 0;
    for i in 0.. {
        let now = t.stage.now().running.0;
        if now >= 6 * BAR {
            break;
        }
        if asked == 0 && now >= 1_000 {
            t.cue(Act::Launch { clip }, When::Bar);
            asked = 1;
        }
        // It's in its first round then, whatever the tempo is.
        if asked == 1 && now >= BAR + 1_000 {
            let level = t
                .stage
                .song()
                .records()
                .own_node(Id::MAIN, song::Part::Level);
            let step = Step::set(level.unwrap(), "set.level", -3.0);
            let agent = Ask::agent(by("agent")).at(When::Loop);
            t.stage.edit(vec![step], agent).unwrap();
            asked = 2;
        }
        its_own = moves(&mut t.stage, i).or(its_own);
        t.answers(&hat);
        let next = t.stage.played() + 480;
        while let Some(landed) = t.stage.play_to_next(next) {
            lands(landed, its_own);
            t.answers(&hat);
        }
    }
    let loops = t.stage.loops_played().filter(|one| one.begins.0 < 5 * BAR);
    let loops: Vec<_> = loops
        .map(|one| {
            (
                format!("loop {} {}", one.n, one.notes.is_some()),
                one.begins.0,
            )
        })
        .collect();
    let performed = t.stage.performed(Ticks(0));
    let since = format!("{:?}", performed.tracks[&bass]);
    all.extend(loops);
    all.push((since, 0));
    all
}

#[test]
fn a_moved_tempo_changes_no_loop_of_a_player_or_a_launched_clip() {
    let still = begins_and_lands(|_, _| None);
    let who = Who::new("p1");
    let moved = begins_and_lands(|stage, i| {
        stage.turns_the_tempo(120.0 + 90.0 * (i as f64 / 40.0).sin(), &who);
        None
    });
    let slow = begins_and_lands(|stage, i| {
        if i == 30 {
            stage.ramps_the_tempo(40.0, stage::Long::Bars(3), &who);
        }
        None
    });
    // It begins on the beat after that, on which nothing else does.
    let by_a_cue = begins_and_lands(|stage, i| {
        let act = Act::RampTempo {
            to: 300.0,
            over: stage::Long::Bars(3),
        };
        let ask = Ask::agent(by("agent")).at(When::Beat);
        (i == 30).then(|| stage.cue("it", vec![act], ask).unwrap().number)
    });
    let has = |what: &str, at: i64| still.contains(&(what.to_string(), at));
    assert!(has("loop 3 true", 2 * BAR), "{still:?}");
    // The launch, and the edit once its five beats are over.
    assert!(
        has("a cue", BAR) && has("an edit", BAR + 5 * 960),
        "{still:?}"
    );
    assert_eq!(still, moved);
    assert_eq!(still, slow);
    assert_eq!(still, by_a_cue);
}
