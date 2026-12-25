//! "Stop agents": everything that agents have waiting or running ends at once, and nothing of a person's. At 120 beats a minute in
//! 4/4, a bar is 3,840 ticks and 96,000 samples.
use common::movers::{BAR, SAMPLES, Tried, Went, cutoff, tried, with_a};
use common::{by, plain};
use nodes as _;
use song::{Id, Kind, Part, Step, Who};
use stage::{
    Act, Ask, Ended, IsSet, Long, Loops, PlayerIs, Stage, StoppedAgents, Taker, Told, What, When,
    Yours,
};
use std::collections::BTreeSet;
use time::Ticks;

mod common;

fn agent(who: &str, when: When) -> Ask {
    Ask::agent(by(who)).at(when)
}

fn person(when: When) -> Ask {
    Ask::person(by("p1")).at(when)
}

fn stops(stage: &mut Stage) -> StoppedAgents {
    stage.stop_agents(by("p1"), false).unwrap()
}

fn edit(stage: &mut Stage, step: Step, ask: Ask) -> u64 {
    stage.edit(vec![step], ask).unwrap().unwrap().number
}

fn cue(stage: &mut Stage, act: Act, ask: Ask) -> u64 {
    stage.cue("it", vec![act], ask).unwrap().number
}

fn level(stage: &Stage, track: Id) -> Id {
    stage.sound().own_node(track, Part::Level).unwrap()
}

fn ramp(node: Id, setting: &str, to: f64) -> Act {
    Act::Ramp {
        node,
        setting: setting.into(),
        to,
        over: Long::Bars(8),
    }
}

fn makes_a_row(stage: &mut Stage) -> (Id, Step) {
    let row = stage.make_steps(|song| song.new_id(Kind::Row));
    let fields = [("name", "Row".into()), ("order", 1.0.into())];
    (row, Step::make(row, fields))
}

fn waits(stage: &Stage) -> BTreeSet<u64> {
    stage.waiting().iter().map(|w| w.number).collect()
}

/// Every loop leaves the settings alone.
fn nothing(_: usize, _: u64) -> Went {
    Some(Ok(players::Gave::default()))
}

/// The settings on ramps that haven't ended, with whose they are.
fn ramps(stage: &Stage) -> Vec<(Id, Who)> {
    let now = stage.now().running;
    let all = stage.settings().into_iter();
    all.filter_map(|one| match one.line.by {
        Taker::Ramp { to, .. } if to.0 > now => Some((one.node, one.line.who)),
        _ => None,
    })
    .collect()
}

#[test]
fn nothing_of_the_agents_is_left_and_nothing_of_the_persons_changes() {
    let mut t = tried(false);
    let [bass, drums] = t.tracks;
    let [bass_level, drums_level] = [bass, drums].map(|track| level(&t.stage, track));
    let now = |who| agent(who, When::Now);
    // What's launched, soloed and looping stays, whoever did it.
    let bars = Loops::These {
        from: Ticks(0),
        to: Ticks(4 * BAR),
    };
    cue(&mut t.stage, Act::Loop(bars), now("a1"));
    let launch = Act::Launch { clip: t.clips[1] };
    cue(&mut t.stage, launch, now("a2"));
    cue(&mut t.stage, Act::Solo { track: bass }, now("a1"));
    // Each has something running.
    let start = t.starts(0);
    cue(&mut t.stage, start, now("a1"));
    let start = t.starts(1);
    cue(&mut t.stage, start, person(When::Now));
    cue(&mut t.stage, ramp(bass_level, "level", -20.0), now("a2"));
    let mine = ramp(drums_level, "level", -20.0);
    cue(&mut t.stage, mine, person(When::Now));
    let tempo = Act::RampTempo {
        to: 160.0,
        over: Long::Bars(8),
    };
    cue(&mut t.stage, tempo, now("a2"));
    t.plays_on(1.5, nothing);
    assert!(t.runs(0) && t.runs(1));

    // And something waiting.
    let sets = |x: f64| Step::set(t.filter, "set.resonance", x);
    let later = When::FourBars;
    let one = edit(&mut t.stage, sets(30.0), agent("a1", later));
    let other = edit(&mut t.stage, sets(40.0), agent("a2", later));
    let (row, makes) = makes_a_row(&mut t.stage);
    let mine = edit(
        &mut t.stage,
        Step::set(drums, "name", "Hits"),
        person(later),
    );
    let theirs = cue(
        &mut t.stage,
        Act::Unsolo { track: None },
        agent("a1", later),
    );
    let my_cue = cue(&mut t.stage, Act::Silence { track: drums }, person(later));
    let made = edit(&mut t.stage, makes, agent("a2", later));
    let waited = waits(&t.stage);
    t.stage.take_news();

    let before = t.stage.clone();
    let stopped = stops(&mut t.stage);
    // A row can't be heard, so that edit may have landed at once.
    let mut cancelled = vec![one, other, theirs, made];
    cancelled.retain(|number| waited.contains(number));
    cancelled.sort();
    assert_eq!(stopped.cancelled, cancelled);
    assert_eq!((stopped.stays.len(), stopped.ramps), (0, 2));
    assert_eq!(stopped.players, [t.players[0]]);
    assert!(!stopped.song && t.stage.is_playing());
    assert!(stopped.landed.as_ref().unwrap().edits.is_empty());

    let left: BTreeSet<u64> = [mine, my_cue].into_iter().collect();
    let left: BTreeSet<u64> = left.intersection(&waited).copied().collect();
    assert_eq!(waits(&t.stage), left);
    for number in &left {
        let line = |stage: &Stage| {
            let mut all = stage.waiting().into_iter();
            all.find(|w| w.number == *number).unwrap().asked
        };
        assert_eq!(line(&t.stage), line(&before));
    }
    assert_eq!(ramps(&t.stage), [(drums_level, Who::new("p1"))]);
    assert!(t.runs(1));
    let ended = t.stage.player(t.players[0]);
    assert!(
        matches!(&ended, PlayerIs::Ended { how: Ended::By(who), .. } if *who == Who::new("p1")),
        "{ended:?}"
    );
    // Nobody hears a jump: all is where it was.
    assert_eq!(t.stage.tracks(), before.tracks());
    assert_eq!(t.stage.soloed(), before.soloed());
    assert_eq!(t.stage.looping(), before.looping());
    assert_eq!(plain(t.stage.sound()), plain(before.sound()));
    assert_eq!(t.stage.now(), before.now());
    let is = |stage: &Stage| stage.is_at(bass_level, "level").unwrap();
    assert_eq!(is(&t.stage), is(&before));
    assert!((t.stage.tempo() - before.tempo()).abs() < 0.01);

    // It's one entry in the log, and one step in the song.
    let number = stopped.number.unwrap();
    assert_eq!(stopped.undo, Some(number));
    let newest = t.stage.log_since(0).last().unwrap();
    assert_eq!(newest.number, number);
    assert_eq!(newest.noted.unwrap().what, What::StoppedAgents);
    let change = t.stage.song().change(number).unwrap();
    assert!(change.undoes.iter().all(|n| cancelled.contains(n)));

    // Each agent is told of its own, by whom.
    let mut told = t.stage.take_news();
    told.retain(|news| matches!(news.what, Told::AgentsStopped { .. }));
    let of = |who: &str| {
        let mut to = told.iter().filter(|news| news.to == Who::new(who));
        let news = to.next().unwrap();
        assert!(to.next().is_none() && news.number == number);
        let Told::AgentsStopped { by, yours } = &news.what else {
            panic!("{news:?}");
        };
        assert_eq!(*by, Who::new("p1"));
        yours.clone()
    };
    let players = vec![t.players[0]];
    let expected = Yours {
        cancelled: vec![one, theirs],
        players,
        ..Yours::default()
    };
    assert_eq!(of("a1"), expected);
    assert_eq!(of("a2").ramps, 2);
    assert_eq!(told.len(), 2);

    // It stays as it is from here on. The tempo does too.
    let (level, tempo) = (is(&t.stage), t.stage.tempo());
    t.plays_on(9.0, nothing);
    assert_eq!((is(&t.stage), t.stage.tempo()), (level, tempo));
    // And one undo of it brings the edits back.
    t.stage.undo(number, person(When::Now)).unwrap();
    let records = t.stage.song().records();
    let resonance = records.value(t.filter, "set.resonance");
    assert_eq!(resonance, Some(40.0.into()));
    assert!(records.get(row).is_some());
}

#[test]
fn a_second_time_there_is_nothing_to_stop_and_nothing_is_noted() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let start = t.starts(0);
    cue(&mut t.stage, start, agent("a1", When::Bar));
    assert_eq!(stops(&mut t.stage).cancelled.len(), 1);
    let (entries, last) = (
        t.stage.log_since(0).count(),
        t.stage.song().since(0).count(),
    );
    let again = stops(&mut t.stage);
    assert_eq!(again, StoppedAgents::default());
    assert_eq!(t.stage.log_since(0).count(), entries);
    assert_eq!(t.stage.song().since(0).count(), last);
}

#[test]
fn a_player_that_is_still_starting_never_begins() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let start = t.starts(0);
    cue(&mut t.stage, start, agent("a1", When::Now));
    t.plays_on(0.01, |_, _| None);
    assert!(matches!(
        t.stage.player(t.players[0]),
        PlayerIs::Starting { .. }
    ));
    let stopped = stops(&mut t.stage);
    assert_eq!(stopped.players, [t.players[0]]);
    t.plays_on(3.0, |_, _| cutoff(500.0));
    assert!(!t.runs(0));
    assert_eq!(t.stage.settings(), []);
}

/// What a player had moved stays there, and automation doesn't take it back.
#[test]
fn what_a_player_moved_stays_where_it_was() {
    let mut t = tried(false);
    let start = t.starts(0);
    cue(&mut t.stage, start, agent("a1", When::Now));
    t.plays_on(1.5, |_, _| cutoff(500.0));
    assert_eq!(t.is(), 500.0);
    stops(&mut t.stage);
    assert_eq!(t.is(), 500.0);
    t.plays_on(4.5, nothing);
    assert_eq!(t.is(), 500.0);
    let still = &t.stage.settings()[0];
    assert_eq!(still.is, IsSet::Still(500.0.into()));
}

/// The node is another one for now, so the ramp isn't to be seen. It mustn't go on when the old one is back.
#[test]
fn a_ramp_out_of_sight_ends_too() {
    let (mut t, node) = with_a("delay");
    t.stage.play_to(100);
    let goes = ramp(node, "time", 400.0);
    cue(&mut t.stage, goes, agent("a1", When::Now));
    t.stage.play_to(2 * SAMPLES);
    let swap = t.edits(Step::set(node, "is", "echo"));
    assert_eq!(ramps(&t.stage), []);
    assert_eq!(stops(&mut t.stage).ramps, 1);
    t.undoes(swap);
    let is = t.stage.is_at(node, "time").unwrap();
    assert_eq!(ramps(&t.stage), []);
    t.stage.play_to(4 * SAMPLES);
    assert_eq!(t.stage.is_at(node, "time").unwrap(), is);
    assert!(is > 1.0 && is < 400.0, "{is}");
}

#[test]
fn what_a_persons_edit_or_cue_needs_stays_and_still_lands() {
    let mut t = tried(false);
    t.stage.play_to(100);
    // They would be heard before their moment, so all of them wait.
    let later = When::AtBar(13);
    let make_clip = |t: &mut Tried, bar: i64| {
        let clip = t.stage.make_steps(|song| song.new_id(Kind::Clip));
        let fields = [
            ("in", t.tracks[1].into()),
            ("name", "New".into()),
            ("loop", song::Value::Time(Ticks(BAR))),
            ("from", song::Value::Time(Ticks(0))),
            ("at", song::Value::Time(Ticks(bar * BAR))),
            ("for", song::Value::Time(Ticks(BAR))),
        ];
        let made = edit(
            &mut t.stage,
            Step::make(clip, fields),
            agent("a1", When::AtBar(13)),
        );
        (clip, made)
    };
    let (edited, first) = make_clip(&mut t, 9);
    let (launched, second) = make_clip(&mut t, 10);
    let (_, third) = make_clip(&mut t, 11);
    let waited = waits(&t.stage);
    let note = t.stage.make_steps(|song| song.new_id(Kind::Note));
    let fields = [
        ("in", edited.into()),
        ("at", song::Value::Time(Ticks(0))),
        ("pitch", 60i64.into()),
        ("len", song::Value::Time(Ticks(240))),
        ("vel", 100i64.into()),
    ];
    let mine = edit(&mut t.stage, Step::make(note, fields), person(later));
    let launch = Act::Launch { clip: launched };
    let my_cue = cue(&mut t.stage, launch, person(later));
    assert!([first, second, third].iter().all(|n| waited.contains(n)));

    let stopped = stops(&mut t.stage);
    assert_eq!(stopped.cancelled, [third]);
    assert_eq!(stopped.stays, [first, second]);
    assert_eq!(
        waits(&t.stage),
        [first, second, mine, my_cue].into_iter().collect()
    );
    let landed = t.stage.play_to(13 * SAMPLES);
    let landed: Vec<u64> = landed.into_iter().flat_map(|one| one.edits).collect();
    assert_eq!(landed, [first, second, mine]);
    assert!(t.stage.sound().get(note).is_some());
}

/// A person changed the same knob since, and that's heard. The agent's was never heard, and never is.
#[test]
fn where_a_person_changed_the_same_thing_since_theirs_stays() {
    for (others, takes_back) in [(0, false), (1, false), (3, true), (0, true)] {
        let mut t = tried(false);
        t.stage.play_to(100);
        let untouched = plain(t.stage.sound());
        let drums = level(&t.stage, t.tracks[1]);
        for n in 0..others {
            let x = -30.0 - f64::from(n);
            let step = Step::set(drums, "set.level", x);
            edit(&mut t.stage, step, agent("a2", When::Bar));
        }
        let theirs = Step::set(t.filter, "set.resonance", 30.0);
        let theirs = edit(&mut t.stage, theirs, agent("a1", When::FourBars));
        let mine = Step::set(t.filter, "set.resonance", 60.0);
        let mine = edit(&mut t.stage, mine, person(When::Now));
        if takes_back {
            t.undoes(mine);
        }
        assert!(waits(&t.stage).contains(&theirs));
        // Taking theirs back, the person has heard the agent's early. That goes again.
        let sound = match takes_back {
            true => untouched,
            false => plain(t.stage.sound()),
        };
        let stopped = stops(&mut t.stage);
        // What the person has put another value in the place of can't be undone, and needn't be.
        let count = others as usize + usize::from(takes_back);
        assert_eq!(stopped.cancelled.len(), count);
        assert_eq!(stopped.stays, [0u64; 0]);
        assert_eq!(waits(&t.stage), BTreeSet::new());
        assert_eq!(plain(t.stage.sound()), sound);
        assert_eq!(plain(t.stage.song().records()), sound);
        t.stage.play_to(6 * SAMPLES);
        assert_eq!(plain(t.stage.sound()), sound);
    }
}

/// The song went back to bar 1 by an agent's cue for bar 4, and what keeps a loop going isn't anybody's.
#[test]
fn the_song_itself_stops_only_if_told_to_and_the_loop_stays() {
    let mut t = tried(false);
    let bars = Loops::These {
        from: Ticks(0),
        to: Ticks(2 * BAR),
    };
    cue(&mut t.stage, Act::Loop(bars), agent("a1", When::Now));
    t.stage.play_to(100);
    let stop = cue(&mut t.stage, Act::Stop, agent("a2", When::FourBars));
    let loops = t.stage.looping();
    let stopped = stops(&mut t.stage);
    assert_eq!(stopped.cancelled, [stop]);
    assert_eq!((stopped.undo, stopped.song), (None, false));
    assert!(t.stage.is_playing() && t.stage.looping() == loops);
    t.stage.play_to(5 * SAMPLES);
    assert_eq!(t.stage.now().song, Ticks(BAR));

    let stopped = t.stage.stop_agents(by("a2"), true).unwrap();
    assert!(stopped.song && !t.stage.is_playing());
    let landed = stopped.landed.unwrap();
    assert_eq!(landed.stopped_by, Some(Who::new("a2")));
    assert_eq!(landed.turn.unwrap().at, Ticks(BAR));
    assert_eq!(t.stage.looping(), loops);
    // It stands still already.
    let again = t.stage.stop_agents(by("a2"), true).unwrap();
    assert_eq!(again, StoppedAgents::default());
}

/// One of those cancelled needs a person's edit that still waits, so they can't all land now. Another mustn't be heard meanwhile.
#[test]
fn a_cancelled_edit_is_never_heard_while_another_waits() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let later = When::AtBar(13);
    let resonance = Step::set(t.filter, "set.resonance", 30.0);
    let first = edit(&mut t.stage, resonance, agent("a1", later));
    let drums = level(&t.stage, t.tracks[1]);
    let quiet = Step::set(drums, "set.level", -20.0);
    edit(&mut t.stage, quiet, person(When::Now));
    let loud = Step::set(drums, "set.level", 0.0);
    let loud = edit(&mut t.stage, loud, agent("a1", When::FourBars));
    let clip = t.stage.make_steps(|song| song.new_id(Kind::Clip));
    let fields = [
        ("in", t.tracks[1].into()),
        ("name", "New".into()),
        ("loop", song::Value::Time(Ticks(BAR))),
        ("from", song::Value::Time(Ticks(0))),
        ("at", song::Value::Time(Ticks(9 * BAR))),
        ("for", song::Value::Time(Ticks(BAR))),
    ];
    edit(&mut t.stage, Step::make(clip, fields), person(later));
    let longer = Step::set(clip, "for", song::Value::Time(Ticks(2 * BAR)));
    let longer = edit(&mut t.stage, longer, agent("a1", later));
    let is = |t: &Tried| t.stage.sound().value(drums, "set.level");
    assert_eq!(is(&t), Some((-20.0).into()));
    let stopped = stops(&mut t.stage);
    assert_eq!(stopped.cancelled, [first, loud, longer]);
    for bar in 1..16 {
        t.stage.play_to(bar * SAMPLES + 50);
        assert_eq!(is(&t), Some((-20.0).into()), "bar {bar}");
    }
}

/// Taking back an agent's edit is the person's own, though it waits with that edit where the same thing was changed in between.
#[test]
fn what_a_person_has_cancelled_stays_cancelled() {
    let mut t = tried(false);
    t.stage.play_to(100);
    let level = level(&t.stage, t.tracks[1]);
    let sets = |x: f64| Step::set(level, "set.level", x);
    let theirs = edit(&mut t.stage, sets(-30.0), agent("a1", When::FourBars));
    let mine = edit(&mut t.stage, sets(-10.0), person(When::Now));
    t.undoes(mine);
    let undo = t.stage.cancel(theirs, by("p1")).unwrap().undo.unwrap();
    let stopped = stops(&mut t.stage);
    assert_eq!((stopped.undo, stopped.cancelled), (None, vec![]));
    assert!(t.stage.song().undone_by(undo).is_none());
    assert!(waits(&t.stage).contains(&undo));
    t.stage.play_to(6 * SAMPLES);
    assert_eq!(waits(&t.stage), BTreeSet::new());
    assert_eq!(t.stage.sound().value(level, "set.level"), Some(0.0.into()));
}
