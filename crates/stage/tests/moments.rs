//! When things land, in examples: at 120 beats a minute in 4/4, a bar is 3,840 ticks, two seconds and 96,000 samples.
use common::both::finish;
use common::{all_nodes, by, check, in_unit, plain, setting, with_tracks};
use song::{Hold, Id, Kind, NodeInfo, Nodes, Part, Song, Step, Value};
use stage::{Act, Ask, Asked, Loops, News, OnTrack, Stage, Told, Waiting, When};
use std::sync::Arc;
use time::{BarBeat, Next, Ticks};

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

struct Tried {
    stage: Stage,
    level: Id,
    /// In a clip on the timeline from bar 3 to the end of bar 6, which goes round every two bars.
    notes: [Id; 2],
    /// In the grid.
    beat: Id,
    track: Id,
}

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

fn note(clip: Id, at: i64) -> [(&'static str, Value); 5] {
    [
        ("in", clip.into()),
        ("at", time(at)),
        ("pitch", 60i64.into()),
        ("len", time(240)),
        ("vel", 100i64.into()),
    ]
}

fn tried() -> Tried {
    tried_with(all_nodes())
}

fn tried_with(nodes: Arc<Nodes>) -> Tried {
    let mut song = Song::new(nodes);
    let level = song.records().own_node(Id::MAIN, Part::Level).unwrap();
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let [clip, beat] = [0, 1].map(|_| song.new_id(Kind::Clip));
    let row = song.new_id(Kind::Row);
    let notes = [0, 1].map(|_| song.new_id(Kind::Note));
    let of = |name: &str| [("in", track.into()), ("name", name.into())];
    let timeline = [
        ("loop", time(2 * BAR)),
        ("from", time(0)),
        ("at", time(2 * BAR)),
        ("for", time(4 * BAR)),
    ];
    let grid = [("loop", time(BAR)), ("from", time(0)), ("row", row.into())];
    steps.extend([
        Step::make(row, [("name", "One".into()), ("order", 1.0.into())]),
        Step::make(clip, of("Line").into_iter().chain(timeline)),
        Step::make(beat, of("Beat").into_iter().chain(grid)),
        Step::make(notes[0], note(clip, 0)),
        Step::make(notes[1], note(clip, 960)),
        // So that it plays on after its last clip.
        Step::set(Id::SONG, "end", Ticks(1_000 * BAR)),
    ]);
    song.edit(steps, by("person")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    Tried {
        stage,
        level,
        notes,
        beat,
        track,
    }
}

fn agent(when: When) -> Ask {
    Ask::agent(by("agent")).at(when)
}

fn person() -> Ask {
    Ask::person(by("person"))
}

impl Tried {
    fn launched(&self, clip: Id, since: Ticks) -> OnTrack {
        let by = by("agent").who;
        OnTrack::Clip { clip, since, by }
    }

    /// What the track plays, and whether that clip is gone.
    fn plays(&self) -> (OnTrack, bool) {
        let all = self.stage.tracks();
        let line = all.into_iter().find(|t| t.track == self.track).unwrap();
        (line.plays, line.is_gone)
    }

    fn turn(&mut self, to: f64, ask: Ask) -> Asked {
        let steps = vec![Step::set(self.level, "set.level", to)];
        self.stage.edit(steps, ask).unwrap().unwrap()
    }

    fn sounding(&self) -> Option<Value> {
        self.stage.sound().value(self.level, "set.level")
    }

    /// Where in the song one that's waiting lands, and on which sample.
    fn lands(&self, asked: &Asked) -> Option<(i64, i64)> {
        let waiting = self.waiting(asked);
        waiting.lands.map(|at| (at.song.0, at.sample))
    }

    fn waiting(&self, asked: &Asked) -> Waiting {
        let mut stage = self.stage.clone();
        finish(&mut stage);
        let all = stage.waiting();
        all.into_iter().find(|w| w.number == asked.number).unwrap()
    }
}

#[test]
fn each_moment_lands_on_its_exact_sample() {
    let line = |when, bar: i64| (when, bar * BAR, bar * SAMPLES);
    for (when, song, sample) in [
        (When::Beat, 2 * BAR + 960, 2 * SAMPLES + 24_000),
        line(When::Bar, 3),
        line(When::FourBars, 4),
        line(When::AtBar(6), 5),
    ] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let asked = t.turn(-3.0, agent(when));
        assert_eq!(t.lands(&asked), Some((song, sample)), "{when}");
        assert_eq!(t.stage.play_to(sample), []);
        let coming = t.stage.coming(sample + 1);
        assert_eq!(t.sounding(), Some(0.0.into()));
        let landed = t.stage.play_to(sample + 1);
        assert_eq!(landed, coming);
        assert_eq!(
            (landed[0].at.song, landed[0].at.sample),
            (Ticks(song), sample)
        );
        assert_eq!(landed[0].edits, [asked.number]);
        assert_eq!(t.sounding(), Some((-3.0).into()));
    }
    // The clip on the timeline doesn't count, so nothing goes round and it's the next line of every four bars.
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let louder = vec![Step::set(t.notes[0], "vel", 120i64)];
    let asked = t.stage.edit(louder, agent(When::Loop)).unwrap().unwrap();
    assert_eq!(t.lands(&asked), Some((4 * BAR, 4 * SAMPLES)));
    // A launched clip goes round from when it was launched, for whatever is asked.
    let began = Ticks(2 * BAR + 20);
    t.stage.plays_on(t.track, t.launched(t.beat, began));
    let silence = Act::Silence { track: t.track };
    let stop = cued(&mut t, &[silence], agent(When::Loop));
    let knob = t.turn(1.0, agent(When::Loop));
    for asked in [stop, knob] {
        let lands = t.waiting(&asked).lands.unwrap();
        assert_eq!(lands.running, Ticks(3 * BAR + 20));
    }
}

impl Tried {
    /// A clip in the grid that goes round every so many bars, on a new track.
    fn on_a_new_track(&mut self, bars: i64) -> (Id, Id) {
        let row = self.stage.sound().of(Kind::Row).next().unwrap().0;
        let ((track, mut steps), clip) = self
            .stage
            .make_steps(|song| (song.new_track("More", 1, 2.0), song.new_id(Kind::Clip)));
        let fields = [
            ("in", track.into()),
            ("name", "Round".into()),
            ("loop", time(bars * BAR)),
            ("from", time(0)),
            ("row", row.into()),
        ];
        steps.push(Step::make(clip, fields));
        self.stage.edit(steps, person()).unwrap();
        (track, clip)
    }

    fn launches(&mut self, clip: Id, when: When) -> Asked {
        cued(self, &[Act::Launch { clip }], agent(when))
    }

    /// The running tick it lands on, in bars.
    fn lands_after(&self, asked: &Asked) -> f64 {
        let lands = self.waiting(asked).lands.unwrap();
        lands.running.0 as f64 / BAR as f64
    }
}

/// A new part that comes in beside a short one is in step with the long ones too.
#[test]
fn loop_is_the_top_of_the_longest_round_whatever_it_touches() {
    let mut t = tried();
    let (_, drums) = t.on_a_new_track(4);
    let (hat, one_bar) = t.on_a_new_track(1);
    let (_, new) = t.on_a_new_track(2);
    t.launches(drums, When::Now);
    t.launches(one_bar, When::Now);
    t.stage.play_to(SAMPLES + 1_000);
    let all = [
        t.launches(new, When::Loop),
        cued(&mut t, &[Act::Silence { track: hat }], agent(When::Loop)),
        t.turn(-3.0, agent(When::Loop)),
    ];
    for asked in &all {
        assert_eq!(t.lands_after(asked), 4.0);
    }
    // They land together, and the new part has to come back before it counts itself.
    let landed = t.stage.play_to(4 * SAMPLES + 1);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].edits, [all[2].number]);
    assert_eq!(landed[0].cues, [all[0].number, all[1].number]);
}

#[test]
fn loop_stands_when_something_as_long_begins_and_moves_when_something_longer_does() {
    let mut t = tried();
    let [first, second, longer] = [8, 8, 16].map(|bars| t.on_a_new_track(bars).1);
    t.launches(first, When::Now);
    t.stage.play_to(3 * SAMPLES + 1_000);
    let asked = t.turn(-3.0, agent(When::Loop));
    let moves = |t: &mut Tried| {
        let news = t.stage.take_news().into_iter();
        let news = news.filter(|n| n.number == asked.number);
        news.map(|news| news.what).collect::<Vec<_>>()
    };
    t.launches(second, When::Bar);
    t.stage.play_to(4 * SAMPLES + 1_000);
    assert_eq!((t.lands_after(&asked), moves(&mut t)), (8.0, vec![]));
    t.launches(longer, When::Bar);
    t.stage.play_to(5 * SAMPLES + 1_000);
    assert_eq!(t.lands_after(&asked), 5.0 + 16.0);
    assert!(matches!(moves(&mut t)[..], [Told::Moved { .. }]));
    // Nothing goes round any more, so what they were told stands.
    cued(&mut t, &[Act::Back { track: None }], agent(When::Now));
    assert_eq!((t.lands_after(&asked), moves(&mut t)), (21.0, vec![]));
}

/// The first so many bars go round.
fn first_bars(bars: i64) -> Act {
    let (from, to) = (Ticks(0), Ticks(bars * BAR));
    Act::Loop(Loops::These { from, to })
}

#[test]
fn the_looping_bars_count_and_come_before_a_clip_as_long() {
    let mut t = tried();
    let (_, clip) = t.on_a_new_track(4);
    t.stage.play_to(SAMPLES);
    t.launches(clip, When::Now);
    t.stage.play_to(SAMPLES + 1_000);
    let asked = t.turn(-3.0, agent(When::Loop));
    assert_eq!(t.lands_after(&asked), 5.0);
    // They count as soon as they go round, and not while they wait for that.
    cued(&mut t, &[first_bars(4)], agent(When::Bar));
    assert_eq!(t.lands_after(&asked), 5.0);
    t.stage.play_to(2 * SAMPLES + 1_000);
    assert_eq!(t.lands_after(&asked), 4.0);
    // Shorter ones don't.
    cued(&mut t, &[first_bars(3)], agent(When::Now));
    assert_eq!(t.lands_after(&asked), 5.0);
    // A clip that isn't there any more doesn't either.
    let gone = vec![Step::Remove(clip)];
    t.stage.edit(gone, person()).unwrap();
    let next = t.turn(-6.0, agent(When::Loop));
    assert_eq!(t.lands_after(&next), 3.0);
}

#[test]
fn a_launch_at_the_first_of_the_looping_bars_begins_with_play() {
    let mut t = tried();
    t.stage.pause();
    cued(&mut t, &[first_bars(4)], person());
    let launch = t.launches(t.beat, When::Loop);
    assert_eq!(t.lands_after(&launch), 0.0);
    t.stage.play();
    let landed = t.stage.land_whats_due_here().unwrap();
    assert_eq!(landed.cues, [launch.number]);
    // Right here the bars are at their start, and a clip that has just begun isn't.
    let now = t.turn(-3.0, agent(When::Loop));
    assert!(now.landed.is_some());
    cued(&mut t, &[Act::Loop(Loops::Off)], person());
    let next = t.turn(-6.0, agent(When::Loop));
    assert_eq!(t.lands_after(&next), 1.0);
}

/// What it does lands with one number, so it has no clips to be about.
fn cued(t: &mut Tried, acts: &[Act], ask: Ask) -> Asked {
    t.stage.cue("cue", acts.to_vec(), ask).unwrap()
}

fn from(bar: i64) -> Act {
    let from = Some(Ticks((bar - 1) * BAR));
    Act::Play { from }
}

#[test]
fn a_jump_lands_on_its_exact_tick_after_the_edits_there() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let jump = cued(&mut t, &[from(17)], agent(When::Bar));
    let edit = t.turn(-3.0, agent(When::Bar));
    // One for two bars from here still has two bars to go after the jump, and that counts the line it lands on.
    let later = t.turn(-6.0, agent(When::AtBar(3)));
    let four = t.stage.cue("later", vec![], agent(When::FourBars));
    let four = four.unwrap();
    assert_eq!(t.lands(&jump), Some((BAR, SAMPLES)));
    assert_eq!(t.stage.play_to(SAMPLES), []);
    let coming = t.stage.coming(SAMPLES + 50_000);
    assert_eq!(
        t.stage.now().song,
        Ticks(BAR),
        "looking ahead changes nothing"
    );
    let landed = t.stage.play_to(SAMPLES + 50_000);
    assert_eq!(landed, coming);
    let [one, past] = &landed[..] else {
        panic!("{landed:?}")
    };
    assert_eq!((one.at.song, one.at.sample), (Ticks(BAR), SAMPLES));
    assert_eq!(
        (&one.edits[..], &one.cues[..]),
        (&[edit.number][..], &[jump.number][..])
    );
    let turn = one.turn.unwrap();
    assert_eq!((turn.is_playing, turn.at), (true, Ticks(16 * BAR)));
    // Bar 3 has gone by now, so that one comes at once, and on the same sample.
    assert_eq!((past.edits[0], past.at.sample), (later.number, SAMPLES));
    assert_eq!(past.at.song, Ticks(16 * BAR));
    assert_eq!(t.stage.now().song, Ticks(16 * BAR + 2_000));
    // It had four lines to go when it was asked, and three with the one the jump was on.
    assert_eq!(t.lands(&four), Some((19 * BAR, 4 * SAMPLES)));
}

#[test]
fn a_stop_lands_on_its_exact_tick_and_nothing_goes_on_past_it() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let stop = cued(&mut t, &[Act::Stop], agent(When::Bar));
    let later = t.turn(-3.0, agent(When::AtBar(3)));
    let landed = t.stage.play_to(5 * SAMPLES);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].cues, [stop.number]);
    assert!(!landed[0].turn.unwrap().is_playing);
    assert!(!t.stage.is_playing());
    assert_eq!(
        (t.stage.now().song, t.stage.now().sample),
        (Ticks(BAR), SAMPLES)
    );
    // Playing again from right there goes on.
    let play = cued(&mut t, &[from(2)], agent(When::FourBars));
    assert!(play.landed.unwrap().turn.unwrap().is_playing);
    assert_eq!(t.lands(&later), Some((2 * BAR, 2 * SAMPLES)));
}

#[test]
fn while_paused_playing_and_stopping_dont_wait() {
    let mut t = tried();
    t.stage.pause();
    let stop = cued(&mut t, &[Act::Stop], agent(When::Bar));
    assert_eq!(stop.landed.unwrap().turn, None);
    let play = cued(&mut t, &[from(9)], agent(When::AtBar(33)));
    let turn = play.landed.unwrap().turn.unwrap();
    assert_eq!((turn.is_playing, turn.at), (true, Ticks(8 * BAR)));
    assert!(t.stage.is_playing());
    let nowhere = Act::Play {
        from: Some(Ticks(-1)),
    };
    assert!(t.stage.cue("cue", vec![nowhere], agent(When::Bar)).is_err());
}

#[test]
fn a_person_who_goes_first_takes_out_what_agents_would_do() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let stop = cued(&mut t, &[Act::Stop], agent(When::Bar));
    let edit = t.turn(-3.0, agent(When::Bar));
    let own = cued(&mut t, &[from(17)], person().at(When::AtBar(5)));
    t.stage.take_news();
    t.stage.pause();
    t.stage.a_person_went_first();
    let told = News {
        to: by("agent").who,
        number: stop.number,
        what: Told::PersonFirst,
    };
    assert_eq!(t.stage.take_news(), [told]);
    let left: Vec<u64> = t.stage.waiting().iter().map(|w| w.number).collect();
    assert_eq!(left, [edit.number, own.number]);
    t.stage.play();
    t.stage.play_to(2 * SAMPLES);
    assert!(t.stage.is_playing());
}

#[test]
fn what_a_track_plays_is_beside_the_song() {
    let mut t = tried();
    assert_eq!(t.plays(), (OnTrack::Timeline, false));
    let song = t.stage.song().records().clone();
    let changes = t.stage.song().since(0).count();
    t.stage.play_to(SAMPLES);
    let launched = t.launched(t.beat, t.stage.now().running);
    t.stage.plays_on(t.track, launched.clone());
    // A jump leaves it, and when it was launched.
    t.stage.jump(Ticks(20 * BAR));
    assert_eq!(t.plays(), (launched, false));
    assert!(song == *t.stage.song().records() && song == *t.stage.sound());
    assert_eq!(t.stage.song().since(0).count(), changes);
}

#[test]
fn a_launched_clip_that_is_deleted_leaves_its_track_silent() {
    let mut t = tried();
    t.stage.play_to(100);
    let launched = t.launched(t.beat, Ticks(0));
    t.stage.plays_on(t.track, launched.clone());
    let gone = t.stage.edit(vec![Step::Remove(t.beat)], agent(When::Bar));
    let gone = gone.unwrap().unwrap();
    // It plays on until that lands.
    assert_eq!(t.plays(), (launched.clone(), false));
    t.stage.play_to(SAMPLES + 1);
    assert_eq!(t.plays(), (launched.clone(), true));
    // It will be heard as soon as it's back, so an agent's undo waits for the bar.
    let back = t.stage.undo(gone.number, agent(When::Bar)).unwrap();
    assert_eq!(t.lands(&back), Some((2 * BAR, 2 * SAMPLES)));
    t.stage.play_to(2 * SAMPLES + 1);
    assert_eq!(t.plays(), (launched, false));
}

#[test]
fn a_moment_right_here_is_now_and_a_bar_gone_by_is_refused() {
    let mut t = tried();
    t.stage.play_to(4 * SAMPLES);
    assert!(t.turn(-1.0, agent(When::Bar)).landed.is_some());
    assert!(t.turn(-2.0, agent(When::AtBar(5))).landed.is_some());
    t.stage.play_to(4 * SAMPLES + 100);
    let before = t.stage.song().records().clone();
    let steps = vec![Step::set(t.level, "set.level", -3.0)];
    let refused = t.stage.edit(steps, agent(When::AtBar(5))).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Bar 5 has already gone by. The next one is bar 6."
    );
    assert!(before == *t.stage.song().records());
}

#[test]
fn while_paused_edits_land_and_cues_wait() {
    let mut t = tried();
    t.stage.play_to(SAMPLES + 100);
    let waits = t.turn(-1.0, agent(When::Bar));
    t.stage.pause();
    let track = vec![Step::set(t.track, "name", "Sub")];
    assert!(
        t.stage
            .edit(track, agent(When::FourBars))
            .unwrap()
            .unwrap()
            .landed
            .is_some()
    );
    let cue = t
        .stage
        .cue(
            "launch Beat",
            vec![Act::Launch { clip: t.beat }],
            agent(When::Bar),
        )
        .unwrap();
    assert_eq!(t.waiting(&cue).title, "launch Beat");
    assert_eq!(t.waiting(&cue).tracks, [t.track]);
    assert_eq!(t.stage.play_to(10 * SAMPLES), []);
    t.stage.play();
    // They're due together, so they land together.
    let landed = t.stage.play_to(10 * SAMPLES);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].at.sample, 2 * SAMPLES);
    assert_eq!(
        (&landed[0].edits[..], &landed[0].cues[..]),
        (&[waits.number][..], &[cue.number][..])
    );
}

/// It runs ahead of the sound. So at a pause some of what it played was never heard.
#[test]
fn what_nobody_heard_is_taken_back_and_the_running_clock_stays_as_far_from_the_song() {
    let mut t = tried();
    let apart = |stage: &Stage| stage.now().running.0 - stage.now().song.0;
    t.stage.jump(Ticks(700));
    let before = apart(&t.stage);
    let mut played = 0;
    for i in 0..50 {
        played += 9_000 + 77 * i;
        t.stage.play_to(played);
        let now = t.stage.now();
        let bit = 60 + i;
        t.stage.pause();
        t.stage.was_heard_to(Next {
            tick: Ticks(now.song.0 - bit),
            running: Ticks(now.running.0 - bit),
        });
        assert_eq!(t.stage.now().song.0, now.song.0 - bit);
        assert_eq!(apart(&t.stage), before);
        assert!(t.stage.now().sample >= played, "samples only go on");
        t.stage.play();
    }
}

#[test]
fn what_waits_keeps_its_moment_when_what_nobody_heard_is_taken_back() {
    let mut t = tried();
    t.stage.play_to(SAMPLES - 100);
    let waits = t.turn(-1.0, agent(When::Bar));
    let soon = t.turn(-2.0, agent(When::FourBars));
    let lands = [&waits, &soon].map(|asked| t.lands(asked).unwrap());
    // The first lands, and nobody has heard it yet.
    assert_eq!(t.stage.play_to(SAMPLES + 500).len(), 1);
    t.stage.pause();
    t.stage.take_news();
    let heard = Ticks(BAR - 12);
    t.stage.was_heard_to(Next {
        tick: heard,
        running: heard,
    });
    // The same tick, and as many samples later as are played again: 500, and 12 ticks of 25.
    let (tick, sample) = lands[1];
    assert_eq!(t.lands(&soon), Some((tick, sample + 800)));
    assert_eq!(t.stage.take_news(), [], "nobody has to be told");
    // It stays landed, and doesn't land again.
    t.stage.play();
    assert_eq!(t.stage.play_to(3 * SAMPLES), []);
    assert_eq!(t.stage.play_to(5 * SAMPLES).len(), 1);
}

#[test]
fn it_can_go_on_from_one_moment_to_the_next() {
    let mut t = tried();
    let first = t.turn(-1.0, agent(When::AtBar(2)));
    let second = t.turn(-2.0, agent(When::AtBar(3)));
    let end = 3 * SAMPLES;
    let mut landed = std::iter::from_fn(|| t.stage.play_to_next(end));
    for (asked, bar) in [(first, 1), (second, 2)] {
        let next = landed.next().unwrap();
        assert_eq!(
            (next.at.sample, next.edits),
            (bar * SAMPLES, vec![asked.number])
        );
    }
    assert_eq!(landed.next(), None);
    drop(landed);
    assert_eq!(t.stage.now().sample, end);
}

/// What people and agents are told is when it's heard.
#[test]
fn how_long_it_is_counts_from_what_is_heard() {
    let mut t = tried();
    t.stage.play_to(SAMPLES / 2);
    let waits = t.turn(-1.0, agent(When::Bar));
    let lands = t.waiting(&waits).lands.unwrap();
    assert!((t.stage.seconds_until(lands) - 1.0).abs() < 0.001);
    t.stage.is_ahead_by(4_800);
    assert!((t.stage.seconds_until(lands) - 1.1).abs() < 0.001);
}

#[test]
fn after_a_jump_the_bars_to_go_stay_the_same() {
    let mut t = tried();
    t.stage.play_to(SAMPLES + 100);
    let beat = t.turn(-1.0, agent(When::Beat));
    let bar = t.turn(-2.0, agent(When::Bar));
    let four = t.turn(-3.0, agent(When::FourBars));
    let eight = t.turn(-4.0, agent(When::AtBar(8)));
    t.stage.take_news();
    // Three bar lines to go to bar 5. It goes to the third beat of bar 21.
    t.stage.jump(Ticks(20 * BAR + 1_920));
    let from = SAMPLES + 100;
    assert_eq!(t.lands(&beat), Some((20 * BAR + 1_920, from)));
    assert_eq!(t.lands(&bar), Some((21 * BAR, from + SAMPLES / 2)));
    assert_eq!(
        t.lands(&four),
        Some((23 * BAR, from + 2 * SAMPLES + SAMPLES / 2))
    );
    // Bar 8 is past, and that counts as reached.
    assert_eq!(t.lands(&eight), Some((20 * BAR + 1_920, from)));
    let news = t.stage.take_news();
    assert_eq!(news.len(), 4);
    assert!(news.iter().all(|n| n.to.id() == "agent"));
    // Landing right on a line counts as the first.
    t.stage.jump(Ticks(9 * BAR));
    assert_eq!(t.lands(&bar), Some((9 * BAR, from)));
    assert_eq!(t.lands(&four), Some((11 * BAR, from + 2 * SAMPLES)));
    // And back again, there's a way to go to bar 8.
    assert_eq!(t.lands(&eight), Some((9 * BAR, from)));
    t.stage.jump(Ticks(6 * BAR));
    assert_eq!(t.lands(&eight), Some((7 * BAR, from + SAMPLES)));
}

#[test]
fn going_round_never_lands_twice_or_skips() {
    let mut t = tried();
    t.stage.play_to(SAMPLES);
    let (from, to) = (Ticks(BAR), Ticks(3 * BAR));
    cued(&mut t, &[Act::Loop(Loops::These { from, to })], person());
    t.stage.play_to(2 * SAMPLES + 100);
    let four = t.turn(-1.0, agent(When::FourBars));
    // Bars 2 and 3 go round. Neither is a line of every four, so going back is one.
    assert_eq!(t.lands(&four), Some((BAR, 3 * SAMPLES)));
    let far = t.turn(-2.0, agent(When::AtBar(9)));
    let line = t.waiting(&far);
    assert_eq!(
        (line.lands, line.held),
        (None, false),
        "it never gets there"
    );
    assert_eq!(t.stage.play_to(9 * SAMPLES + 100).len(), 1);
    // Once it stops going round it does: it's in bar 2 now, with seven to go.
    cued(&mut t, &[Act::Loop(Loops::Off)], person());
    let told = t.stage.take_news();
    assert!(matches!(
        told.last().unwrap().what,
        Told::Moved {
            from: None,
            to: Some(_),
            ..
        }
    ));
    assert_eq!(t.lands(&far).unwrap().0, 8 * BAR);
    assert_eq!(t.stage.play_to(40 * SAMPLES).len(), 1);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn a_new_tempo_or_signature_moves_what_waits() {
    let mut t = tried();
    t.stage.play_to(100);
    let four = t.turn(-1.0, agent(When::FourBars));
    let ten = t.turn(-2.0, agent(When::AtBar(10)));
    let half = vec![Step::set(Id::new(Kind::Tempo, 1), "bpm", 60.0)];
    t.stage.edit(half, agent(When::Bar)).unwrap();
    // From bar 2 on everything takes twice as long.
    t.stage.take_news();
    t.stage.play_to(SAMPLES + 32);
    assert_eq!(t.lands(&four), Some((4 * BAR, 7 * SAMPLES)));
    assert_eq!(t.stage.take_news().len(), 2);
    // Then it's in 3/4. Three of its bar lines are still to go, and bar 10 comes sooner.
    let three = vec![Step::set(Id::new(Kind::Signature, 2), "top", 3i64)];
    t.stage.edit(three, person()).unwrap();
    assert_eq!(t.lands(&ten).unwrap().0, 9 * 2_880);
    let (at, _) = t.lands(&four).unwrap();
    assert_eq!(at, 4 * 2_880);
    assert_eq!(t.stage.play_to(100 * SAMPLES).len(), 2);
}

/// Whoever was told a bar would look for it at the wrong place.
#[test]
fn a_signature_that_only_renumbers_the_bar_is_told_with_both_numbers() {
    let mut t = tried();
    let clip = t.on_a_new_track(8).1;
    t.launches(clip, When::Now);
    t.stage.play_to(3 * SAMPLES + 1_000);
    let asked = t.turn(-3.0, agent(When::Loop));
    t.stage.take_news();
    let three = vec![Step::set(Id::new(Kind::Signature, 2), "top", 3i64)];
    t.stage.edit(three, person()).unwrap();
    let mut news = t.stage.take_news().into_iter();
    let told = news.find(|news| news.number == asked.number);
    let Some(Told::Moved { from, to, was, is }) = told.map(|news| news.what) else {
        panic!("it wasn't told");
    };
    assert_eq!((from, to.unwrap().song), (to, Ticks(8 * BAR)));
    // Ten bars of three beats and two beats more.
    let place = |bar, beat| Some(BarBeat { bar, beat });
    assert_eq!((was, is), (place(9, 1.0), place(11, 3.0)));
}

#[test]
fn what_nobody_can_hear_lands_at_once() {
    let mut t = tried();
    t.stage.play_to(100);
    let louder = |id| vec![Step::set(id, "vel", 120i64)];
    let mut at_once = |steps, when| {
        let asked = t.stage.edit(steps, agent(when)).unwrap().unwrap();
        asked.landed.is_some()
    };
    // The clip begins at bar 3. Until then nobody hears its notes, and after that they do.
    assert!(at_once(louder(t.notes[0]), When::Bar));
    assert!(at_once(louder(t.notes[1]), When::AtBar(3)));
    assert!(!at_once(
        vec![Step::set(t.notes[0], "vel", 50i64)],
        When::AtBar(4)
    ));
    assert!(at_once(
        vec![Step::set(t.beat, "loop", time(960))],
        When::Bar
    ));
    assert!(at_once(vec![Step::set(t.level, "name", "Loud")], When::Bar));
    // If one part of it can be heard, all of it waits.
    let both = vec![
        Step::set(t.level, "name", "Louder"),
        Step::set(t.level, "set.level", 1.0),
    ];
    assert!(!at_once(both, When::Bar));
    // Nor does a clip that's about to be launched.
    t.stage
        .cue(
            "launch Beat",
            vec![Act::Launch { clip: t.beat }],
            agent(When::Bar),
        )
        .unwrap();
    let shorter = vec![Step::set(t.beat, "loop", time(480))];
    let asked = t.stage.edit(shorter, agent(When::Bar)).unwrap().unwrap();
    assert!(asked.waiting.is_some());
}

#[test]
fn a_late_recording_moves_an_agents_edit_to_the_next_line() {
    let mut t = tried();
    t.stage.play_to(100);
    let sample = |t: &mut Tried, file: &str| {
        let id = t.stage.make_steps(|song| song.new_id(Kind::Sample));
        let numbers = [("rate", 48_000), ("frames", 100), ("channels", 1)];
        let numbers = numbers.map(|(name, n): (_, i64)| (name, n.into()));
        let names = [("name", "Kick".into()), ("file", file.into())];
        vec![Step::make(id, names.into_iter().chain(numbers))]
    };
    let ask = |t: &mut Tried, file, ask| {
        let steps = sample(t, file);
        t.stage.edit(steps, ask).unwrap().unwrap()
    };
    let agents = ask(&mut t, "a.wav", agent(When::Bar));
    let gone_by = ask(&mut t, "a.wav", agent(When::AtBar(2)));
    let now = ask(&mut t, "a.wav", agent(When::Now));
    let persons = ask(&mut t, "b.wav", person());
    for asked in [&agents, &gone_by, &now, &persons] {
        let line = t.waiting(asked);
        assert!(line.held && line.lands.is_none() && line.loading.len() == 1);
    }
    t.stage.play_to(6 * SAMPLES + 5_000);
    t.stage.take_news();
    let landed = t.stage.loaded(&["b.wav"]).unwrap();
    assert_eq!(landed.edits, [persons.number]);
    let landed = t.stage.loaded(&["a.wav"]).unwrap();
    assert_eq!(landed.edits, [now.number]);
    let told: Vec<News> = t.stage.take_news();
    assert_eq!(told.len(), 2);
    for asked in [&agents, &gone_by] {
        assert_eq!(t.lands(asked), Some((7 * BAR, 7 * SAMPLES)));
    }
    // Wherever it goes now, the one whose bar has gone by stays with the next bar.
    t.stage.jump(Ticks(9 * BAR + 100));
    for asked in [&agents, &gone_by] {
        assert_eq!(t.lands(asked).unwrap().0, 10 * BAR);
    }
}

#[test]
fn a_cancelled_removal_leaves_the_note_as_it_was() {
    let mut t = tried();
    t.stage.play_to(3 * SAMPLES + 100);
    let remove = vec![Step::Remove(t.notes[0])];
    let removed = t.stage.edit(remove, agent(When::Bar)).unwrap().unwrap();
    assert!(removed.waiting.is_some());
    let before = t.stage.sound().clone();
    let cancelled = t.stage.cancel(removed.number, by("person")).unwrap();
    assert_eq!((cancelled.landed, t.stage.waiting()), (None, vec![]));
    assert!(before == *t.stage.sound());
    let told = t.stage.take_news();
    let what = Told::Cancelled {
        by: by("person").who,
    };
    assert_eq!((told[0].to.id(), &told[0].what), ("agent", &what));
    // The note that's sounding is the one a later move is for.
    let moves = vec![Step::set(t.notes[0], "at", time(480))];
    let moved = t.stage.edit(moves, agent(When::Bar)).unwrap().unwrap();
    assert_eq!(t.stage.play_to(5 * SAMPLES)[0].edits, [moved.number]);
    assert!(t.stage.sound() == t.stage.song().records());
    let refused = t.stage.cancel(moved.number, by("agent")).unwrap_err();
    let number = moved.number;
    assert_eq!(
        refused.to_string(),
        format!("#{number} isn't waiting any more. Undo it instead.")
    );
}

/// Who was told that these won't happen.
fn cancelled(t: &mut Tried) -> Vec<(String, u64)> {
    let news = t.stage.take_news().into_iter();
    let by_the_person =
        |what: &Told| matches!(what, Told::Cancelled { by: one } if *one == by("person").who);
    news.filter(|news| by_the_person(&news.what))
        .map(|news| (news.to.id().to_string(), news.number))
        .collect()
}

#[test]
fn whoever_asked_for_what_a_person_undid_is_told_of_what_still_waited() {
    let mut t = tried();
    t.stage.play_to(100);
    let moves = vec![Step::set(t.notes[0], "at", time(480))];
    let landed = t.stage.edit(moves, agent(When::Now).in_group("both"));
    assert!(landed.unwrap().unwrap().landed.is_some());
    let waits = t.turn(-3.0, agent(When::AtBar(5)).in_group("both"));
    t.stage.take_news();
    t.stage.undo(waits.number, person()).unwrap();
    assert_eq!(cancelled(&mut t), [("agent".to_string(), waits.number)]);
    // Its bar comes, and it's told only once.
    t.stage.play_to(5 * SAMPLES);
    assert_eq!(t.sounding(), Some(0.0.into()));
    assert!(t.stage.waiting().is_empty());
    assert_eq!(cancelled(&mut t), []);
    // Its own undo is no news.
    let own = t.turn(-3.0, agent(When::AtBar(9)));
    t.stage.undo(own.number, agent(When::Now)).unwrap();
    t.stage.play_to(9 * SAMPLES);
    assert!(t.stage.waiting().is_empty());
    assert_eq!(cancelled(&mut t), []);
}

/// The undo lands on bar 6: after the change, with it, and before it.
#[test]
fn nobody_is_told_that_a_change_wont_happen_while_it_can_still_be_heard() {
    for (bar, is_heard) in [(5, true), (6, false), (8, false)] {
        let mut t = tried();
        t.stage.play_to(100);
        let edit = t.turn(-3.0, agent(When::AtBar(bar)));
        let undo = t.stage.undo(edit.number, person().at(When::AtBar(6)));
        assert!(undo.unwrap().waiting.is_some());
        t.stage.play_to(5 * SAMPLES - 100);
        assert_eq!(cancelled(&mut t), [], "bar {bar}");
        let sounds = if is_heard { -3.0 } else { 0.0 };
        assert_eq!(t.sounding(), Some(sounds.into()), "bar {bar}");
        t.stage.play_to(5 * SAMPLES + 100);
        assert_eq!(t.sounding(), Some(0.0.into()), "bar {bar}");
        let told = match is_heard {
            true => vec![],
            false => vec![("agent".to_string(), edit.number)],
        };
        assert_eq!(cancelled(&mut t), told, "bar {bar}");
        t.stage.play_to(8 * SAMPLES);
        assert_eq!(cancelled(&mut t), [], "bar {bar}");
        assert!(t.stage.waiting().is_empty());
    }
}

#[test]
fn a_person_brings_forward_what_is_in_the_way_and_nothing_else() {
    let mut t = tried();
    t.stage.play_to(3 * SAMPLES + 100);
    let moves = |id, at| vec![Step::set(id, "at", time(at))];
    let clears = t
        .stage
        .edit(moves(t.notes[1], 1_920), agent(When::Bar))
        .unwrap()
        .unwrap();
    let other = t.turn(-5.0, agent(When::Bar));
    let landed = t
        .stage
        .edit(moves(t.notes[0], 960), person())
        .unwrap()
        .unwrap();
    assert_eq!(landed.landed.unwrap().edits, [clears.number, landed.number]);
    let because = landed.number;
    let told = t.stage.take_news();
    assert_eq!(told.len(), 2, "both are told");
    assert!(
        told.iter()
            .all(|n| n.number == clears.number && n.what == Told::CameForward { because })
    );
    assert_eq!(t.lands(&other).unwrap().1, 4 * SAMPLES);
}

#[test]
fn history_is_kept_for_ten_minutes_of_playing() {
    let mut t = tried();
    assert_eq!(t.stage.oldest_to_keep(), None, "just opened");
    t.stage.play_to(1_000);
    let asked = t.turn(-1.0, person());
    t.stage.pause();
    t.stage.play_to(2_000 * 48_000);
    t.stage.play();
    let ten = 1_000 + 600 * 48_000;
    t.stage.play_to(ten);
    assert_eq!(t.stage.oldest_to_keep(), Some(asked.number));
    let waits = t.turn(-2.0, agent(When::AtBar(10_000)));
    t.stage.play_to(ten + 1);
    assert_eq!(t.stage.oldest_to_keep(), Some(waits.number));
    t.stage.play_to(4 * ten);
    assert_eq!(t.stage.oldest_to_keep(), Some(waits.number));
}

/// A sample in the song that isn't loaded, and the steps to make it.
fn sample(t: &mut Tried, file: &str) -> (Id, Step) {
    let id = t.stage.make_steps(|song| song.new_id(Kind::Sample));
    let numbers = [("rate", 48_000), ("frames", 100), ("channels", 1)];
    let numbers = numbers.map(|(name, n): (_, i64)| (name, n.into()));
    let names = [("name", "Kick".into()), ("file", file.into())];
    (id, Step::make(id, names.into_iter().chain(numbers)))
}

#[test]
fn starting_to_use_a_recording_that_is_not_loaded_waits() {
    let mut t = tried();
    let (kick, make) = sample(&mut t, "kick.wav");
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    t.stage.loaded(&["kick.wav"]);
    let made = t.stage.edit(vec![make, Step::make(tape, fields)], person());
    assert!(made.unwrap().unwrap().landed.is_some());
    // It's in the song, but has to be loaded again.
    t.stage.not_loaded("kick.wav");
    let plays = vec![Step::set(tape, "set.reel", kick)];
    let asked = t.stage.edit(plays, person()).unwrap().unwrap();
    assert_eq!(asked.waiting.unwrap().loading, ["kick.wav".into()]);
    assert_eq!(t.stage.loaded(&["kick.wav"]).unwrap().edits, [asked.number]);
}

#[test]
fn a_persons_edit_that_waits_lands_as_soon_as_another_makes_room() {
    // As session 16220 once found: a later edit that changes the same thing again wasn't tried.
    let mut t = tried();
    t.stage.play_to(3 * SAMPLES + 100);
    let moves = |id, at| Step::set(id, "at", time(at));
    // An agent clears the place, but its edit also brings a recording that isn't loaded.
    let (_, make) = sample(&mut t, "kick.wav");
    let clears = vec![moves(t.notes[1], 1_920), make];
    let clears = t.stage.edit(clears, agent(When::Bar)).unwrap().unwrap();
    let held = t
        .stage
        .edit(vec![moves(t.notes[0], 960)], person())
        .unwrap()
        .unwrap();
    let line = held.waiting.unwrap();
    assert_eq!(
        (&line.needs[..], line.loading.len()),
        (&[clears.number][..], 1)
    );
    // Another agent moves that note as well, for later, and nothing about it has to be loaded.
    let again = vec![moves(t.notes[1], 2_880)];
    let again = t.stage.edit(again, agent(When::FourBars)).unwrap().unwrap();
    assert_eq!(again.landed.unwrap().edits, [held.number, again.number]);
}

/// As session 8287 once found. An edit that only changes something else about a recording was taken for one that brings it in,
/// and left out with that. So a person waited for nothing.
#[test]
fn an_edit_about_a_recording_is_not_taken_for_what_brings_it_in() {
    let mut t = tried();
    let (kick, make) = sample(&mut t, "kick.wav");
    t.stage.loaded(&["kick.wav"]);
    t.stage.edit(vec![make], person()).unwrap().unwrap();
    t.stage.play_to(3 * SAMPLES + 100);
    // One gives it another file, which isn't loaded.
    let swaps = vec![Step::set(kick, "file", "other.wav")];
    let swaps = t.stage.edit(swaps, agent(When::Bar)).unwrap().unwrap();
    // Another only says what its note is, and clears a place.
    let moves = |id, at| Step::set(id, "at", time(at));
    let clears = vec![Step::set(kick, "root", 60.0), moves(t.notes[1], 1_920)];
    let clears = t.stage.edit(clears, agent(When::FourBars));
    let clears = clears.unwrap().unwrap();
    let mine = vec![moves(t.notes[0], 960)];
    let mine = t.stage.edit(mine, person()).unwrap().unwrap();
    assert_eq!(mine.landed.unwrap().edits, [clears.number, mine.number]);
    // The other file is still waited for, by nobody else.
    let waiting = t.stage.waiting();
    let numbers: Vec<_> = waiting.iter().map(|one| one.number).collect();
    assert_eq!(numbers, [swaps.number]);
}

#[test]
fn a_recording_swapped_for_another_is_only_waited_for_until_the_swap_lands() {
    let mut t = tried();
    let (kick, make_kick) = sample(&mut t, "kick.wav");
    let (hat, make_hat) = sample(&mut t, "hat.wav");
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    t.stage.loaded(&["kick.wav"]);
    t.stage.loaded(&["hat.wav"]);
    let made = vec![make_kick, make_hat, Step::make(tape, fields)];
    let made = t.stage.edit(made, person()).unwrap().unwrap();
    assert!(made.landed.is_some());
    // Both have to be loaded again.
    t.stage.not_loaded("kick.wav");
    t.stage.not_loaded("hat.wav");
    t.stage.play_to(3 * SAMPLES + 100);
    let moves = |id, at| Step::set(id, "at", time(at));
    let clears = vec![moves(t.notes[1], 1_920), Step::set(tape, "set.reel", kick)];
    let clears = t.stage.edit(clears, agent(When::Bar)).unwrap().unwrap();
    // It needs the place the agent's clears, and plays another recording than the agent's.
    let mine = vec![moves(t.notes[0], 960), Step::set(tape, "set.reel", hat)];
    let mine = t.stage.edit(mine, person()).unwrap().unwrap();
    let held = t.waiting(&mine);
    assert_eq!(
        (&held.needs[..], &held.loading[..]),
        (&[clears.number][..], &["hat.wav".into()][..])
    );
    // The agent's may still land before the person's, so it needs its own.
    assert_eq!(t.waiting(&clears).loading, ["kick.wav".into()]);
    let landed = t.stage.loaded(&["hat.wav"]).unwrap();
    assert_eq!(landed.edits, [clears.number, mine.number]);
}

#[test]
fn an_undo_that_lands_with_what_it_undoes_needs_no_recording() {
    let mut t = tried();
    t.stage.loaded(&["kick.wav"]);
    let (kick, make) = sample(&mut t, "kick.wav");
    t.stage.edit(vec![make], person()).unwrap();
    t.stage.not_loaded("kick.wav");
    t.stage.play_to(100);
    // Nothing plays it, so give the removal a moment by moving a note as well.
    let removal = vec![Step::Remove(kick), Step::set(t.notes[0], "at", time(480))];
    let removal = t
        .stage
        .edit(removal, agent(When::FourBars))
        .unwrap()
        .unwrap();
    let undo = t.stage.undo(removal.number, agent(When::Bar)).unwrap();
    let landed = t.stage.play_to(5 * SAMPLES);
    let edits: Vec<_> = landed.iter().flat_map(|l| l.edits.clone()).collect();
    assert_eq!(edits, [removal.number, undo.number], "{undo:?}");
    assert!(landed.iter().all(|l| l.facts.is_empty()), "{landed:?}");
}

#[test]
fn a_recording_a_new_thing_no_longer_uses_when_it_lands_is_not_waited_for() {
    let mut t = tried();
    let (kick, make_kick) = sample(&mut t, "kick.wav");
    let (hat, make_hat) = sample(&mut t, "hat.wav");
    for file in ["kick.wav", "hat.wav"] {
        t.stage.loaded(&[file]);
    }
    t.stage.edit(vec![make_kick, make_hat], person()).unwrap();
    t.stage.not_loaded("kick.wav");
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
        ("set.reel", kick.into()),
    ];
    let make = vec![Step::make(tape, fields)];
    let make = t.stage.edit(make, agent(When::FourBars)).unwrap().unwrap();
    assert_eq!(t.waiting(&make).loading, ["kick.wav".into()]);
    let mine = vec![Step::set(tape, "set.reel", hat)];
    let mine = t.stage.edit(mine, person()).unwrap().unwrap();
    assert_eq!(mine.landed.unwrap().edits, [make.number, mine.number]);
}

#[test]
fn a_person_waits_for_no_recording_that_a_later_edit_takes_away_again() {
    // As in session 4197.
    let mut t = tried();
    t.stage.play_to(100);
    let (kick, make) = sample(&mut t, "kick.wav");
    let brings = t.stage.edit(vec![make], agent(When::FourBars));
    let brings = brings.unwrap().unwrap();
    // The person's is about that recording, so it has to wait for it.
    let mine = vec![Step::set(kick, "root", 60.0)];
    let mine = t.stage.edit(mine, person()).unwrap().unwrap();
    assert_eq!(t.waiting(&mine).loading, ["kick.wav".into()]);
    // Many others wait for a recording of their own, and have nothing to do with it.
    let (hat, make) = sample(&mut t, "hat.wav");
    t.stage.edit(vec![make], agent(When::FourBars)).unwrap();
    for n in 0..120 {
        let renames = vec![Step::set(hat, "name", format!("Hat {n}").as_str())];
        let renames = t.stage.edit(renames, agent(When::Bar)).unwrap().unwrap();
        assert!(renames.landed.is_none());
    }
    // Once the first recording is to go again, nothing the person's needs has to be loaded.
    let removes = vec![Step::Remove(kick), Step::set(t.notes[0], "at", time(480))];
    let removes = t.stage.edit(removes, agent(When::FourBars));
    let removes = removes.unwrap().unwrap();
    let together = [brings.number, mine.number, removes.number];
    assert_eq!(removes.landed.unwrap().edits, together);
}

/// Either of two changes would let a held one land. Which of them is named doesn't hang on a change of a level that waits
/// beside them: when that lands, nobody works the list out again (#853).
#[test]
fn a_change_of_a_level_does_not_decide_what_a_held_one_waits_for() {
    let mut t = tried();
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    let (old, make) = sample(&mut t, "old.wav");
    t.stage.loaded(&["old.wav"]);
    let made = vec![make, Step::make(tape, fields)];
    t.stage.edit(made, person()).unwrap();
    t.stage.play_to(100);
    let ((one, make_one), (other, make_other)) =
        (sample(&mut t, "one.wav"), sample(&mut t, "other.wav"));
    let asks = |t: &mut Tried, steps, when| {
        let asked = t.stage.edit(steps, agent(when)).unwrap().unwrap();
        asked.number
    };
    let brings = asks(&mut t, vec![make_one, make_other], When::Bar);
    let plays = |sample| vec![Step::set(tape, "set.reel", sample)];
    let held = asks(&mut t, plays(old), When::Bar);
    let level = vec![Step::set(tape, "set.level", -6.0)];
    let level = asks(&mut t, level, When::AtBar(3));
    let first = asks(&mut t, plays(one), When::Bar);
    let second = asks(&mut t, plays(other), When::Bar);
    // Without the recording it was for, it can only land with one that puts another there.
    let gone = t.stage.edit(vec![Step::Remove(old)], person());
    assert!(gone.unwrap().unwrap().landed.is_some());
    assert_eq!(t.stage.play_to(SAMPLES + 1_000), []);
    let needs = |stage: &mut Stage| {
        finish(stage);
        let all = stage.waiting();
        let line = all.iter().find(|w| w.number == held).unwrap();
        line.needs.clone()
    };
    // One works it out before the level lands, and the other after that.
    let mut later = t.stage.clone();
    let before = needs(&mut t.stage);
    assert!(before == [brings, first] || before == [brings, second]);
    assert_eq!(later.play_to(3 * SAMPLES)[0].edits, [level]);
    assert_eq!(needs(&mut later), before);
}

#[test]
fn an_agent_that_cancels_a_persons_edit_brings_nothing_forward() {
    // As in session 17631, which `sessions.rs` keeps as well.
    let mut t = tried();
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    let made = t.stage.edit(vec![Step::make(tape, fields)], person());
    made.unwrap();
    t.stage.play_to(100);
    // The person's recording is to land in four bars, and an agent's edits already use it. One renames it, and that's undone.
    let (kick, make) = sample(&mut t, "kick.wav");
    t.stage.loaded(&["kick.wav"]);
    let later = person().at(When::FourBars);
    // Bringing in a recording is silent and would land at once, so a note moves with it.
    let steps = vec![make, Step::set(t.notes[0], "at", time(480))];
    let mine = t.stage.edit(steps, later).unwrap().unwrap();
    let renames = vec![Step::set(kick, "name", "Kick again")];
    let renames = t.stage.edit(renames, agent(When::Bar)).unwrap().unwrap();
    let back = t.stage.undo(renames.number, agent(When::Bar)).unwrap();
    let uses = vec![Step::set(tape, "set.reel", kick)];
    let uses = t.stage.edit(uses, agent(When::Bar)).unwrap().unwrap();
    // At bar 20 the agent stops using it. So in the song, the person's edit can be taken back.
    let stops = vec![Step::clear(tape, "set.reel")];
    let stops = t.stage.edit(stops, agent(When::AtBar(20)));
    let stops = stops.unwrap().unwrap();
    let cancelled = t.stage.cancel(mine.number, by("agent")).unwrap();
    let undo = cancelled.undo.unwrap();
    let landed = t.stage.play_to(5 * SAMPLES);
    let numbers = [&mine, &renames, &back, &uses].map(|asked| asked.number);
    assert_eq!(landed[0].edits, numbers);
    finish(&mut t.stage);
    let waiting = t.stage.waiting();
    let line = waiting.iter().find(|w| w.number == undo).unwrap();
    assert_eq!(line.needs, [stops.number]);
}

/// Everything that's listed, and what has undone it already.
fn listed(t: &Tried) -> Vec<(u64, Option<u64>)> {
    let mut all = t.stage.waiting();
    all.retain(|line| !t.stage.is_settled(line.number));
    let by = |line: Waiting| line.undone_by.map(|undo| undo.number);
    let mut each: Vec<_> = all
        .into_iter()
        .map(|line| (line.number, by(line)))
        .collect();
    each.sort();
    each
}

#[test]
fn an_edit_that_waits_says_what_undid_it_until_that_is_undone_too() {
    let mut t = tried();
    t.stage.play_to(100);
    let edit = t.turn(-3.0, agent(When::AtBar(5))).number;
    assert_eq!(listed(&t), [(edit, None)]);
    let undo = |t: &mut Tried, number, ask| t.stage.undo(number, ask).unwrap().number;
    let late = undo(&mut t, edit, agent(When::AtBar(7)));
    assert_eq!(listed(&t), [(edit, Some(late)), (late, None)]);
    // Brought back.
    let back = undo(&mut t, late, agent(When::AtBar(5)));
    let all = [(edit, None), (late, Some(back)), (back, None)];
    assert_eq!(listed(&t), all);
    // Undone once more, so the first undo counts again. By another agent, and it says whose it is.
    let other = Ask::agent(by("other")).at(When::AtBar(5));
    let again = undo(&mut t, back, other);
    let all = [
        (edit, Some(late)),
        (late, None),
        (back, Some(again)),
        (again, None),
    ];
    assert_eq!(listed(&t), all);
    let waiting = t.stage.waiting();
    let whose = |number| {
        let line = waiting.iter().find(|line| line.number == number).unwrap();
        line.undone_by.as_ref().unwrap().who.clone()
    };
    assert_eq!(
        [whose(edit), whose(back)],
        [by("agent").who, by("other").who]
    );
    t.stage.play_to(7 * SAMPLES);
    assert_eq!(
        (t.stage.waiting(), t.sounding()),
        (vec![], Some(0.0.into()))
    );
}

/// An agent adds a track, and then a filter on it. A person cancels first the filter and then the track (#809).
#[test]
fn what_was_cancelled_but_still_waits_is_never_heard_when_the_song_goes_elsewhere() {
    let mut t = tried();
    t.stage.play_to(100);
    let (rain, steps) = t.stage.make_steps(|song| song.new_track("Rain", 1, 2.0));
    let adds = t.stage.edit(steps, agent(When::AtBar(9)));
    let adds = adds.unwrap().unwrap().number;
    let filter = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", Value::from(rain)),
        ("is", "plain".into()),
        ("name", "Filter".into()),
        ("on", true.into()),
    ];
    // In the program it's put between the track's own nodes. Here it's enough that something of the track changes with it.
    let steps = vec![
        Step::make(filter, fields),
        Step::set(rain, "name", "Rain, filtered"),
    ];
    let filters = t.stage.edit(steps, agent(When::AtBar(11)));
    let filters = filters.unwrap().unwrap().number;
    t.stage.cancel(filters, by("person")).unwrap();
    let undo = t.stage.cancel(adds, by("person")).unwrap().undo.unwrap();
    // The two are still in the queue, and land together.
    assert_eq!(listed(&t), [(adds, Some(undo)), (undo, None)]);
    let (from, to) = (Ticks(4 * BAR), Ticks(6 * BAR));
    let round = Act::Loop(Loops::These { from, to });
    t.stage.cue("cue", vec![round], agent(When::Bar)).unwrap();
    t.stage.play_to(5 * SAMPLES);
    let to_bar_8 = Act::Play {
        from: Some(Ticks(7 * BAR)),
    };
    t.stage
        .cue("cue", vec![to_bar_8], agent(When::Bar))
        .unwrap();
    // Nothing is ever heard of them.
    let landed = t.stage.play_to(16 * SAMPLES);
    let of_rain = |landed: &stage::Landed| landed.edits.contains(&adds);
    let together = landed.iter().find(|landed| of_rain(landed)).unwrap();
    assert_eq!(together.edits, [adds, undo]);
    assert!(t.stage.sound().get(rain).is_none());
}

/// An undo that has to wait for something its change doesn't wait for lands later than the change, which is heard till then.
#[test]
fn an_undo_that_waits_for_more_than_its_change_lands_later() {
    let mut t = tried();
    t.stage.play_to(100);
    let (rain, steps) = t.stage.make_steps(|song| song.new_track("Rain", 1, 2.0));
    let adds = t.stage.edit(steps, agent(When::AtBar(9)));
    let adds = adds.unwrap().unwrap().number;
    // The track is renamed and that's undone, so it has been changed in between. Another edit puts a node on it for
    // bar 9, and a third takes the node off again for bar 20.
    let node = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", Value::from(rain)),
        ("is", "plain".into()),
        ("name", "Plain".into()),
        ("on", true.into()),
    ];
    let renames = vec![Step::set(rain, "name", "Rain again")];
    let renames = t.stage.edit(renames, agent(When::AtBar(9)));
    let renames = renames.unwrap().unwrap().number;
    t.stage.undo(renames, agent(When::AtBar(9))).unwrap();
    let uses = t
        .stage
        .edit(vec![Step::make(node, fields)], agent(When::AtBar(9)));
    uses.unwrap().unwrap();
    let stops = t
        .stage
        .edit(vec![Step::Remove(node)], agent(When::AtBar(20)));
    stops.unwrap().unwrap();
    // The track can only go once the node has gone. So it's there from bar 9 to bar 20.
    t.stage.cancel(adds, by("person")).unwrap();
    t.stage.play_to(18 * SAMPLES + 100);
    assert!(t.stage.sound().get(rain).is_some(), "it's heard");
    t.stage.play_to(19 * SAMPLES + 100);
    assert!(t.stage.sound().get(rain).is_none());
}

/// What was there before isn't always what's sounding: here another change for the same knob is still to come, and goes on waiting.
#[test]
fn an_undo_at_an_earlier_bar_brings_nothing_else_forward() {
    let mut t = tried();
    t.stage.play_to(100);
    let first = t.turn(-3.0, agent(When::AtBar(5))).number;
    let second = t.turn(-9.0, agent(When::AtBar(9))).number;
    t.stage.undo(second, agent(When::Bar)).unwrap();
    // Nobody could have heard it, so it's gone at once.
    assert_eq!(listed(&t), [(first, None)]);
    t.stage.play_to(SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()), "long before bar 5");
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
}

#[test]
fn an_undo_of_something_heard_early_is_heard() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 100);
    let note = t.notes[1];
    let vel = |t: &mut Tried, to: i64, ask| {
        let steps = vec![Step::set(note, "vel", to)];
        t.stage.edit(steps, ask).unwrap().unwrap().number
    };
    let sounding = |t: &Tried| t.stage.sound().value(note, "vel");
    let edit = vel(&mut t, 120, agent(When::AtBar(5)));
    // A person changes the same note and takes that back, so the agent's is heard at once.
    let turned = vel(&mut t, 90, person());
    t.stage.undo(turned, person()).unwrap();
    assert_eq!(sounding(&t), Some(120i64.into()));
    let undo = t.stage.undo(edit, agent(When::Bar)).unwrap().number;
    // The edit has nothing left to do.
    assert_eq!(listed(&t), [(undo, None)]);
    t.stage.play_to(3 * SAMPLES + 100);
    assert_eq!(sounding(&t), Some(100i64.into()));
}

/// Of three that wait the last is undone, at a bar between the others. Each of those comes at its own.
#[test]
fn an_undo_between_two_that_wait_changes_neither() {
    let mut t = tried();
    t.stage.play_to(100);
    let down = t.turn(-3.0, agent(When::AtBar(3))).number;
    let up = t.turn(0.0, agent(When::AtBar(9))).number;
    let edit = t.turn(-9.0, agent(When::AtBar(9))).number;
    t.stage.undo(edit, agent(When::AtBar(5))).unwrap();
    assert_eq!(listed(&t), [(down, None), (up, None)]);
    t.stage.play_to(2 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()));
}

/// Cancelling takes the redo and its undo out of the list without either landing.
#[test]
fn an_edit_is_heard_until_its_undo_if_bringing_it_back_was_cancelled() {
    let mut t = tried();
    t.stage.play_to(100);
    let edit = t.turn(-3.0, agent(When::AtBar(5))).number;
    let undo = t.stage.undo(edit, agent(When::AtBar(7))).unwrap().number;
    let back = t.stage.undo(undo, agent(When::AtBar(6))).unwrap().number;
    t.stage.cancel(back, by("person")).unwrap();
    assert_eq!(listed(&t), [(edit, Some(undo)), (undo, None)]);
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(6 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()));
}

/// The undo can't put the note back while it's still there, so it's held until the removal's bar.
#[test]
fn a_removal_undone_in_time_is_never_heard_though_its_undo_is_held() {
    let mut t = tried();
    t.stage.play_to(100);
    let remove = vec![Step::Remove(t.notes[0])];
    let gone = t.stage.edit(remove, agent(When::AtBar(5)));
    let gone = gone.unwrap().unwrap().number;
    let back = t.stage.undo(gone, agent(When::AtBar(4))).unwrap().number;
    let before = t.stage.sound().clone();
    let both = [(gone, Some(back)), (back, None)];
    assert_eq!(listed(&t), both);
    assert_eq!(t.stage.play_to(3 * SAMPLES + 100), []);
    let held = |t: &Tried| t.stage.waiting().iter().any(|line| line.held);
    assert!(held(&t));
    assert_eq!(listed(&t), both, "what it waits for isn't worked out yet");
    finish(&mut t.stage);
    assert_eq!(listed(&t), both);
    t.stage.play_to(4 * SAMPLES - 100);
    finish(&mut t.stage);
    assert!(held(&t));
    assert_eq!(listed(&t), both);
    let landed = t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!((landed.len(), &landed[0].facts), (1, &vec![]));
    assert!(before == *t.stage.sound() && t.stage.waiting().is_empty());
}

/// An undo of two removals waits for the last of them, so the first is heard until then.
#[test]
fn a_removal_is_heard_if_its_undo_waits_for_a_later_one() {
    let mut t = tried();
    t.stage.play_to(100);
    let [first, second] = [(0, 5), (1, 6)].map(|(note, bar)| {
        let ask = Ask {
            group: Some("both".into()),
            ..agent(When::AtBar(bar))
        };
        let asked = t.stage.edit(vec![Step::Remove(t.notes[note])], ask);
        asked.unwrap().unwrap().number
    });
    let undo = t.stage.undo(second, agent(When::AtBar(4))).unwrap().number;
    assert_eq!(t.stage.song().change(undo).unwrap().undoes.len(), 2);
    let all = [(first, Some(undo)), (second, Some(undo)), (undo, None)];
    assert_eq!(listed(&t), all);
    t.stage.play_to(3 * SAMPLES + 100);
    assert_eq!(listed(&t), all, "what it waits for isn't worked out yet");
    finish(&mut t.stage);
    assert_eq!(listed(&t), all);
    t.stage.play_to(4 * SAMPLES + 100);
    assert!(t.stage.sound().get(t.notes[0]).is_none(), "it's heard");
    finish(&mut t.stage);
    assert_eq!(listed(&t), [(second, Some(undo)), (undo, None)]);
    t.stage.play_to(5 * SAMPLES + 100);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// The note is new, so neither what's set on it nor taking that back can land before it does.
#[test]
fn what_is_undone_on_something_still_to_come_is_not_heard() {
    for bar in [5, 4] {
        let mut t = tried();
        t.stage.play_to(100);
        let clip = t.stage.sound().value(t.notes[0], "in").unwrap();
        let clip = clip.id().unwrap();
        let id = t.stage.make_steps(|song| song.new_id(Kind::Note));
        let make = vec![Step::make(id, note(clip, 1_920))];
        let make = t.stage.edit(make, agent(When::AtBar(5)));
        let make = make.unwrap().unwrap().number;
        let louder = vec![Step::set(id, "vel", 120i64)];
        let louder = t.stage.edit(louder, agent(When::AtBar(bar)));
        let louder = louder.unwrap().unwrap().number;
        let undo = t.stage.undo(louder, agent(When::AtBar(4))).unwrap().number;
        let all = [(make, None), (louder, Some(undo)), (undo, None)];
        assert_eq!(listed(&t), all, "for bar {bar}");
        assert_eq!(t.stage.play_to(3 * SAMPLES + 100), []);
        assert_eq!(listed(&t), all, "not worked out yet, for bar {bar}");
        finish(&mut t.stage);
        assert_eq!(listed(&t), all, "for bar {bar}");
        t.stage.play_to(4 * SAMPLES + 100);
        assert_eq!(t.stage.sound().value(id, "vel"), Some(100i64.into()));
        assert_eq!(t.stage.waiting(), []);
    }
}

/// The undo sets something back to what only comes at bar 9, so it waits, and the edit is heard until then.
#[test]
fn an_edit_is_heard_if_its_undo_waits_for_something_new() {
    let mut t = tried();
    t.stage.play_to(100);
    let old = t.stage.sound().value(t.beat, "row").unwrap();
    let row = t.stage.make_steps(|song| song.new_id(Kind::Row));
    let steps = vec![
        Step::make(row, [("name", "Two".into()), ("order", 2.0.into())]),
        Step::set(t.beat, "row", row),
        Step::set(t.notes[0], "vel", 120i64),
    ];
    let make = t.stage.edit(steps, agent(When::AtBar(9)));
    let make = make.unwrap().unwrap().number;
    let steps = vec![
        Step::set(t.beat, "row", old),
        Step::set(t.level, "set.level", -3.0),
    ];
    let edit = t.stage.edit(steps, agent(When::AtBar(5)));
    let edit = edit.unwrap().unwrap().number;
    let undo = t.stage.undo(edit, agent(When::Bar)).unwrap().number;
    let all = [(make, None), (edit, Some(undo)), (undo, None)];
    assert_eq!(listed(&t), all);
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()));
}

/// As above with two removals, but the notes themselves are still to come.
#[test]
fn a_removal_of_something_still_to_come_is_heard_until_its_undo_lands() {
    let mut t = tried();
    t.stage.play_to(100);
    let clip = t.stage.sound().value(t.notes[0], "in").unwrap();
    let clip = clip.id().unwrap();
    let notes = [0, 1].map(|_| t.stage.make_steps(|song| song.new_id(Kind::Note)));
    let make = vec![
        Step::make(notes[0], note(clip, 1_920)),
        Step::make(notes[1], note(clip, 2_880)),
    ];
    let make = t.stage.edit(make, agent(When::AtBar(4)));
    let make = make.unwrap().unwrap().number;
    let [first, second] = [(0, 6), (1, 7)].map(|(note, bar)| {
        let ask = Ask {
            group: Some("both".into()),
            ..agent(When::AtBar(bar))
        };
        let asked = t.stage.edit(vec![Step::Remove(notes[note])], ask);
        asked.unwrap().unwrap().number
    });
    let undo = t.stage.undo(second, agent(When::AtBar(5))).unwrap().number;
    let all = [
        (make, None),
        (first, Some(undo)),
        (second, Some(undo)),
        (undo, None),
    ];
    assert_eq!(listed(&t), all);
    t.stage.play_to(5 * SAMPLES + 100);
    assert!(t.stage.sound().get(notes[0]).is_none(), "it's heard");
    t.stage.play_to(6 * SAMPLES + 100);
    assert!(t.stage.sound() == t.stage.song().records());
}

impl Tried {
    /// Another clip of a bar with a note in it, from this bar on.
    fn another_clip(&mut self, bar: i64) -> Id {
        let (clip, inside) = self
            .stage
            .make_steps(|song| (song.new_id(Kind::Clip), song.new_id(Kind::Note)));
        let fields = [
            ("in", self.track.into()),
            ("name", "Other".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time((bar - 1) * BAR)),
            ("for", time(BAR)),
        ];
        let steps = vec![Step::make(clip, fields), Step::make(inside, note(clip, 0))];
        self.stage.edit(steps, person()).unwrap();
        clip
    }

    fn agents(&mut self, steps: Vec<Step>, ask: Ask) -> u64 {
        self.stage.edit(steps, ask).unwrap().unwrap().number
    }

    fn line(&self) -> Id {
        let clip = self.stage.sound().value(self.notes[0], "in");
        clip.unwrap().id().unwrap()
    }
}

/// The undo puts a clip back to where another still is, until bar 9.
#[test]
fn an_edit_is_heard_if_its_undo_has_to_wait_for_room() {
    let mut t = tried();
    t.stage.play_to(100);
    let (clip, other) = (t.line(), t.another_clip(17));
    let to = |clip, bar: i64| Step::set(clip, "at", time((bar - 1) * BAR));
    let swap = vec![to(other, 25), to(clip, 17)];
    let swap = t.agents(swap, agent(When::AtBar(9)));
    let edit = vec![to(clip, 33), Step::set(t.level, "set.level", -3.0)];
    let edit = t.agents(edit, agent(When::AtBar(5)));
    let undo = t.stage.undo(edit, agent(When::Bar)).unwrap().number;
    let all = [(swap, None), (edit, Some(undo)), (undo, None)];
    assert_eq!(listed(&t), all);
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()));
    assert!(t.stage.sound() == t.stage.song().records());
}

/// The clip is where the undo puts it, so nothing seems to be in the way yet. But older changes take it away and bring it
/// back later, and another clip is there in between.
#[test]
fn an_edit_undone_in_time_is_never_heard_though_older_ones_take_the_room() {
    let mut t = tried();
    t.stage.play_to(100);
    let (clip, other) = (t.line(), t.another_clip(33));
    let to = |clip, bar: i64| Step::set(clip, "at", time((bar - 1) * BAR));
    t.agents(vec![to(clip, 17)], person());
    // The level is only so that nobody finds these silent, and they wait for their bars.
    let and = |step, level: f64| vec![step, Step::set(t.level, "set.level", level)];
    let steps = [
        (and(to(clip, 25), -1.0), 2),
        (and(to(other, 17), -2.0), 3),
        (
            vec![
                to(other, 33),
                to(clip, 17),
                Step::set(t.level, "set.level", 0.0),
            ],
            9,
        ),
        (and(to(clip, 41), -3.0), 7),
    ];
    let [away, takes, swap, edit] =
        steps.map(|(steps, bar)| t.agents(steps, agent(When::AtBar(bar))));
    t.stage.undo(edit, agent(When::AtBar(5))).unwrap();
    assert_eq!(listed(&t), [(away, None), (takes, None), (swap, None)]);
    t.stage.play_to(6 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-2.0).into()), "not the one undone");
    t.stage.play_to(8 * SAMPLES + 100);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// Both are for bar 5. A new signature lands first, with two beats in a bar. Then bar 5 is on beat 8, and the undo, which
/// waits for four more bars, is on beat 10.
#[test]
fn an_edit_is_heard_if_a_new_signature_moves_its_bar_before_its_undo() {
    let mut t = tried();
    t.stage.play_to(100);
    let edit = t.turn(-3.0, agent(When::AtBar(5))).number;
    t.stage.undo(edit, agent(When::FourBars)).unwrap();
    let shorter = Step::set(Id::new(Kind::Signature, 2), "top", 2i64);
    let shorter = t.agents(vec![shorter], agent(When::Bar));
    // It's heard: from beat 8 until the undo.
    let landed = t.stage.play_to(2 * SAMPLES + 1);
    let numbers: Vec<_> = landed.iter().flat_map(|one| one.edits.clone()).collect();
    assert_eq!(numbers, [shorter, edit]);
    assert_eq!(t.sounding(), Some((-3.0).into()));
}

/// The launched clip's loop gets shorter. That moves nothing yet, but a new tempo does: then it comes back to its start before
/// the undo's bar.
#[test]
fn an_edit_is_heard_if_a_new_tempo_moves_the_end_of_its_loop_before_its_undo() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let began = Ticks(2 * BAR);
    t.stage.plays_on(t.track, t.launched(t.line(), began));
    let note = t.notes[0];
    let louder = vec![Step::set(note, "vel", 120i64)];
    let edit = t.agents(louder, agent(When::Loop));
    t.stage.undo(edit, agent(When::Bar)).unwrap();
    let clip = t.line();
    let shorter = vec![Step::set(clip, "loop", time(960))];
    let shorter = t.stage.edit(shorter, person()).unwrap().unwrap();
    assert!(shorter.landed.is_some());
    let slower = Step::set(Id::new(Kind::Tempo, 1), "bpm", 60.0);
    let slower = t.agents(vec![slower], agent(When::Beat));
    // It's heard: from the next beat until the bar.
    let was = t.stage.sound().value(note, "vel");
    let landed = t.stage.play_to(2 * SAMPLES + 24_001);
    let numbers: Vec<_> = landed.iter().flat_map(|one| one.edits.clone()).collect();
    assert_eq!(numbers, [slower, edit]);
    assert_ne!(t.stage.sound().value(note, "vel"), was);
}

/// Part of the group has landed, and another clip has taken the place it left, until bar 9.
#[test]
fn the_rest_of_a_group_is_heard_if_its_undo_has_to_wait_for_room() {
    let mut t = tried();
    t.stage.play_to(100);
    let clip = t.line();
    let to = |clip, bar: i64| Step::set(clip, "at", time((bar - 1) * BAR));
    let group = |bar| Ask {
        group: Some("both".into()),
        ..agent(When::AtBar(bar))
    };
    let moved = t.agents(vec![to(clip, 33)], group(2));
    let quieter = vec![Step::set(t.level, "set.level", -3.0)];
    let quieter = t.agents(quieter, group(7));
    t.stage.play_to(SAMPLES + 100);
    let other = t.another_clip(3);
    let away = t.agents(vec![to(other, 25)], agent(When::AtBar(9)));
    t.stage.play_to(2 * SAMPLES + 100);
    let undo = t.stage.undo(quieter, agent(When::AtBar(5))).unwrap();
    let undo = undo.number;
    let undoes = &t.stage.song().change(undo).unwrap().undoes;
    assert!(undoes.contains(&moved) && undoes.len() == 2);
    let all = [(quieter, Some(undo)), (away, None), (undo, None)];
    assert_eq!(listed(&t), all);
    t.stage.play_to(6 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()));
    t.stage.play_to(8 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some(0.0.into()));
    assert!(t.stage.sound() == t.stage.song().records());
}

/// As above, but the undo can't even be tried yet: it also sets something on a note that comes at bar 5.
#[test]
fn an_edit_is_heard_if_its_undo_waits_for_something_new_and_for_room() {
    let mut t = tried();
    t.stage.play_to(100);
    let clip = t.line();
    let to = |clip, bar: i64| Step::set(clip, "at", time((bar - 1) * BAR));
    let group = |bar| Ask {
        group: Some("both".into()),
        ..agent(When::AtBar(bar))
    };
    t.agents(vec![to(clip, 33)], group(2));
    t.stage.play_to(SAMPLES + 100);
    let other = t.another_clip(3);
    let new = t.stage.make_steps(|song| song.new_id(Kind::Note));
    let make = vec![Step::make(new, note(other, 960))];
    let make = t.agents(make, agent(When::AtBar(5)));
    let away = t.agents(vec![to(other, 25)], agent(When::AtBar(9)));
    let edit = vec![
        Step::set(new, "vel", 120i64),
        Step::set(t.level, "set.level", -3.0),
    ];
    let edit = t.agents(edit, group(7));
    let undo = t.stage.undo(edit, agent(When::AtBar(4))).unwrap().number;
    let all = [(make, None), (away, None), (edit, Some(undo)), (undo, None)];
    assert_eq!(listed(&t), all);
    t.stage.play_to(6 * SAMPLES + 100);
    assert_eq!(t.sounding(), Some((-3.0).into()), "it's heard");
    t.stage.play_to(8 * SAMPLES + 100);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn an_undo_and_a_redo_of_it_in_time_come_to_nothing() {
    let mut t = tried();
    t.stage.play_to(100);
    let edit = t.turn(-3.0, person()).number;
    assert_eq!(t.sounding(), Some((-3.0).into()));
    // What's sounding is undone, and brought back before that's heard.
    let undo = t.stage.undo(edit, agent(When::AtBar(5))).unwrap().number;
    assert_eq!(listed(&t), [(undo, None)]);
    let back = t.stage.undo(undo, agent(When::Bar)).unwrap().number;
    assert_eq!(listed(&t), [(undo, Some(back)), (back, None)]);
    for landed in t.stage.play_to(5 * SAMPLES) {
        assert_eq!(landed.facts, []);
    }
}

/// The song has it, so it still lands on its bar, and nothing is different then.
#[test]
fn an_edit_that_is_brought_back_at_once_has_nothing_left_to_do() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 100);
    let louder = vec![Step::set(t.notes[1], "vel", 120i64)];
    let edit = t.stage.edit(louder, agent(When::AtBar(5)));
    let edit = edit.unwrap().unwrap().number;
    let undo = t.stage.undo(edit, agent(When::Bar)).unwrap().number;
    assert!(!t.stage.is_settled(edit) && !t.stage.is_settled(undo));
    t.stage.undo(undo, person()).unwrap();
    let vel = t.stage.sound().value(t.notes[1], "vel");
    assert_eq!(vel, Some(120i64.into()));
    assert!(t.stage.is_settled(edit) && t.stage.is_settled(undo));
    let before = t.stage.sound().clone();
    t.stage.play_to(5 * SAMPLES);
    assert!(before == *t.stage.sound() && t.stage.waiting().is_empty());
}

#[test]
fn an_edit_is_settled_once_everything_in_it_is() {
    let mut t = tried();
    t.stage.play_to(100);
    let steps = vec![
        Step::set(t.level, "set.level", -3.0),
        Step::set(t.notes[0], "vel", 120i64),
    ];
    let edit = t.stage.edit(steps, agent(When::AtBar(5)));
    let edit = edit.unwrap().unwrap().number;
    // A person turns the same knob.
    t.turn(-9.0, person());
    assert_eq!(t.sounding(), Some((-9.0).into()));
    assert!(!t.stage.is_settled(edit), "the note is still to come");
    let louder = vec![Step::set(t.notes[0], "vel", 90i64)];
    t.stage.edit(louder, person()).unwrap();
    assert!(t.stage.is_settled(edit), "a person has set the note since");
    let cue = t.stage.cue(
        "stop",
        vec![Act::Silence { track: t.track }],
        agent(When::AtBar(5)),
    );
    assert!(!t.stage.is_settled(cue.unwrap().number));
}

#[test]
fn an_undo_of_a_group_is_listed_though_part_of_it_has_landed() {
    let mut t = tried();
    t.stage.play_to(100);
    let group = |when| Ask {
        group: Some("both".into()),
        ..agent(when)
    };
    t.turn(-3.0, group(When::Bar));
    let steps = vec![Step::set(t.notes[0], "vel", 120i64)];
    let second = t.stage.edit(steps, group(When::AtBar(6)));
    let second = second.unwrap().unwrap().number;
    t.stage.play_to(SAMPLES + 100);
    // It takes back both, and only the second is still waiting.
    let undo = t.stage.undo(second, agent(When::Bar)).unwrap().number;
    assert_eq!(t.stage.song().change(undo).unwrap().undoes.len(), 2);
    assert_eq!(listed(&t), [(second, Some(undo)), (undo, None)]);
}

#[test]
fn an_edit_that_waits_for_a_recording_may_be_heard_before_it_is_undone() {
    let mut t = tried();
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    let made = t.stage.edit(vec![Step::make(tape, fields)], person());
    made.unwrap();
    t.stage.play_to(100);
    let (kick, make) = sample(&mut t, "kick.wav");
    let steps = vec![make, Step::set(tape, "set.reel", kick)];
    let edit = t.stage.edit(steps, agent(When::Bar));
    let edit = edit.unwrap().unwrap().number;
    t.stage.play_to(SAMPLES + 100);
    let undo = t.stage.undo(edit, agent(When::AtBar(9))).unwrap().number;
    let both = [(edit, Some(undo)), (undo, None)];
    assert_eq!(listed(&t), both);
    // And so it is: the recording is there long before bar 9.
    t.stage.loaded(&["kick.wav"]);
    assert_eq!(listed(&t), both);
    let landed = t.stage.play_to(2 * SAMPLES + 100);
    assert_eq!(landed[0].edits, [edit]);
}

/// The random sessions once said that the second could do without the first (#489): the test took 6 for 6.0.
#[test]
fn a_point_waits_for_the_setting_its_value_is_for() {
    let mut t = tried();
    let ids = [Kind::Node, Kind::Curve, Kind::Point];
    let [node, curve, point] = ids.map(|kind| t.stage.make_steps(|song| song.new_id(kind)));
    let wobbler = [
        ("in", t.track.into()),
        ("is", "wobbler".into()),
        ("name", "Wobble".into()),
        ("on", true.into()),
    ];
    let speed = [("node", node.into()), ("setting", "speed".into())];
    let first = [
        ("in", curve.into()),
        ("at", time(0)),
        ("value", 5.0.into()),
        ("then", "hold".into()),
    ];
    let steps = vec![
        Step::make(node, wobbler),
        Step::make(curve, speed),
        Step::make(point, first),
    ];
    let made = t.stage.edit(steps, person()).unwrap().unwrap();
    assert!(made.waiting.is_none());
    // Or the start of the song would be the next bar.
    t.stage.play_to(32);
    // `speed` is a number and `count` a whole one.
    let count = vec![
        Step::set(curve, "setting", "count"),
        Step::set(point, "value", 5i64),
    ];
    let count = t.stage.edit(count, agent(When::Bar)).unwrap().unwrap();
    let six = vec![Step::set(point, "value", 6i64)];
    let six = t.stage.edit(six, agent(When::Now)).unwrap().unwrap();
    let line = t.waiting(&six);
    assert!(line.held);
    assert_eq!(line.needs, [count.number]);

    // What the sessions compare with says so too.
    let start = Song::new(all_nodes()).records().clone();
    let mut alone = plain(t.stage.sound());
    assert_eq!(check(&alone, &start), Ok(()));
    let value = alone.get_mut(&point).unwrap();
    value.insert("value".into(), 6i64.into());
    assert!(check(&alone, &start).is_err());

    let landed = t.stage.play_to(SAMPLES + 32);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].edits, [count.number, six.number]);
    assert_eq!(check(&plain(t.stage.sound()), &start), Ok(()));
}

/// A node that's called Sway and can be swapped, and what sets its depth. `wobbler` has a depth too.
fn swapped() -> (Tried, Id, impl Fn(f64) -> Vec<Step>) {
    // `dim` has a depth too, in another unit.
    let number = |low, high| Hold::Number { low, high };
    let depth = setting("depth", number(-60.0, 60.0), 0.0, Some(number(-60.0, 60.0)));
    let dim = NodeInfo {
        id: "dim",
        settings: vec![in_unit("dB", "dB", depth)],
        ..NodeInfo::default()
    };
    let mut t = tried_with(Arc::new(with_tracks(vec![dim])));
    let node = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let sway = [
        ("in", t.track.into()),
        ("is", "sway".into()),
        ("name", "Sway".into()),
        ("on", true.into()),
    ];
    let made = t.stage.edit(vec![Step::make(node, sway)], person());
    assert!(made.unwrap().unwrap().waiting.is_none());
    t.stage.play_to(32);
    (t, node, move |to| vec![Step::set(node, "set.depth", to)])
}

#[test]
fn a_setting_waits_for_the_swap_it_was_made_after() {
    let (mut t, node, depth) = swapped();
    let is = |stage: &Stage| stage.sound().value(node, "is");
    let sounding = |stage: &Stage| stage.sound().value(node, "set.depth");

    // Made before the swap, so it's for what's there, and doesn't wait.
    let before = t
        .stage
        .edit(depth(10.0), agent(When::Now))
        .unwrap()
        .unwrap();
    assert!(before.waiting.is_none());
    let swap = vec![Step::set(node, "is", "wobbler")];
    let swap = t.stage.edit(swap, agent(When::Bar)).unwrap().unwrap();
    let after = t
        .stage
        .edit(depth(20.0), agent(When::Now))
        .unwrap()
        .unwrap();
    assert_eq!(t.waiting(&after).needs, [swap.number]);
    assert_eq!(sounding(&t.stage), Some(10.0.into()));

    // A person's never waits, so the swap comes with it.
    let mut now = t.stage.clone();
    let persons = now.edit(depth(30.0), person()).unwrap().unwrap();
    assert!(persons.waiting.is_none());
    assert_eq!(is(&now), Some("wobbler".into()));
    assert_eq!(sounding(&now), Some(30.0.into()));

    let landed = t.stage.play_to(SAMPLES + 32);
    assert_eq!(landed[0].edits, [swap.number, after.number]);
    assert_eq!(sounding(&t.stage), Some(20.0.into()));
}

/// What moves or sets the depth of a node, and what says how much, as asked for after a swap of that node. It could mean something
/// else there.
#[test]
fn what_is_for_a_swapped_node_waits_for_the_swap() {
    type Makes = fn(&mut Song, Id, Id) -> Vec<Step>;
    let cable: Makes = |song, node, hand| {
        let fields = [
            ("from", hand.into()),
            ("to", node.into()),
            ("into", "depth".into()),
            ("amount", 90.0.into()),
        ];
        vec![Step::make(song.new_id(Kind::Cable), fields)]
    };
    let curve: Makes = |song, node, _| {
        let curve = song.new_id(Kind::Curve);
        let of_point = [
            ("in", curve.into()),
            ("at", time(0)),
            ("value", 90.0.into()),
            ("then", "hold".into()),
        ];
        let of_curve = [("node", node.into()), ("setting", "depth".into())];
        let point = Step::make(song.new_id(Kind::Point), of_point);
        vec![Step::make(curve, of_curve), point]
    };
    let player: Makes = |song, node, _| {
        let fields = [
            ("name", "Mover".into()),
            ("on", node.into()),
            ("setting", "depth".into()),
            ("code", "// 90".into()),
            ("seed", 7i64.into()),
            ("by", "Agent".into()),
        ];
        vec![Step::make(song.new_id(Kind::Player), fields)]
    };
    // Each is made, or was there before the swap and is changed: the thing itself, and the point for a curve.
    let all = [
        (cable, "amount", Value::from(20.0)),
        (curve, "value", 20.0.into()),
        (player, "code", "// 20".into()),
    ];
    for (makes, field, to) in all {
        for was_there in [false, true] {
            let (mut t, node, _) = swapped();
            let hand = t.stage.make_steps(|song| song.new_id(Kind::Node));
            let of_hand = [
                ("in", t.track.into()),
                ("is", "hand".into()),
                ("name", "Hand".into()),
                ("on", true.into()),
            ];
            t.stage
                .edit(vec![Step::make(hand, of_hand)], person())
                .unwrap();
            let makes = t.stage.make_steps(|song| makes(song, node, hand));
            let mut steps = makes;
            let Some(Step::Make { id: last, .. }) = steps.last().cloned() else {
                unreachable!()
            };
            if was_there {
                let there = t.stage.edit(steps, person()).unwrap().unwrap();
                assert!(there.waiting.is_none());
                steps = vec![Step::set(last, field, to.clone())];
            }
            let swap = vec![Step::set(node, "is", "wobbler")];
            let swap = t.stage.edit(swap, agent(When::AtBar(3))).unwrap().unwrap();
            let before = plain(t.stage.sound());

            // A person's never waits, so the swap comes with it.
            let mut now = t.stage.clone();
            let persons = now.edit(steps.clone(), person()).unwrap().unwrap();
            let landed = persons.landed.expect("a person's lands").edits;
            assert_eq!(landed, [swap.number, persons.number], "{field} {was_there}");

            let after = agent(When::Now);
            let after = t.stage.edit(steps, after).unwrap().unwrap();
            assert_eq!(
                t.waiting(&after).needs,
                [swap.number],
                "{field} {was_there}"
            );
            t.stage.play_to(SAMPLES + 32);
            assert_eq!(plain(t.stage.sound()), before, "{field} {was_there}");

            // Taken back, the swap is still never heard, and what was for it isn't left waiting for ever.
            let mut without = t.stage.clone();
            without.cancel(swap.number, by("agent")).unwrap();
            without.play_to(2 * SAMPLES + 32);
            assert_eq!(without.waiting(), []);
            assert!(without.sound() == without.song().records());

            let landed = t.stage.play_to(2 * SAMPLES + 32);
            assert_eq!(landed[0].edits, [swap.number, after.number]);
            assert!(t.stage.sound() == t.stage.song().records());
        }
    }
}

/// The first swap clears a depth that the third node would have, and it still waits.
#[test]
fn a_second_swap_brings_the_first_with_it() {
    let (mut t, node, depth) = swapped();
    t.stage.edit(depth(10.0), person()).unwrap();
    // `knob` has no depth.
    let knob = vec![
        Step::set(node, "is", "knob"),
        Step::clear(node, "set.depth"),
    ];
    let knob = t.stage.edit(knob, agent(When::Bar)).unwrap().unwrap();
    let swap = vec![Step::set(node, "is", "wobbler")];
    let swap = t.stage.edit(swap, person()).unwrap().unwrap();
    assert_eq!(swap.landed.unwrap().edits, [knob.number, swap.number]);
    assert_eq!(t.stage.sound().value(node, "set.depth"), Some(20.0.into()));
    assert!(t.stage.sound() == t.stage.song().records());
}

/// Both the removal and its undo still wait, so what sounds is the node as it was before the swap. It comes back as the new one.
#[test]
fn a_node_that_comes_back_is_still_what_the_swap_made_it() {
    let (mut t, node, _) = swapped();
    let later = || agent(When::AtBar(3));
    let swap = vec![Step::set(node, "is", "wobbler")];
    t.stage.edit(swap, later()).unwrap();
    let gone = t.stage.edit(vec![Step::Remove(node)], later());
    let gone = gone.unwrap().unwrap();
    t.stage.undo(gone.number, later()).unwrap();
    let curve = t.stage.make_steps(|song| song.new_id(Kind::Curve));
    let fields = [("node", node.into()), ("setting", "depth".into())];
    let curve = vec![Step::make(curve, fields)];
    let curve = t.stage.edit(curve, person()).unwrap().unwrap();
    assert!(curve.waiting.is_none());
    assert_eq!(t.stage.sound().value(node, "is"), Some("wobbler".into()));
}

/// As session 3043360 found (#1146). Taking a setting away looks like any other number, and those let nothing else land.
#[test]
fn a_swap_lands_with_what_takes_away_the_setting_in_its_way() {
    let (mut t, node, depth) = swapped();
    t.stage.edit(depth(10.0), person()).unwrap();
    let clear = vec![Step::clear(node, "set.depth")];
    let clear = t.stage.edit(clear, agent(When::Bar)).unwrap().unwrap();
    // `knob` has no depth.
    let swap = vec![Step::set(node, "is", "knob")];
    let swap = t.stage.edit(swap, agent(When::Now)).unwrap().unwrap();
    assert_eq!(t.waiting(&swap).needs, [clear.number]);
    t.stage.play_to(SAMPLES + 32);
    assert_eq!(t.stage.sound().value(node, "is"), Some("knob".into()));
    assert_eq!(t.stage.waiting(), []);
}

#[test]
fn an_undo_of_a_swap_does_not_wait_for_it() {
    let (mut t, node, depth) = swapped();
    t.stage.edit(depth(10.0), person()).unwrap();
    // `knob` has no depth, so that goes, and the undo puts it back before it says what the node is.
    let knob = vec![
        Step::set(node, "is", "knob"),
        Step::clear(node, "set.depth"),
    ];
    let knob = t.stage.edit(knob, agent(When::AtBar(4))).unwrap().unwrap();
    let undo = t.stage.undo(knob.number, person()).unwrap();
    assert_eq!(undo.landed.unwrap().edits, [undo.number]);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// #1522: the first swap clears what the second node has no use for, and the undo of the second makes it the first one's node again.
#[test]
fn an_undo_of_a_second_swap_brings_the_first_with_it() {
    let (mut t, node, depth) = swapped();
    t.stage.edit(depth(10.0), person()).unwrap();
    let to_dim = vec![Step::set(node, "is", "dim"), Step::clear(node, "set.depth")];
    let first = t.stage.edit(to_dim, agent(When::AtBar(4)));
    let first = first.unwrap().unwrap();
    let second = vec![Step::set(node, "is", "wobbler")];
    let second = t.stage.edit(second, agent(When::AtBar(3)));
    let second = second.unwrap().unwrap();
    let heard = plain(t.stage.sound());

    let mut undone = t.stage.clone();
    let undo = undone.undo(second.number, person()).unwrap();
    assert_eq!(undo.landed.unwrap().edits, [first.number, undo.number]);
    assert!(undone.sound() == undone.song().records());

    // Cancelled and brought back, the second needs the first as before.
    let cancelled = t.stage.cancel(second.number, by("agent")).unwrap();
    let back = agent(When::Now);
    t.stage.undo(cancelled.undo.unwrap(), back).unwrap();
    t.stage.play_to(2 * SAMPLES + 32);
    assert_eq!(plain(t.stage.sound()), heard);
    t.stage.play_to(3 * SAMPLES + 32);
    assert_eq!(t.stage.waiting(), []);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// Or what's made for that node later would wait for ever.
#[test]
fn nothing_waits_for_a_swap_that_was_cancelled_with_the_removal_after_it() {
    let (mut t, node, depth) = swapped();
    let both = vec![Step::set(node, "is", "wobbler"), Step::Remove(node)];
    let both = t.stage.edit(both, agent(When::AtBar(3))).unwrap().unwrap();
    t.stage.cancel(both.number, by("agent")).unwrap();
    assert_eq!(t.stage.waiting(), []);
    let set = t.stage.edit(depth(20.0), person()).unwrap().unwrap();
    assert!(set.waiting.is_none());
    assert_eq!(t.stage.sound().value(node, "set.depth"), Some(20.0.into()));
}

/// The song has a test for all that can be made for a node.
#[test]
fn a_swap_that_waits_stays_if_a_cable_was_made_for_the_new_node_in_another_unit() {
    let (mut t, node, _) = swapped();
    let swap = vec![Step::set(node, "is", "dim")];
    let swap = t.stage.edit(swap, agent(When::AtBar(3))).unwrap().unwrap();
    let [hand, cable] = [Kind::Node, Kind::Cable].map(|k| t.stage.make_steps(|s| s.new_id(k)));
    let of_hand = [
        ("in", t.track.into()),
        ("is", "hand".into()),
        ("name", "Hand".into()),
        ("on", true.into()),
    ];
    let ends = [
        ("from", hand.into()),
        ("to", node.into()),
        ("into", "depth".into()),
        ("amount", 36.0.into()),
    ];
    let cabled = vec![Step::make(hand, of_hand), Step::make(cable, ends)];
    let cabled = t.stage.edit(cabled, agent(When::Now)).unwrap().unwrap();
    assert_eq!(t.waiting(&cabled).needs, [swap.number]);

    for undoes in [false, true] {
        let no = match undoes {
            true => t.stage.undo(swap.number, person()).map(drop),
            false => t.stage.cancel(swap.number, by("agent")).map(drop),
        };
        let no = no.unwrap_err().to_string();
        assert!(
            no.contains(&format!("change {} first", cabled.number)),
            "{no}"
        );
    }
    t.stage.cancel(cabled.number, by("agent")).unwrap();
    t.stage.cancel(swap.number, by("agent")).unwrap();
    assert_eq!(t.stage.waiting(), []);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn nothing_waits_for_a_swap_that_was_taken_back() {
    let (mut t, node, depth) = swapped();
    let swap = vec![Step::set(node, "is", "wobbler")];
    let ask = || agent(When::AtBar(4));
    let first = t.stage.edit(swap.clone(), ask()).unwrap().unwrap();
    t.stage.cancel(first.number, by("agent")).unwrap();
    assert_eq!(t.stage.waiting(), []);
    let set = t
        .stage
        .edit(depth(20.0), agent(When::Now))
        .unwrap()
        .unwrap();
    assert!(set.waiting.is_none());

    // With a setting made since, the two stay and land together, so that the setting isn't left waiting for ever.
    let second = t.stage.edit(swap, ask()).unwrap().unwrap();
    t.stage.edit(depth(30.0), agent(When::Now)).unwrap();
    t.stage.cancel(second.number, by("agent")).unwrap();
    t.stage.play_to(4 * SAMPLES);
    assert_eq!(t.stage.waiting(), []);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// Both wait for the swap, so they land together, and nobody hears the first.
#[test]
fn a_setting_undone_before_the_swap_it_waits_for_is_never_heard() {
    let (mut t, node, depth) = swapped();
    let swap = vec![Step::set(node, "is", "wobbler")];
    t.stage.edit(swap, agent(When::AtBar(4))).unwrap();
    let set = t
        .stage
        .edit(depth(20.0), agent(When::Bar))
        .unwrap()
        .unwrap();
    let undo = t.stage.undo(set.number, agent(When::AtBar(3))).unwrap();
    let landed = t.stage.play_to(4 * SAMPLES);
    let with = |n: u64| landed.iter().position(|l| l.edits.contains(&n));
    assert_eq!(with(set.number), with(undo.number));
}

#[test]
fn an_edit_waits_for_the_copy_it_was_made_on() {
    let mut t = tried();
    t.stage.play_to(100);
    // A note is to go at bar 20 and come back. What's done to it next is for the note that came back.
    let remove = vec![Step::Remove(t.notes[0])];
    let gone = t.stage.edit(remove, agent(When::AtBar(20)));
    let gone = gone.unwrap().unwrap();
    let back = t.stage.undo(gone.number, agent(When::AtBar(20))).unwrap();
    let louder = vec![Step::set(t.notes[0], "vel", 120)];
    let louder = t.stage.edit(louder, agent(When::Bar)).unwrap().unwrap();
    assert_eq!(t.stage.play_to(5 * SAMPLES), []);
    assert_eq!(t.waiting(&louder).needs, [gone.number, back.number]);
}

#[test]
fn a_late_edit_that_also_needs_a_persons_still_waits_for_its_next_line() {
    let mut t = tried();
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    let made = t.stage.edit(vec![Step::make(tape, fields)], person());
    made.unwrap();
    t.stage.play_to(100);
    // The person brings in a recording that isn't loaded, and an agent plays it.
    let (kick, make) = sample(&mut t, "kick.wav");
    let brings = t.stage.edit(vec![make], person()).unwrap().unwrap();
    let plays = vec![Step::set(tape, "set.reel", kick)];
    let plays = t.stage.edit(plays, agent(When::Bar)).unwrap().unwrap();
    t.stage.play_to(SAMPLES + 1_000);
    let line = t.waiting(&plays);
    assert_eq!((line.held, line.needs), (true, vec![brings.number]));
    let landed = t.stage.loaded(&["kick.wav"]).unwrap();
    assert_eq!(landed.edits, [brings.number]);
    assert_eq!(t.lands(&plays), Some((2 * BAR, 2 * SAMPLES)));
    assert_eq!(t.stage.play_to(3 * SAMPLES)[0].edits, [plays.number]);
}

#[test]
fn many_held_edits_never_keep_a_person_from_what_can_land() {
    let mut t = tried();
    let mut steps = vec![];
    let tape = |t: &mut Tried, reel: Option<Id>| {
        let id = t.stage.make_steps(|song| song.new_id(Kind::Node));
        let fields = [
            ("in", t.track.into()),
            ("is", "tape".into()),
            ("name", "Tape".into()),
            ("on", true.into()),
        ];
        let reel = reel.map(|reel| ("set.reel", reel.into()));
        (id, Step::make(id, fields.into_iter().chain(reel)))
    };
    let mut tapes = vec![];
    for _ in 0..150 {
        let (id, make) = tape(&mut t, None);
        tapes.push(id);
        steps.push(make);
    }
    // Two clips that sound now, one after the other, and one that comes later.
    let clips = [(0, 1), (1, 1), (6, 2)].map(|(bar, long)| {
        let id = t.stage.make_steps(|song| song.new_id(Kind::Clip));
        let fields = [
            ("in", t.track.into()),
            ("name", "Clip".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time(bar * BAR)),
            ("for", time(long * BAR)),
        ];
        steps.push(Step::make(id, fields));
        id
    });
    t.stage.edit(steps, person()).unwrap();
    t.stage.play_to(100);

    // A new sampler plays a recording that isn't loaded, and so do 150 others.
    let asks = |t: &mut Tried, steps| {
        let ask = agent(When::FourBars);
        t.stage.edit(steps, ask).unwrap().unwrap().number
    };
    let (hat, make) = sample(&mut t, "hat.wav");
    asks(&mut t, vec![make]);
    let (new, make) = tape(&mut t, Some(hat));
    asks(&mut t, vec![make]);
    for tape in tapes {
        asks(&mut t, vec![Step::set(tape, "set.reel", hat)]);
    }
    // Two edits move the first clips away. Another renames one of those and the new sampler.
    let moves = |id, bar| vec![Step::set(id, "at", time(bar * BAR))];
    let first = asks(&mut t, moves(clips[0], 20));
    let second = asks(&mut t, moves(clips[1], 24));
    let names = [clips[0], new].map(|id| Step::set(id, "name", "Verse"));
    asks(&mut t, names.to_vec());
    // The person needs only the two.
    let mine = t.stage.edit(moves(clips[2], 0), person());
    let mine = mine.unwrap().unwrap();
    let together = [first, second, mine.number];
    assert_eq!(mine.landed.unwrap().edits, together);
}

#[test]
fn after_a_jump_loop_is_the_next_start_of_what_goes_round_there() {
    let mut t = tried();
    cued(&mut t, &[first_bars(4)], person());
    t.stage.play_to(2 * SAMPLES + 1_000);
    let asked = t.turn(-3.0, agent(When::Loop));
    assert_eq!(t.lands_after(&asked), 4.0);
    let now = t.stage.now().running.0;
    t.stage.jump(Ticks(3 * BAR + 100));
    let lands = |t: &Tried| t.waiting(&asked).lands.map(|at| (at.running.0, at.song.0));
    assert_eq!(lands(&t), Some((now + BAR - 100, 0)));
    // Right on their start it lands there and then.
    t.stage.jump(Ticks(0));
    assert_eq!(lands(&t), Some((now, 0)));
    // Outside them nothing goes round, and it had one bar line to go.
    t.stage.jump(Ticks(10 * BAR + 100));
    assert_eq!(lands(&t), Some((now + BAR - 100, 11 * BAR)));
}

/// An agent makes a clip in the grid with a recording that isn't loaded, or without one. For bar 9.
fn makes_a_clip(t: &mut Tried, file: Option<&str>) -> (Id, Asked) {
    let mut steps = vec![];
    if let Some(file) = file {
        let sample = t.stage.make_steps(|song| song.new_id(Kind::Sample));
        let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
        let fields = [
            ("name", file.into()),
            ("file", file.into()),
            ("rate", 48_000i64.into()),
            ("frames", 48_000i64.into()),
            ("channels", 2i64.into()),
        ];
        steps.push(Step::make(sample, fields));
        let fields: [(&str, Value); 5] = [
            ("in", t.track.into()),
            ("is", "tape".into()),
            ("name", "Tape".into()),
            ("on", true.into()),
            ("set.reel", sample.into()),
        ];
        steps.push(Step::make(tape, fields));
    }
    let [clip, row] = [Kind::Clip, Kind::Row].map(|kind| t.stage.make_steps(|s| s.new_id(kind)));
    let fields: [(&str, Value); 5] = [
        ("in", t.track.into()),
        ("name", "New".into()),
        ("loop", time(BAR)),
        ("from", time(0)),
        ("row", row.into()),
    ];
    steps.push(Step::make(
        row,
        [("name", "Two".into()), ("order", 2.0.into())],
    ));
    steps.push(Step::make(clip, fields));
    // Something that's heard, so it waits.
    steps.push(Step::set(t.level, "set.level", -5.0));
    let asked = t.stage.edit(steps, agent(When::AtBar(9)));
    (clip, asked.unwrap().unwrap())
}

#[test]
fn a_launch_lands_on_its_tick_and_the_latest_of_two_wins() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let silence = Act::Silence { track: t.track };
    let launch = Act::Launch { clip: t.beat };
    cued(&mut t, &[silence], agent(When::Bar));
    let last = cued(&mut t, std::slice::from_ref(&launch), agent(When::Bar));
    assert_eq!(t.plays(), (OnTrack::Timeline, false));
    let landed = t.stage.play_to(SAMPLES + 1);
    assert_eq!(landed[0].cues.last(), Some(&last.number));
    assert_eq!(landed[0].afresh, [t.track]);
    assert_eq!(landed[0].turn, None);
    assert_eq!(t.plays(), (t.launched(t.beat, Ticks(BAR)), false));
    // The same one again begins again.
    let again = cued(&mut t, &[launch], agent(When::Beat));
    let landed = t.stage.play_to(SAMPLES + 24_001);
    assert_eq!(
        (&landed[0].cues[..], &landed[0].afresh[..]),
        (&[again.number][..], &[t.track][..])
    );
    assert_eq!(t.plays().0, t.launched(t.beat, Ticks(BAR + 960)));
    // Giving it back twice changes nothing the second time.
    for afresh in [vec![t.track], vec![]] {
        let back = cued(&mut t, &[Act::Back { track: None }], agent(When::Now));
        assert_eq!(back.landed.unwrap().afresh, afresh);
    }
    assert_eq!(t.plays().0, OnTrack::Timeline);
}

/// As sessions 35940 and 3019952 found. The change that makes the clip again came forward only for a launch after its removal had
/// landed. For one at the same moment nobody looked, and it waited for nothing.
#[test]
fn a_launch_brings_back_a_clip_that_is_removed_at_that_moment() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let beat = t.beat;
    // Launched first, or nobody could hear the removal and it would land at once.
    let launch = cued(
        &mut t,
        &[Act::Launch { clip: beat }],
        person().at(When::Bar),
    );
    let gone = vec![Step::Remove(beat)];
    let gone = t.stage.edit(gone, agent(When::Bar)).unwrap().unwrap();
    let undo = t.stage.undo(gone.number, agent(When::AtBar(6))).unwrap();
    let landed = t.stage.play_to(SAMPLES + 1);
    assert_eq!(landed[0].edits, [gone.number, undo.number]);
    assert_eq!(landed[0].cues, [launch.number]);
    assert!(matches!(t.plays(), (OnTrack::Clip { clip, .. }, false) if clip == beat));
    assert!(t.stage.waiting().is_empty());
}

/// The running clock goes on over a jump, and a pause only stops it. A player that begins later counts from there.
#[test]
fn a_clip_plays_since_the_same_running_tick_wherever_the_song_goes() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let beat = t.beat;
    cued(&mut t, &[Act::Launch { clip: beat }], agent(When::Bar));
    t.stage.play_to(SAMPLES + 24_000);
    let since = |t: &Tried, player: i64| match t.stage.performed(Ticks(player)).tracks[&t.track] {
        translator::Plays::Clip { since, .. } => since.0,
        other => panic!("{other:?}"),
    };
    assert_eq!(since(&t, 0), BAR);
    t.stage.jump(Ticks(0));
    assert_eq!(since(&t, 0), BAR);
    let now = t.stage.now().running.0;
    assert_eq!(since(&t, now), -960, "before the player's start");
    t.stage.pause();
    t.stage.jump(Ticks(20 * BAR));
    t.stage.play();
    t.stage.play_to(SAMPLES + 48_000);
    assert_eq!(since(&t, now), -960);
    assert_eq!(t.stage.now().running.0, now + 960);
}

#[test]
fn launching_a_clip_that_still_waits_brings_all_of_that_change_forward() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let (clip, made) = makes_a_clip(&mut t, None);
    let launch = cued(&mut t, &[Act::Launch { clip }], agent(When::Bar));
    t.stage.take_news();
    let landed = t.stage.play_to(SAMPLES + 1);
    assert_eq!(landed[0].edits, [made.number]);
    assert_eq!(landed[0].cues, [launch.number]);
    assert_eq!(t.sounding(), Some((-5.0).into()));
    assert_eq!(t.plays(), (t.launched(clip, Ticks(BAR)), false));
    let because = launch.number;
    let told = News {
        to: by("agent").who,
        number: made.number,
        what: Told::CameForward { because },
    };
    assert_eq!(t.stage.take_news(), [told]);
}

#[test]
fn only_the_clip_whose_recording_is_loading_waits_for_it() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let (clip, made) = makes_a_clip(&mut t, Some("rain.wav"));
    let acts = [Act::Launch { clip: t.beat }, Act::Launch { clip }];
    let row = cued(&mut t, &acts, agent(When::Bar));
    let landed = t.stage.play_to(SAMPLES + 1);
    assert_eq!(landed[0].afresh, [t.track]);
    assert_eq!(
        (&landed[0].edits[..], &landed[0].cues[..]),
        (&[][..], &[][..])
    );
    let line = t.waiting(&row);
    assert!(line.held && line.needs == [made.number] && line.loading.len() == 1);
    // It gets a moment of its own, and brings that change along.
    t.stage.loaded(&["rain.wav"]);
    assert_eq!(t.lands(&row), Some((2 * BAR, 2 * SAMPLES)));
    let landed = t.stage.play_to(2 * SAMPLES + 1);
    assert_eq!(
        (&landed[0].edits[..], &landed[0].cues[..]),
        (&[made.number][..], &[row.number][..])
    );
    assert_eq!(t.plays().0, t.launched(clip, Ticks(2 * BAR)));
}

#[test]
fn a_launch_waits_for_play_and_one_whose_clip_is_gone_is_told() {
    let mut t = tried();
    t.stage.pause();
    let beat = t.beat;
    let launch = cued(&mut t, &[Act::Launch { clip: beat }], agent(When::Bar));
    assert!(launch.landed.is_none());
    // Silencing doesn't wait then.
    let track = t.track;
    let quiet = cued(&mut t, &[Act::Silence { track }], agent(When::Bar));
    assert_eq!(quiet.landed.unwrap().afresh, [t.track]);
    let gone = t.stage.edit(vec![Step::Remove(t.beat)], person());
    assert!(gone.unwrap().unwrap().landed.is_some());
    t.stage.take_news();
    t.stage.play();
    let landed = t.stage.play_to(1);
    assert_eq!(
        (&landed[0].cues[..], &landed[0].afresh[..]),
        (&[launch.number][..], &[][..])
    );
    let news = t.stage.take_news();
    let clip = t.beat;
    assert_eq!(news.last().unwrap().what, Told::ClipIsGone { clip });
    let refused = t
        .stage
        .cue("launch", vec![Act::Launch { clip }], agent(When::Bar));
    assert!(refused.is_err());
}

/// The clip waits for its recording, and what plays the song still has to know that the song has gone elsewhere, or goes round.
#[test]
fn what_a_cue_does_besides_a_launch_that_waits_is_told_when_it_happens() {
    let (from, to) = (Ticks(0), Ticks(4 * BAR));
    let round = Act::Loop(Loops::These { from, to });
    let away = Act::Play {
        from: Some(Ticks(8 * BAR)),
    };
    for (act, turns) in [(round, false), (away, true)] {
        let mut t = tried();
        t.stage.play_to(1_000);
        let (clip, _) = makes_a_clip(&mut t, Some("rain.wav"));
        let acts = [act.clone(), Act::Launch { clip }];
        let cue = cued(&mut t, &acts, agent(When::Bar));
        let landed = t.stage.play_to(SAMPLES + 1);
        assert!(t.waiting(&cue).held);
        assert_eq!(landed.len(), 1, "{act:?}");
        assert_eq!(
            (landed[0].goes_round, landed[0].turn.is_some()),
            (!turns, turns)
        );
    }
}

/// A second track with a clip in the same row, and one more clip for the first track.
fn with_a_row(t: &mut Tried) -> (Id, Id, Id) {
    let (tune, mut steps) = t.stage.make_steps(|song| song.new_track("Tune", 2, 2.0));
    let row = t.stage.song().records().value(t.beat, "row").unwrap();
    let [other, fill] = [0, 1].map(|_| t.stage.make_steps(|song| song.new_id(Kind::Clip)));
    let grid = |track: Id, name: &str| {
        let own = [("in", track.into()), ("name", name.into())];
        let place = [("loop", time(BAR)), ("from", time(0)), ("row", row.clone())];
        own.into_iter().chain(place)
    };
    let more = t.stage.make_steps(|song| song.new_id(Kind::Row));
    steps.extend([
        Step::make(more, [("name", "Two".into()), ("order", 2.0.into())]),
        Step::make(other, grid(tune, "Other")),
    ]);
    let second = [("loop", time(BAR)), ("from", time(0)), ("row", more.into())];
    let own = [("in", t.track.into()), ("name", "Fill".into())];
    steps.push(Step::make(fill, own.into_iter().chain(second)));
    let made = t.stage.edit(steps, person()).unwrap().unwrap();
    assert!(made.landed.is_some());
    (tune, other, fill)
}

fn on(t: &Tried, track: Id) -> OnTrack {
    let all = t.stage.tracks();
    all.into_iter()
        .find(|one| one.track == track)
        .unwrap()
        .plays
}

/// Whoever asked first. Only on the track both are about: the rest of the agent's row launches.
#[test]
fn for_the_same_moment_a_persons_launch_wins_over_an_agents() {
    for person_first in [true, false] {
        let mut t = tried();
        let (tune, other, fill) = with_a_row(&mut t);
        t.stage.play_to(100);
        let row = [Act::Launch { clip: t.beat }, Act::Launch { clip: other }];
        let theirs = [Act::Launch { clip: fill }];
        let agents = match person_first {
            true => {
                cued(&mut t, &theirs, person().at(When::Bar));
                cued(&mut t, &row, agent(When::Bar))
            }
            false => {
                let agents = cued(&mut t, &row, agent(When::Bar));
                cued(&mut t, &theirs, person().at(When::Bar));
                agents
            }
        };
        t.stage.take_news();
        let landed = t.stage.play_to(SAMPLES + 1);
        assert_eq!(landed[0].cues.len(), 2);
        let (since, person) = (Ticks(BAR), by("person").who);
        let fill_clip = fill;
        let fill = OnTrack::Clip {
            clip: fill,
            since,
            by: person.clone(),
        };
        assert_eq!(on(&t, t.track), fill, "{person_first}");
        assert_eq!(on(&t, tune), t.launched(other, since));
        let news = t.stage.take_news();
        let told: Vec<_> = news
            .iter()
            .map(|one| (&one.to, one.number, &one.what))
            .collect();
        let does = Act::Launch { clip: fill_clip };
        let (track, rest) = (t.track, true);
        let what = Told::PersonsTrack {
            track,
            by: person,
            does,
            waited: false,
            rest,
        };
        assert_eq!(told, [(&by("agent").who, agents.number, &what)]);
    }
}

/// The same for their stop and their way back, and an agent that gives every track back leaves theirs.
#[test]
fn a_persons_stop_or_way_back_wins_too_and_an_agents_way_back_for_all_leaves_theirs() {
    let mut t = tried();
    let (tune, other, fill) = with_a_row(&mut t);
    t.stage.play_to(100);
    let (track, beat) = (t.track, t.beat);
    cued(&mut t, &[Act::Silence { track }], person().at(When::Bar));
    cued(&mut t, &[Act::Launch { clip: beat }], agent(When::Bar));
    t.stage.play_to(SAMPLES + 1);
    let them = by("person").who;
    assert_eq!(on(&t, track), OnTrack::Nothing { by: them.clone() });

    // Theirs goes back to the song, so nothing of the agent's is launched on it.
    cued(
        &mut t,
        &[Act::Back { track: Some(track) }],
        person().at(When::Bar),
    );
    cued(
        &mut t,
        &[Act::Launch { clip: beat }, Act::Launch { clip: other }],
        agent(When::Bar),
    );
    t.stage.play_to(2 * SAMPLES + 1);
    assert_eq!(on(&t, track), OnTrack::Timeline);
    assert_eq!(on(&t, tune), t.launched(other, Ticks(2 * BAR)));

    // The agent gives everything back, and the person launches on one track.
    cued(
        &mut t,
        &[Act::Launch { clip: fill }],
        person().at(When::Bar),
    );
    cued(&mut t, &[Act::Back { track: None }], agent(When::Bar));
    t.stage.take_news();
    t.stage.play_to(3 * SAMPLES + 1);
    let since = Ticks(3 * BAR);
    assert_eq!(
        on(&t, track),
        OnTrack::Clip {
            clip: fill,
            since,
            by: them
        }
    );
    assert_eq!(on(&t, tune), OnTrack::Timeline);
    // The agent's leaves that track alone, and is told so.
    let news = t.stage.take_news();
    let tracks = news.iter().filter_map(|one| match &one.what {
        Told::PersonsTrack { track, rest, .. } => Some((*track, *rest)),
        _ => None,
    });
    assert_eq!(tracks.collect::<Vec<_>>(), [(track, true)]);

    // A person gives every track back: no launch of an agent's counts then.
    cued(&mut t, &[Act::Back { track: None }], person().at(When::Bar));
    cued(&mut t, &[Act::Launch { clip: other }], agent(When::Bar));
    t.stage.play_to(4 * SAMPLES + 1);
    assert_eq!(
        (on(&t, track), on(&t, tune)),
        (OnTrack::Timeline, OnTrack::Timeline)
    );

    // At another moment the latest wins, as before.
    cued(
        &mut t,
        &[Act::Launch { clip: fill }],
        person().at(When::Bar),
    );
    t.stage.play_to(5 * SAMPLES + 1);
    cued(&mut t, &[Act::Launch { clip: beat }], agent(When::Bar));
    t.stage.play_to(6 * SAMPLES + 1);
    assert_eq!(on(&t, track), t.launched(t.beat, Ticks(6 * BAR)));
}

fn on_that_track(news: &[News]) -> Vec<(u64, bool, bool)> {
    let told = news.iter().filter_map(|one| match one.what {
        Told::PersonsTrack { waited, rest, .. } => Some((one.number, waited, rest)),
        _ => None,
    });
    told.collect()
}

/// An agent's launch waits for its recording. Whatever a person does to that track, at the same moment or a bar later, it never
/// comes after that.
#[test]
fn an_agents_launch_whose_clip_is_not_ready_gives_way_too() {
    for later in [false, true] {
        for which in 0..3 {
            let mut t = tried();
            t.stage.play_to(1_000);
            let track = t.track;
            cued(&mut t, &[Act::Silence { track }], agent(When::Now));
            let (clip, _) = makes_a_clip(&mut t, Some("rain.wav"));
            let launch = cued(&mut t, &[Act::Launch { clip }], agent(When::Bar));
            let mut to = SAMPLES + 1;
            if later {
                t.stage.play_to(to);
                assert!(t.waiting(&launch).held);
                to += SAMPLES;
            }
            let beat = t.beat;
            let act = match which {
                0 => Act::Launch { clip: beat },
                1 => Act::Silence { track },
                _ => Act::Back { track: Some(track) },
            };
            cued(&mut t, &[act], person().at(When::Bar));
            t.stage.take_news();
            t.stage.play_to(to);
            let told = on_that_track(&t.stage.take_news());
            assert_eq!(told, [(launch.number, later, false)], "{which}");
            let plays = t.plays();
            t.stage.loaded(&["rain.wav"]);
            t.stage.play_to(to + 6 * SAMPLES);
            assert_eq!(t.plays(), plays, "{which}, {later}");
            assert!(t.stage.waiting().iter().all(|w| w.number != launch.number));
        }
    }
}

/// A person's launch that waits keeps nobody away, and takes the track over once its clip is ready.
#[test]
fn a_persons_launch_whose_clip_is_not_ready_comes_once_it_is() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let (clip, _) = makes_a_clip(&mut t, Some("rain.wav"));
    let beat = t.beat;
    cued(&mut t, &[Act::Launch { clip }], person().at(When::Bar));
    for bar in 1..3 {
        cued(&mut t, &[Act::Launch { clip: beat }], agent(When::Bar));
        t.stage.play_to(bar * SAMPLES + 1);
        assert_eq!(t.plays().0, t.launched(beat, Ticks(bar * BAR)));
    }
    assert_eq!(on_that_track(&t.stage.take_news()), []);
    t.stage.loaded(&["rain.wav"]);
    t.stage.play_to(4 * SAMPLES + 1);
    let theirs = |plays| matches!(plays, OnTrack::Clip { clip: one, .. } if one == clip);
    assert!(theirs(t.plays().0), "{:?}", t.plays());
}

impl Tried {
    /// What's sounding in each clip of the track that's on the timeline, in order: where its notes are, and their pitch.
    fn heard_in_each_part(&self) -> Vec<Vec<(Value, Value)>> {
        let sound = self.stage.sound();
        let clips = sound.of(Kind::Clip).filter_map(|(id, clip)| {
            let Some(Value::Time(at)) = clip.get("at") else {
                return None;
            };
            Some((*at, id))
        });
        let mut clips: Vec<_> = clips.collect();
        clips.sort();
        let notes = |clip: Id| {
            let notes = sound.of(Kind::Note);
            let notes = notes.filter(|(_, note)| note.owner() == Some(clip));
            let mut notes: Vec<_> = notes
                .map(|(_, note)| ["at", "pitch"].map(|field| note.get(field).unwrap().clone()))
                .map(|[at, pitch]| (at, pitch))
                .collect();
            notes.sort_by_key(|(at, _)| match at {
                Value::Time(at) => *at,
                _ => Ticks(0),
            });
            notes
        };
        clips.into_iter().map(|(_, clip)| notes(clip)).collect()
    }
}

/// The second part is a clip of its own, with copies of the notes. They mustn't have what the first part's still wait for, or
/// the bass changes in the middle of a bar and nobody is told.
#[test]
fn both_parts_of_a_cut_clip_sound_the_same_while_a_change_to_it_waits() {
    type Cut = fn(&mut song::SongDraft, Id, Id) -> Result<(), song::Refusal>;
    let split: Cut = |draft, clip, _| draft.split_clip(clip, Ticks(4 * BAR)).map(drop);
    let clear: Cut = |draft, _, track| draft.clear(&[track], Ticks(3 * BAR), Ticks(4 * BAR));
    let changes: [fn(&Tried, Id) -> Step; 3] = [
        |t, _| Step::set(t.notes[0], "pitch", 72i64),
        |t, _| Step::Remove(t.notes[0]),
        |_, new| Step::set(new, "pitch", 48i64),
    ];
    for cut in [split, clear] {
        for (which, change) in changes.iter().enumerate() {
            let mut t = tried();
            t.stage.play_to(2 * SAMPLES + 1_000);
            let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
            let steps = match which {
                2 => {
                    let new = t.stage.make_steps(|song| song.new_id(Kind::Note));
                    vec![Step::make(new, note(clip, 1_920)), change(&t, new)]
                }
                _ => vec![change(&t, clip)],
            };
            let waits = t.stage.edit(steps, agent(When::FourBars)).unwrap().unwrap();
            assert!(waits.landed.is_none());
            let track = t.track;
            let steps = t.stage.make_steps(|song| {
                let mut draft = song.draft();
                cut(&mut draft, clip, track).unwrap();
                draft.done()
            });
            let (steps, outcome) = steps;
            assert_eq!(outcome.cut.len(), 1);
            // An agent's waits with it, and lands with it.
            let mut agents = t.stage.clone();
            let ask = agent(When::Bar).cutting(&outcome.cut);
            let asked = agents.edit(steps.clone(), ask).unwrap().unwrap();
            assert!(agents.play_to(3 * SAMPLES + 1).is_empty());
            finish(&mut agents);
            let all = agents.waiting();
            let line = all.iter().find(|w| w.number == asked.number).unwrap();
            assert_eq!((line.held, &line.needs[..]), (true, &[waits.number][..]));
            let landed = agents.play_to(4 * SAMPLES + 1);
            assert_eq!(landed[0].edits, [waits.number, asked.number]);
            assert_eq!(landed[0].at.sample, 4 * SAMPLES);
            // A person's never waits, so what it needs comes with it.
            let ask = person().cutting(&outcome.cut);
            let landed = t.stage.edit(steps, ask).unwrap().unwrap();
            let because = landed.number;
            assert_eq!(landed.landed.unwrap().edits, [waits.number, because]);
            let told = t.stage.take_news();
            let came = Told::CameForward { because };
            let both = [by("agent").who, by("person").who];
            for to in both {
                let (number, what) = (waits.number, came.clone());
                assert!(told.contains(&News { to, number, what }));
            }
            let parts = t.heard_in_each_part();
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[0], parts[1], "change {which}");
            t.stage.play_to(4 * SAMPLES + 1);
            let parts = t.heard_in_each_part();
            assert_eq!(parts[0], parts[1], "change {which}, at its moment");
        }
    }
}

/// Cuts it in two at the next bar. Returns the second part and the number of the cut.
fn cut(t: &mut Tried, clip: Id, at: i64) -> (Id, u64) {
    let (part, (steps, outcome)) = t.stage.make_steps(|song| {
        let mut draft = song.draft();
        let part = draft.split_clip(clip, Ticks(at)).unwrap();
        (part, draft.done())
    });
    let ask = agent(When::Bar).cutting(&outcome.cut);
    (part, t.stage.edit(steps, ask).unwrap().unwrap().number)
}

/// As sessions 22882, 91467, 92327, 97383 and 9532 found. The last piece only waited for the cut that made the middle one. With that
/// one gone, the cut had nothing left to wait for, so the last piece was heard with a change that was for a bar later.
#[test]
fn a_clip_cut_twice_waits_for_a_change_to_it_though_the_middle_piece_is_gone() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let higher = vec![Step::set(t.notes[0], "pitch", 72i64)];
    let waits = t.stage.edit(higher, agent(When::FourBars));
    let waits = waits.unwrap().unwrap().number;
    let (middle, _) = cut(&mut t, clip, 4 * BAR);
    let (last, second) = cut(&mut t, middle, 5 * BAR);
    let gone = vec![Step::Remove(middle)];
    t.stage.edit(gone, agent(When::Bar)).unwrap();
    t.stage.play_to(3 * SAMPLES + 1);
    assert!(t.stage.sound().get(last).is_none(), "it's heard too early");
    finish(&mut t.stage);
    let all = t.stage.waiting();
    let line = all.iter().find(|w| w.number == second).unwrap();
    assert!(line.held && line.needs.contains(&waits), "{line:?}");
    t.stage.play_to(4 * SAMPLES + 1);
    assert!(t.stage.sound().get(last).is_some() && t.stage.waiting().is_empty());
    assert!(t.stage.sound() == t.stage.song().records());
}

/// All at once: a cut waits for a change to its clip, a node is removed and brought back, and the node that's back is to play one
/// recording and then another. Each is listed with its own recording, and still waits for what it needs.
#[test]
fn each_waits_for_its_own_recording_beside_a_cut_and_a_node_that_comes_back() {
    let mut t = tried();
    let (kick, make_kick) = sample(&mut t, "kick.wav");
    let (hat, make_hat) = sample(&mut t, "hat.wav");
    let tape = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.track.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    t.stage.loaded(&["kick.wav", "hat.wav"]);
    let made = vec![make_kick, make_hat, Step::make(tape, fields)];
    let made = t.stage.edit(made, person()).unwrap().unwrap();
    assert!(made.landed.is_some());
    t.stage.not_loaded("kick.wav");
    t.stage.not_loaded("hat.wav");
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let asks = |t: &mut Tried, step: Step, when| {
        let asked = t.stage.edit(vec![step], agent(when));
        asked.unwrap().unwrap()
    };
    let higher = Step::set(t.notes[0], "pitch", 72i64);
    let higher = asks(&mut t, higher, When::AtBar(5));
    let (part, cut) = cut(&mut t, clip, 3 * BAR + 960);
    let gone = asks(&mut t, Step::Remove(tape), When::AtBar(6));
    let back = t.stage.undo(gone.number, agent(When::AtBar(7))).unwrap();
    let plays_kick = asks(&mut t, Step::set(tape, "set.reel", kick), When::AtBar(8));
    let plays_hat = asks(&mut t, Step::set(tape, "set.reel", hat), When::AtBar(9));
    let loading = |t: &Tried| {
        let all = t.stage.waiting().into_iter();
        let all = all.filter(|line| !line.loading.is_empty());
        all.map(|line| (line.number, line.loading.join(" ")))
            .collect::<Vec<_>>()
    };
    let of_kick = (plays_kick.number, "kick.wav".to_string());
    let of_hat = (plays_hat.number, "hat.wav".to_string());
    assert_eq!(loading(&t), [of_kick.clone(), of_hat.clone()]);
    // The cut's own bar has come, and it waits for the note.
    t.stage.play_to(3 * SAMPLES + 1);
    assert!(t.stage.sound().get(part).is_none());
    finish(&mut t.stage);
    let all = t.stage.waiting();
    let line = all.iter().find(|line| line.number == cut).unwrap();
    assert!(line.held && line.needs == [higher.number], "{line:?}");
    assert_eq!(loading(&t), [of_kick, of_hat.clone()]);
    t.stage.play_to(4 * SAMPLES + 1);
    assert!(t.stage.sound().get(part).is_some());
    // The settings are for the node that comes back, not for the one that sounds until then.
    t.stage.loaded(&["kick.wav"]);
    assert_eq!(loading(&t), [of_hat]);
    t.stage.play_to(5 * SAMPLES + 1);
    assert!(t.stage.sound().get(tape).is_none());
    let landed = t.stage.play_to(6 * SAMPLES + 1);
    assert_eq!(landed[0].edits, [back.number]);
    assert_eq!(t.stage.sound().value(tape, "set.reel"), None);
    t.stage.play_to(7 * SAMPLES + 1);
    assert_eq!(t.stage.sound().value(tape, "set.reel"), Some(kick.into()));
    t.stage.loaded(&["hat.wav"]);
    t.stage.play_to(8 * SAMPLES + 1);
    assert!(t.stage.sound() == t.stage.song().records());
    assert!(t.stage.waiting().is_empty());
}

/// The middle piece is removed when the last one can be there, or the bars up to then would be silent.
#[test]
fn a_clip_cut_twice_sounds_as_it_was_until_the_change_its_last_piece_waits_for() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let whole = t.stage.sound().value(clip, "for");
    let higher = vec![Step::set(t.notes[0], "pitch", 72i64)];
    let waits = t.stage.edit(higher, agent(When::FourBars));
    let waits = waits.unwrap().unwrap().number;
    let (middle, first) = cut(&mut t, clip, 3 * BAR + 960);
    let (last, _) = cut(&mut t, middle, 5 * BAR);
    let gone = vec![Step::Remove(middle)];
    t.stage.edit(gone, agent(When::Bar)).unwrap();
    t.stage.play_to(3 * SAMPLES + 1);
    assert_eq!(t.stage.sound().value(clip, "for"), whole);
    finish(&mut t.stage);
    let all = t.stage.waiting();
    let line = all.iter().find(|w| w.number == first).unwrap();
    assert!(line.held && line.needs.contains(&waits), "{line:?}");
    t.stage.play_to(4 * SAMPLES + 1);
    assert!(t.stage.sound().get(last).is_some() && t.stage.waiting().is_empty());
    assert!(t.stage.sound() == t.stage.song().records());
}

/// The last piece can stop waiting, by being removed, and so can the change, by being cancelled. A person's edit on the last piece
/// doesn't wait: it brings the change forward.
#[test]
fn a_clip_cut_twice_is_shortened_when_nothing_cut_from_it_waits_any_more() {
    for what in ["removed", "cancelled", "a person's edit"] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
        let whole = t.stage.sound().value(clip, "for");
        let higher = vec![Step::set(t.notes[0], "pitch", 72i64)];
        let waits = t.stage.edit(higher, agent(When::AtBar(6))).unwrap();
        let waits = waits.unwrap().number;
        let (middle, _) = cut(&mut t, clip, 3 * BAR + 960);
        let (last, _) = cut(&mut t, middle, 5 * BAR);
        let gone = |id| vec![Step::Remove(id)];
        t.stage.edit(gone(middle), agent(When::Bar)).unwrap();
        let is_whole = |t: &Tried| t.stage.sound().value(clip, "for") == whole;
        let pitch = |t: &Tried| t.stage.sound().value(t.notes[0], "pitch");
        if what == "removed" {
            t.stage.edit(gone(last), agent(When::Bar)).unwrap();
            t.stage.play_to(3 * SAMPLES + 1);
            assert!(!is_whole(&t) && pitch(&t) == Some(60i64.into()));
            assert_eq!(t.stage.waiting().len(), 1);
            continue;
        }
        t.stage.play_to(3 * SAMPLES + 1_000);
        assert!(is_whole(&t), "{what}");
        if what == "cancelled" {
            t.stage.cancel(waits, by("person")).unwrap();
            assert!(is_whole(&t), "it's shortened off the bar");
            t.stage.play_to(4 * SAMPLES + 1);
        } else {
            let name = vec![Step::set(last, "name", "End")];
            t.stage.edit(name, person()).unwrap();
            assert_eq!(pitch(&t), Some(72i64.into()));
        }
        assert!(!is_whole(&t) && t.stage.sound().get(last).is_some());
        assert!(t.stage.waiting().is_empty(), "{what}");
    }
}

/// The second part has the change already. With the first part removed at once, it was heard with it too early. A person's removal
/// doesn't wait: it brings the change forward.
#[test]
fn a_clip_that_was_cut_is_removed_when_its_second_part_can_be_heard() {
    for a_person_removes_it in [false, true] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
        let higher = vec![Step::set(t.notes[0], "pitch", 72i64)];
        let waits = t.stage.edit(higher, agent(When::FourBars)).unwrap();
        let waits = waits.unwrap().number;
        let (part, _) = cut(&mut t, clip, 3 * BAR + 960);
        let ask = if a_person_removes_it {
            person()
        } else {
            agent(When::Bar)
        };
        let gone = t.stage.edit(vec![Step::Remove(clip)], ask).unwrap();
        let gone = gone.unwrap().number;
        let is_there = |t: &Tried| [clip, part].map(|id| t.stage.sound().get(id).is_some());
        if !a_person_removes_it {
            t.stage.play_to(3 * SAMPLES + 1);
            assert_eq!(is_there(&t), [true, false]);
            finish(&mut t.stage);
            let all = t.stage.waiting();
            let line = all.iter().find(|w| w.number == gone).unwrap();
            assert!(line.held && line.needs.contains(&waits), "{line:?}");
            t.stage.play_to(4 * SAMPLES + 1);
        }
        assert_eq!(is_there(&t), [false, true]);
        assert!(t.stage.waiting().is_empty());
    }
}

/// As sessions 3000145 and 3013320 found (#1168). An agent's edit removes a clip that was cut, and waits for the cut. It also names
/// the song, and that came early. When a person cancels it, the old name is back at once.
#[test]
fn a_removal_that_waits_for_a_cut_lands_with_its_undo() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let higher = vec![Step::set(t.notes[0], "pitch", 72i64)];
    let higher = t.stage.edit(higher, agent(When::FourBars)).unwrap();
    let higher = higher.unwrap().number;
    let (_, cut) = cut(&mut t, clip, 3 * BAR + 960);
    let calls = |name: &str| Step::set(Id::SONG, "name", name);
    t.stage.edit(vec![calls("First")], person()).unwrap();
    let gone = vec![Step::Remove(clip), calls("Agent's")];
    let gone = t.stage.edit(gone, agent(When::Bar)).unwrap().unwrap();
    // Undoing this gives back what the song has, so the agent's name is there before its moment.
    let persons = t.stage.edit(vec![calls("Person's")], person()).unwrap();
    t.stage.undo(persons.unwrap().number, person()).unwrap();
    let name = |t: &Tried| t.stage.sound().value(Id::SONG, "name");
    t.stage.play_to(3 * SAMPLES + 1_000);
    assert_eq!(name(&t), Some("Agent's".into()));
    assert!(t.waiting(&gone).held);

    t.stage.take_news();
    let back = t.stage.cancel(gone.number, by("person")).unwrap();
    assert_eq!(name(&t), Some("First".into()));
    // The clip comes back as the song has it, with the higher note. So the cut has nothing left to wait for.
    let landed = back.landed.unwrap().edits;
    assert_eq!(landed, [cut, gone.number, back.undo.unwrap()]);
    let pitch = t.stage.sound().value(t.notes[0], "pitch");
    assert_eq!(pitch, Some(72i64.into()));
    // Whoever asked for that note is told that it's heard before its moment.
    let because = back.undo.unwrap();
    let told = News {
        to: by("agent").who,
        number: higher,
        what: Told::HeardEarly { because },
    };
    assert!(t.stage.take_news().contains(&told));
}

/// As sessions 320037 and 300638 found. A rename matters to nothing else that's held, but the second part of a clip has the new
/// name already, so the cut waits for it.
#[test]
fn a_cut_lands_with_the_rename_it_waited_for_or_one_that_settles_that() {
    for a_person_renames_it_first in [false, true] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let (_, make) = sample(&mut t, "kick.wav");
        let clip = t.stage.make_steps(|song| song.new_id(Kind::Clip));
        let fields = [
            ("in", t.track.into()),
            ("name", "Late".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time(8 * BAR)),
            ("for", time(2 * BAR)),
        ];
        let makes = vec![make, Step::make(clip, fields)];
        t.stage.edit(makes, person()).unwrap();
        // A rename only waits if its clip does. When that's there, it's for the next beat.
        let rename = |to: &str| vec![Step::set(clip, "name", to)];
        let renames = t.stage.edit(rename("Fill"), agent(When::Beat));
        let renames = renames.unwrap().unwrap().number;
        assert!(t.stage.loaded(&["kick.wav"]).is_some());
        let (part, (steps, outcome)) = t.stage.make_steps(|song| {
            let mut draft = song.draft();
            let part = draft.split_clip(clip, Ticks(9 * BAR)).unwrap();
            (part, draft.done())
        });
        let ask = agent(When::Bar).cutting(&outcome.cut);
        let cut = t.stage.edit(steps, ask).unwrap().unwrap();
        assert_eq!(t.waiting(&cut).needs, [renames]);
        if a_person_renames_it_first {
            t.stage.edit(rename("Break"), person()).unwrap();
        } else {
            t.stage.play_to(2 * SAMPLES + 24_000 + 1);
        }
        assert!(t.stage.sound().get(part).is_some());
        let all = t.stage.waiting();
        assert!(all.iter().all(|w| w.number != cut.number), "{all:?}");
    }
}

/// Its own bar has gone by, so it gets the next one, like an edit whose recording came late. A cut can be heard: this one
/// clears a bar.
#[test]
fn an_agents_cut_gets_a_new_moment_if_what_it_waited_for_is_cancelled() {
    for (when, at_once) in [(When::Bar, false), (When::Now, true)] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let louder = vec![Step::set(t.notes[0], "vel", 120i64)];
        let waits = t.stage.edit(louder, agent(When::FourBars));
        let waits = waits.unwrap().unwrap().number;
        let track = t.track;
        let (steps, outcome) = t.stage.make_steps(|song| {
            let mut draft = song.draft();
            draft
                .clear(&[track], Ticks(3 * BAR), Ticks(4 * BAR))
                .unwrap();
            draft.done()
        });
        let ask = agent(when).cutting(&outcome.cut);
        let cut = t.stage.edit(steps, ask).unwrap().unwrap().number;
        assert!(t.stage.play_to(3 * SAMPLES + 1_000).is_empty());
        t.stage.take_news();
        let cancelled = t.stage.cancel(waits, by("person")).unwrap();
        if at_once {
            assert_eq!(cancelled.landed.unwrap().edits, [cut]);
            continue;
        }
        assert_eq!(cancelled.landed, None);
        let told = t.stage.take_news();
        let moved = |n: &News| n.number == cut && matches!(n.what, Told::Moved { .. });
        assert!(told.iter().any(moved), "{told:?}");
        let landed = t.stage.play_to(4 * SAMPLES + 1);
        assert_eq!(landed[0].edits, [cut]);
        assert_eq!(landed[0].at.sample, 4 * SAMPLES);
    }
}

/// What waits elsewhere on the track, or on a clip that's only trimmed, has its own moment as before. And a cut that's undone and
/// done again still needs what it needed.
#[test]
fn a_cut_needs_only_what_waits_on_the_clip_it_cuts() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let knob = t.turn(-3.0, agent(When::FourBars));
    let louder = |t: &mut Tried| {
        let steps = vec![Step::set(t.notes[0], "vel", 120i64)];
        let asked = t.stage.edit(steps, agent(When::FourBars));
        asked.unwrap().unwrap().number
    };
    let clears = |t: &mut Tried, from: i64, until: i64| {
        let track = t.track;
        t.stage.make_steps(|song| {
            let mut draft = song.draft();
            draft.clear(&[track], Ticks(from), Ticks(until)).unwrap();
            draft.done()
        })
    };
    let waits = louder(&mut t);
    // Its last bar goes, so nothing new is made.
    let (steps, outcome) = clears(&mut t, 5 * BAR, 6 * BAR);
    assert_eq!(outcome.cut, []);
    let ask = person().cutting(&outcome.cut);
    let trims = t.stage.edit(steps, ask).unwrap().unwrap();
    assert_eq!(trims.landed.unwrap().edits, [trims.number]);
    let (steps, outcome) = clears(&mut t, 3 * BAR, 4 * BAR);
    assert_eq!(outcome.cut[0].0, clip);
    let ask = agent(When::Bar).cutting(&outcome.cut);
    let cut = t.stage.edit(steps, ask).unwrap().unwrap().number;
    let undone = t.stage.undo(cut, person()).unwrap().number;
    let again = t.stage.undo(undone, person()).unwrap();
    assert_eq!(again.landed.unwrap().edits, [waits, again.number]);
    assert_eq!(t.lands(&knob).unwrap().1, 4 * SAMPLES);
}

/// It comes back already cut. What the cut waits for also changes something outside the clip, so bringing the clip back doesn't settle
/// that, and the second part goes on waiting. A cancel lands when the cut does, and a person's undo brings all of it forward.
#[test]
fn a_clip_that_comes_back_never_lacks_its_second_part() {
    for at_once in [false, true] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
        let whole = t.stage.sound().value(clip, "for");
        let both = vec![
            Step::set(t.notes[0], "pitch", 72i64),
            Step::set(t.level, "set.level", -3.0),
        ];
        t.stage.edit(both, agent(When::AtBar(6))).unwrap();
        let (part, _) = cut(&mut t, clip, 3 * BAR + 960);
        let tempo = Id::new(Kind::Tempo, 1);
        let faster = |to: f64| Step::set(tempo, "bpm", to);
        let gone = vec![Step::Remove(clip), faster(130.0)];
        let gone = t.stage.edit(gone, agent(When::Bar)).unwrap().unwrap();
        // So that the removal and its undo aren't as if they had never been.
        let persons = t.stage.edit(vec![faster(125.0)], person()).unwrap();
        t.stage.undo(persons.unwrap().number, person()).unwrap();
        t.stage.play_to(3 * SAMPLES + 1_000);
        if at_once {
            t.stage.undo(gone.number, person()).unwrap();
        } else {
            let cancelled = t.stage.cancel(gone.number, by("person")).unwrap();
            finish(&mut t.stage);
            // Its line stays in a person's list until it's heard.
            assert!(listed(&t).contains(&(cancelled.undo.unwrap(), None)));
            assert_eq!(t.stage.sound().value(clip, "for"), whole);
            assert!(t.stage.sound().get(part).is_none());
            t.stage.play_to(6 * SAMPLES);
        }
        assert_ne!(t.stage.sound().value(clip, "for"), whole);
        assert!(t.stage.sound().get(part).is_some(), "it would be silent");
        assert_eq!(t.stage.sound().value(tempo, "bpm"), Some(120.0.into()));
        finish(&mut t.stage);
        assert_eq!(t.stage.waiting(), []);
    }
}

/// #1284. A clip comes back with the note that an agent asked for at a later bar.
#[test]
fn an_agent_is_told_that_a_note_it_added_is_heard_early() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let id = t.stage.make_steps(|song| song.new_id(Kind::Note));
    let like = t.stage.sound().get(t.notes[0]).unwrap().fields();
    let mut like: std::collections::BTreeMap<_, _> =
        like.map(|(f, v)| (f.to_string(), v.clone())).collect();
    like.insert("pitch".into(), 72i64.into());
    let added = t
        .stage
        .edit(vec![Step::make(id, like)], agent(When::FourBars));
    let added = added.unwrap().unwrap().number;
    let gone = t.stage.edit(vec![Step::Remove(clip)], agent(When::Bar));
    t.stage.play_to(3 * SAMPLES + 1_000);
    t.stage.take_news();
    let back = t.stage.undo(gone.unwrap().unwrap().number, person());
    assert!(t.stage.sound().get(id).is_some(), "it's heard early");
    let told = ["agent", "person"].map(|who| News {
        to: by(who).who,
        number: added,
        what: Told::HeardEarly {
            because: back.as_ref().unwrap().number,
        },
    });
    let news = t.stage.take_news();
    assert!(told.iter().all(|one| news.contains(one)), "{news:?}");
}

/// The same for a note that an agent removes at a later bar. That's undone, and a person takes the undo back.
#[test]
fn an_agent_is_told_that_a_note_it_removes_is_gone_early() {
    let mut t = tried();
    t.stage.play_to(100);
    let note = t.notes[0];
    let gone = t
        .stage
        .edit(vec![Step::Remove(note)], agent(When::AtBar(5)));
    let gone = gone.unwrap().unwrap().number;
    let back = t.stage.undo(gone, agent(When::AtBar(7))).unwrap().number;
    t.stage.take_news();
    let because = t.stage.undo(back, person()).unwrap().number;
    assert!(t.stage.sound().get(note).is_none(), "it's gone early");
    let told = News {
        to: by("agent").who,
        number: gone,
        what: Told::HeardEarly { because },
    };
    let news = t.stage.take_news();
    assert!(news.contains(&told), "{news:?}");
}

/// #1290. Nothing waits on the clip, and the cut is only for a later bar. A person's undo brings the cut forward, and a cancel or an
/// agent's undo waits for it.
#[test]
#[ignore = "#1290: known and rare. The bars after the cut are silent until it lands"]
fn a_clip_that_comes_back_waits_for_its_cut() {
    for how in ["a person's undo", "a cancel", "an agent's undo"] {
        let mut t = tried();
        t.stage.play_to(2 * SAMPLES + 1_000);
        let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
        let whole = t.stage.sound().value(clip, "for");
        let (part, (steps, outcome)) = t.stage.make_steps(|song| {
            let mut draft = song.draft();
            let part = draft.split_clip(clip, Ticks(3 * BAR + 960)).unwrap();
            (part, draft.done())
        });
        let ask = agent(When::AtBar(9)).cutting(&outcome.cut);
        t.stage.edit(steps, ask).unwrap();
        let tempo = Id::new(Kind::Tempo, 1);
        let faster = |to: f64| Step::set(tempo, "bpm", to);
        let gone = vec![Step::Remove(clip), faster(130.0)];
        let gone = t.stage.edit(gone, agent(When::AtBar(5))).unwrap().unwrap();
        // So that the removal and its undo aren't as if they had never been.
        let persons = t.stage.edit(vec![faster(125.0)], person()).unwrap();
        t.stage.undo(persons.unwrap().number, person()).unwrap();
        t.stage.play_to(3 * SAMPLES + 1_000);
        match how {
            "a cancel" => drop(t.stage.cancel(gone.number, by("person")).unwrap()),
            "an agent's undo" => drop(t.stage.undo(gone.number, agent(When::Bar)).unwrap()),
            _ => drop(t.stage.undo(gone.number, person()).unwrap()),
        }
        for bar in 3..10 {
            t.stage.play_to(bar * SAMPLES + 2_000);
            let is_cut = t.stage.sound().value(clip, "for") != whole;
            let has_part = t.stage.sound().get(part).is_some();
            assert_eq!(is_cut, has_part, "{how}, bar {}", bar + 1);
            assert!(t.stage.sound().get(clip).is_some(), "{how}");
            assert_eq!(is_cut, how == "a person's undo" || bar >= 8, "{how}");
        }
        finish(&mut t.stage);
        assert_eq!(t.stage.waiting(), [], "{how}");
    }
}

#[test]
fn a_waiting_edit_says_what_it_makes_that_is_still_there() {
    let mut t = tried();
    t.stage.play_to(1_000);
    let makes = |t: &Tried, asked: &Asked| t.waiting(asked).makes;
    let (clip, inside, beside) = t.stage.make_steps(|song| {
        let [inside, beside] = [0, 1].map(|_| song.new_id(Kind::Note));
        (song.new_id(Kind::Clip), inside, beside)
    });
    let fields = [
        ("in", t.track.into()),
        ("name", "New".into()),
        ("loop", time(BAR)),
        ("from", time(0)),
        // It would be heard at once, or the edit wouldn't have to wait.
        ("at", time(0)),
        ("for", time(BAR)),
    ];
    let steps = vec![
        Step::make(clip, fields),
        Step::make(inside, note(clip, 0)),
        Step::make(beside, note(t.beat, 0)),
    ];
    let edit = t.stage.edit(steps, agent(When::AtBar(6))).unwrap();
    let edit = edit.unwrap();
    // The clip stands for its note, and a note in a clip that was there for itself.
    let mut both = vec![clip, beside];
    both.sort();
    assert_eq!(makes(&t, &edit), both);
    let turn = t.turn(-3.0, agent(When::Bar));
    assert_eq!(makes(&t, &turn), []);
    // Removed again before it's heard, it isn't there to be drawn.
    let gone = t
        .stage
        .edit(vec![Step::Remove(clip)], agent(When::AtBar(7)));
    let gone = gone.unwrap().unwrap();
    assert_eq!(makes(&t, &edit), [beside]);
    let back = t.stage.undo(gone.number, agent(When::AtBar(8))).unwrap();
    assert_eq!(makes(&t, &back), [clip]);
}
