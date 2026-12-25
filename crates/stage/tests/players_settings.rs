//! Settings that players move, with the program's own nodes. The test says what each loop gives and when that comes. At 120 beats a
//! minute in 4/4, a bar is 3,840 ticks and 96,000 samples.
use common::{by, finds};
use nodes as _;
use players::{Gave, Moves, Note, Point, Setting, Stopped, Then};
use song::{Id, Kind, Song, Step, Value, Who};
use stage::{
    Act, Ask, Ended, IsSet, Landed, LoopPlays, Mover, PlayerIs, PlayersSetting, Stage, Taker, Told,
    When,
};
use time::Ticks;
use translator::Translator;

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

struct Tried {
    stage: Stage,
    filter: Id,
    tracks: [Id; 2],
    clips: [Id; 2],
    /// One on each clip.
    players: [Id; 2],
}

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

fn make(id: Id, fields: &[(&'static str, Value)]) -> Step {
    Step::make(id, fields.iter().cloned())
}

/// The cutoff goes from 100 Hz to 200 Hz in the first bar. In the arrangement, or in this clip.
fn curve(song: &mut Song, filter: Id, clip: Option<Id>) -> Vec<Step> {
    let curve = song.new_id(Kind::Curve);
    let mut fields = vec![("node", filter.into()), ("setting", "cutoff".into())];
    fields.extend(clip.map(|clip| ("in", clip.into())));
    let mut steps = vec![make(curve, &fields)];
    for (at, value) in [(0, 100.0), (BAR, 200.0)] {
        let fields = [
            ("in", curve.into()),
            ("at", time(at)),
            ("value", value.into()),
            ("then", "line".into()),
        ];
        steps.push(make(song.new_id(Kind::Point), &fields));
    }
    steps
}

/// Two tracks, each with a clip that goes round every bar for eight, and a player on each. The first has a filter that automation
/// moves.
fn tried(in_the_clip: bool) -> Tried {
    let mut song = Song::new(translator::nodes());
    let filter = song.new_id(Kind::Node);
    let mut all = vec![];
    for (n, name) in ["Bass", "Drums"].into_iter().enumerate() {
        let (track, steps) = song.new_track(name, n as i64 + 1, 1.0);
        let [clip, note, player] = [Kind::Clip, Kind::Note, Kind::Player].map(|k| song.new_id(k));
        song.edit(steps, by("p1")).unwrap();
        let clips = [
            ("in", track.into()),
            ("name", "Riff".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(8 * BAR)),
        ];
        let notes = [
            ("in", clip.into()),
            ("at", time(0)),
            ("pitch", 36i64.into()),
            ("len", time(2 * BAR)),
            ("vel", 100i64.into()),
        ];
        let its = [
            ("on", clip.into()),
            ("name", format!("Mover {n}").into()),
            ("code", format!("// {n}").into()),
            ("seed", 7i64.into()),
            ("by", "Agent".into()),
        ];
        let steps = vec![make(clip, &clips), make(note, &notes), make(player, &its)];
        song.edit(steps, by("p1")).unwrap();
        all.push((track, clip, player));
    }
    let fields = [
        ("in", all[0].0.into()),
        ("is", "filter".into()),
        ("name", "Filter".into()),
        ("on", true.into()),
    ];
    let mut steps = vec![make(filter, &fields)];
    steps.extend(curve(&mut song, filter, in_the_clip.then_some(all[0].1)));
    song.edit(steps, by("p1")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    Tried {
        stage,
        filter,
        tracks: [all[0].0, all[1].0],
        clips: [all[0].1, all[1].1],
        players: [all[0].2, all[1].2],
    }
}

type Went = Option<Result<Gave, Stopped>>;

fn sets(name: &str, moves: Moves) -> Gave {
    Gave {
        set: vec![(name.into(), moves)],
        ..Gave::default()
    }
}

fn to(value: f64) -> Moves {
    Moves::To(Setting::Number(value))
}

/// It gives only this.
fn cutoff(value: f64) -> Went {
    Some(Ok(sets("Filter.cutoff", to(value))))
}

impl Tried {
    fn cue(&mut self, acts: Vec<Act>) {
        let ask = Ask::agent(by("a1")).at(When::Now);
        self.stage.cue("it", acts, ask).unwrap();
    }

    fn starts(&self, which: usize) -> Act {
        let player = self.players[which];
        Act::StartPlayer { player }
    }

    fn ends(&self, which: usize) -> Act {
        let player = self.players[which];
        Act::EndPlayer { player }
    }

    fn gives_back(&self) -> Act {
        let (node, setting) = (self.filter, "cutoff".into());
        Act::GiveBack { node, setting }
    }

    /// Plays on up to this many bars, and answers at once with what this gives for a player and its loop. Gives all that landed.
    fn plays_on(&mut self, bars: f64, answer: impl Fn(usize, u64) -> Went) -> Vec<Landed> {
        let to = (bars * SAMPLES as f64) as i64;
        let mut all = vec![];
        loop {
            for (id, ask) in self.stage.loops_to_run() {
                let which = usize::from(!ask.code.contains('0'));
                if let Some(went) = answer(which, ask.n) {
                    all.extend(self.stage.loop_came(id, went, &finds));
                }
            }
            if self.stage.played() >= to {
                return all;
            }
            let next = (self.stage.played() + 480).min(to);
            all.extend(self.stage.play_to_next(next));
        }
    }

    /// In whole Hz.
    fn is(&self) -> f32 {
        self.stage.is_at(self.filter, "cutoff").unwrap().round()
    }

    fn mover(&self) -> Option<Mover> {
        let mut all = self.stage.moving(&mut Translator::default());
        all.pop().and_then(|one| one.by)
    }

    /// The number of the player that has it, if one does.
    fn has(&self) -> Option<usize> {
        let line = self.stage.settings().pop()?;
        let Taker::Player { player } = line.line.by else {
            return None;
        };
        self.players.iter().position(|one| *one == player)
    }

    fn how(&self, which: usize) -> Vec<PlayersSetting> {
        let all = self.stage.settings_of(self.players[which]);
        all.into_iter().map(|(_, _, how)| how).collect()
    }

    /// A person turns the knob to this. The edit's number.
    fn turns(&mut self, x: f64) -> u64 {
        let who = Who::new("p1");
        self.stage.turns(self.filter, "cutoff", x.into(), &who);
        self.edits(Step::set(self.filter, "set.cutoff", x))
    }

    fn edits(&mut self, step: Step) -> u64 {
        let asked = self.stage.edit(vec![step], Ask::person(by("p1")));
        asked.unwrap().unwrap().number
    }

    fn undoes(&mut self, number: u64) -> u64 {
        let ask = Ask::person(by("p1"));
        self.stage.undo(number, ask).unwrap().number
    }

    fn failed(&self, which: usize) -> String {
        match self.stage.player(self.players[which]) {
            PlayerIs::Ended {
                how: Ended::Failed { why, .. } | Ended::DidntStart(why),
                ..
            } => why,
            other => panic!("it's {other:?}"),
        }
    }

    fn runs(&self, which: usize) -> bool {
        let is = self.stage.player(self.players[which]);
        matches!(is, PlayerIs::Running { .. })
    }
}

#[test]
fn a_player_moves_a_setting_and_late_or_stopped_it_stays_until_its_given_back() {
    let mut t = tried(false);
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let line = vec![
        point(0.0, 500.0, Then::Line),
        point(2.0, 1_000.0, Then::Hold),
    ];
    let gives = |_, n| match n {
        1 => cutoff(500.0),
        2 => Some(Ok(sets("Filter.cutoff", Moves::Along(line.clone())))),
        3 => None, // late
        _ => cutoff(300.0),
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    let (player, who) = (t.players[0], Who::new("a1"));
    assert_eq!(t.mover(), Some(Mover::Player { player, who }));
    t.plays_on(1.25, gives);
    assert!((600.0..900.0).contains(&t.is()), "{}", t.is());
    t.plays_on(1.75, gives);
    assert_eq!(t.is(), 1_000.0);
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (1_000.0, Some(0)));
    t.plays_on(3.5, gives);
    assert_eq!(t.is(), 300.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(4.5, gives);
    assert_eq!((t.is(), t.has()), (300.0, None));
    let line = &t.stage.settings()[0].line;
    assert!(matches!(line.by, Taker::Left { .. }), "{line:?}");
    assert_eq!(line.who, Who::new("a1"));
    t.cue(vec![t.gives_back()]);
    t.plays_on(4.6, gives);
    assert_eq!(t.is(), 200.0);
    assert!(t.stage.settings().is_empty());
}

#[test]
fn one_that_only_moves_settings_lets_no_written_note_go() {
    let mut t = tried(false);
    let gives = |_, n| match n {
        3 => None,
        n => cutoff(300.0 + n as f64),
    };
    t.cue(vec![t.starts(0)]);
    let mut landed = t.plays_on(4.5, gives);
    assert_eq!(t.is(), 305.0);
    t.cue(vec![t.ends(0)]);
    landed.extend(t.plays_on(5.0, gives));
    let lets_go = |l: &Landed| !l.afresh.is_empty() || !l.loops.is_empty();
    assert!(!landed.iter().any(lets_go), "{landed:?}");
    let performed = t.stage.performed(Ticks(0));
    let by = performed.players.get(&t.tracks[0]);
    assert!(by.is_none_or(|by| by.given.is_none() && by.over.0 < 0));
}

#[test]
fn a_hand_takes_it_and_only_an_undo_or_a_new_start_gives_it_to_the_player_again() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let edit = t.turns(900.0);
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (900.0, None));
    let by = Who::new("p1");
    assert_eq!(t.how(0), [PlayersSetting::Held { by }]);
    let undo = t.undoes(edit);
    t.plays_on(2.6, gives);
    assert_eq!(t.is(), 500.0);
    assert_eq!(t.how(0), [PlayersSetting::Heard]);
    t.undoes(undo);
    t.plays_on(3.5, gives);
    assert_eq!(t.is(), 900.0);
    // Given back it goes to its automation, and not to the player, however many loops that still gives.
    t.cue(vec![t.gives_back()]);
    t.plays_on(5.5, gives);
    assert_eq!(t.is(), 200.0);
    let by = Who::new("a1");
    assert_eq!(t.how(0), [PlayersSetting::GivenBack { by }]);
    t.cue(vec![t.starts(0)]);
    t.plays_on(6.5, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
}

/// It begins before the player gives anything, so there's nothing of the player's under it.
#[test]
fn a_hand_that_was_there_first_keeps_it_when_it_lets_go() {
    let mut t = tried(false);
    let who = Who::new("p1");
    t.stage.turns(t.filter, "cutoff", 700.0.into(), &who);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    assert_eq!(t.is(), 700.0);
    t.edits(Step::set(t.filter, "set.cutoff", 800.0));
    t.plays_on(2.5, |_, _| cutoff(500.0));
    assert_eq!((t.is(), t.has()), (800.0, None));
}

#[test]
fn after_a_jump_by_hand_it_stays_until_the_next_loop_is_ready_and_slides_from_there() {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    t.stage.jump(Ticks(5 * BAR + BAR / 2));
    t.plays_on(1.6, |_, _| None);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    t.stage.jump(Ticks(6 * BAR + BAR / 4));
    let landed = t.plays_on(1.7, |_, _| cutoff(900.0));
    let settings = landed.iter().flat_map(|l| &l.settings);
    assert_eq!(settings.count(), 1, "one plan for it");
    assert_eq!(t.is(), 900.0);
    let performed = t.stage.performed(Ticks(0));
    let IsSet::Loop { before, .. } = &performed.settings[&t.filter]["cutoff"] else {
        panic!("{:?}", performed.settings);
    };
    assert_eq!(before.number().map(f64::round), Some(500.0));
}

#[test]
fn the_one_started_last_is_heard_also_while_its_late_and_the_other_once_it_stops() {
    let mut t = tried(false);
    let gives = |which: usize, n| match (which, n) {
        (1, 2) => None,
        _ => cutoff([300.0, 600.0][which]),
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    t.cue(vec![t.starts(1)]);
    t.plays_on(0.7, gives);
    assert_eq!((t.is(), t.has()), (600.0, Some(1)));
    assert_eq!(t.how(0), [PlayersSetting::Other(t.players[1])]);
    // New code doesn't make the first one newer.
    t.edits(Step::set(t.players[0], "code", "// 0, better"));
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (600.0, Some(1)));
    t.cue(vec![t.ends(1)]);
    t.plays_on(2.6, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
    t.cue(vec![t.starts(1)]);
    t.plays_on(2.8, gives);
    assert_eq!(t.has(), Some(1));
    t.cue(vec![t.starts(0)]);
    t.plays_on(3.0, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
}

#[test]
fn a_launch_gives_back_what_the_clip_automates_and_its_own_player_keeps_it() {
    let mut t = tried(true);
    let gives = |which: usize, _| cutoff([300.0, 600.0][which]);
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    t.cue(vec![t.starts(1)]);
    t.plays_on(1.5, gives);
    assert_eq!(t.has(), Some(1));
    let clip = t.clips[0];
    t.cue(vec![Act::Launch { clip }]);
    t.plays_on(3.5, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
    let how = t.how(1);
    assert!(
        matches!(how[..], [PlayersSetting::GivenBack { .. }]),
        "{how:?}"
    );
    // Without its own player, the automation of the clip is heard.
    t.cue(vec![t.ends(0), t.gives_back()]);
    t.plays_on(4.0, gives);
    assert!(t.is() <= 200.0, "{}", t.is());
}

#[test]
fn a_name_stays_what_it_was_found_as_until_there_is_new_code() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let renamed = t.edits(Step::set(t.filter, "name", "Low"));
    t.plays_on(3.5, gives);
    assert_eq!((t.runs(0), t.is()), (true, 500.0));
    t.undoes(renamed);
    // Without the node, it goes on with the rest.
    let gone = t.edits(Step::Remove(t.filter));
    t.plays_on(4.5, gives);
    assert!(t.runs(0));
    t.undoes(gone);
    t.plays_on(5.7, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    t.edits(Step::set(t.filter, "name", "Low"));
    t.edits(Step::set(t.players[0], "code", "// 0, better"));
    t.plays_on(7.5, gives);
    assert_eq!(t.failed(0), "There's no Filter.cutoff");
}

/// The first loop of new code is asked for before an edit that lands with it, such as one that makes the node.
#[test]
fn names_that_arent_heard_yet_are_found_in_the_song() {
    let mut t = tried(false);
    t.plays_on(0.1, |_, _| None);
    let ask = Ask::agent(by("a1")).at(When::Bar);
    let rename = vec![Step::set(t.filter, "name", "Low")];
    t.stage.edit(rename, ask).unwrap();
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, |_, _| Some(Ok(sets("Low.cutoff", to(500.0)))));
    assert_eq!(t.is(), 500.0);
}

#[test]
fn a_value_past_the_range_becomes_its_end_and_what_makes_no_sense_is_an_error() {
    let text = |text: &str| Moves::To(Setting::Text(text.into()));
    let tries = |name: &str, moves: Moves| {
        let mut t = tried(false);
        t.cue(vec![t.starts(0)]);
        t.plays_on(0.5, |_, _| Some(Ok(sets(name, moves.clone()))));
        t
    };
    let t = tries("Filter.cutoff", text("1.2 kHz"));
    assert_eq!(t.is(), 1_200.0);
    let t = tries("Filter.kind", text("High"));
    let kind = t.stage.is_stored_at(t.filter, "kind");
    assert_eq!(kind, Some("High".into()));

    let t = tries("Filter.cutoff", to(1e9));
    assert_eq!(t.is(), 20_000.0);
    let PlayerIs::Running {
        in_loop: Some(one), ..
    } = t.stage.player(t.players[0])
    else {
        panic!("it doesn't run");
    };
    assert!(matches!(one.plays, LoopPlays::Given(_)));
    let [right] = &one.put_right[..] else {
        panic!("{:?}", one.put_right);
    };
    assert_eq!(right.gave, "1000000000");
    assert_eq!(right.is, 20_000.0.into());

    let mut t = tries("Filter.cutoff", text("400 Bananas"));
    let why = t.failed(0);
    assert!(why.contains("\"400 Bananas\""), "{why}");
    let mut told = t.stage.take_news().into_iter();
    assert!(told.any(|news| matches!(news.what, Told::PlayerDidntStart { .. })));

    // Two names can be the same setting. Here it's the same name twice.
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    let mut twice = sets("Filter.cutoff", to(1.0));
    twice.set.push(("Filter.cutoff".into(), to(2.0)));
    t.plays_on(0.5, |_, _| Some(Ok(twice.clone())));
    assert!(t.failed(0).contains("are the same setting"));
}

/// What a player gives for notes doesn't come and go with what it gives for settings.
#[test]
fn notes_and_settings_are_given_apart() {
    let mut t = tried(false);
    let note = Note {
        at: 0.0,
        pitch: 60.0,
        length: 1.0,
        velocity: 90.0,
    };
    let gives = |_, n| {
        let set = match n {
            3 => vec![],
            _ => vec![("Filter.cutoff".to_string(), to(500.0))],
        };
        let notes = matches!(n, 2 | 3).then(|| vec![note.clone()]);
        Some(Ok(Gave {
            notes,
            set,
            ..Gave::default()
        }))
    };
    let given = |t: &Tried| {
        let performed = t.stage.performed(Ticks(0));
        let by = performed.players.get(&t.tracks[0]);
        by.is_some_and(|by| by.given.is_some())
    };
    t.cue(vec![t.starts(0)]);
    for (bars, notes, has) in [
        (0.5, false, Some(0)),
        (1.5, true, Some(0)),
        (2.5, true, None),
        (3.5, false, Some(0)),
    ] {
        t.plays_on(bars, gives);
        let is = (given(&t), t.has(), t.is());
        assert_eq!(is, (notes, has, 500.0), "after {bars} bars");
    }
}

/// Nothing lands then, so nothing else would ask who has it now.
#[test]
fn a_turn_that_still_waits_can_be_undone_and_the_player_has_it_again_at_once() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let who = Who::new("p1");
    t.stage.turns(t.filter, "cutoff", 900.0.into(), &who);
    let step = Step::set(t.filter, "set.cutoff", 900.0);
    let ask = Ask::person(by("p1")).at(When::Bar);
    let edit = t.stage.edit(vec![step], ask).unwrap().unwrap();
    assert!(edit.waiting.is_some());
    t.plays_on(1.6, gives);
    assert_eq!(t.is(), 900.0);
    t.undoes(edit.number);
    assert_eq!((t.has(), t.how(0)), (Some(0), vec![PlayersSetting::Heard]));
    assert!(t.stage.loops_moved().is_some(), "and there's a plan for it");
}

/// Its loop is in the middle of a line, and it doesn't go on along that when the song went elsewhere.
#[test]
fn after_a_jump_a_line_stops_where_it_was() {
    let mut t = tried(false);
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let line = vec![
        point(0.0, 500.0, Then::Line),
        point(4.0, 1_000.0, Then::Hold),
    ];
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, n| match n {
        1 | 2 => Some(Ok(sets("Filter.cutoff", Moves::Along(line.clone())))),
        _ => None,
    });
    let was = t.is();
    assert!((600.0..900.0).contains(&was), "{was}");
    t.stage.jump(Ticks(5 * BAR + BAR / 4));
    t.plays_on(1.8, |_, _| None);
    assert_eq!((t.is(), t.has()), (was, Some(0)));
}

/// It slides from there, and not from where its loop began.
#[test]
fn a_player_that_gets_it_back_in_the_same_loop_begins_where_the_hand_was() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.3, gives);
    let edit = t.turns(900.0);
    t.plays_on(1.5, gives);
    t.undoes(edit);
    t.plays_on(1.6, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    let performed = t.stage.performed(Ticks(0));
    let IsSet::Loop { before, .. } = &performed.settings[&t.filter]["cutoff"] else {
        panic!("{:?}", performed.settings);
    };
    assert_eq!(before.number().map(f64::round), Some(900.0));
}

#[test]
fn a_launch_also_counts_for_its_player_that_has_no_loop_yet() {
    let mut t = tried(true);
    t.cue(vec![t.starts(0)]);
    // Its code is still busy with the first loop.
    let [(first, _)] = &t.stage.loops_to_run()[..] else {
        panic!("one loop to run");
    };
    let first = *first;
    t.cue(vec![t.starts(1)]);
    t.plays_on(0.2, |_, _| cutoff(600.0));
    assert_eq!(t.has(), Some(1));
    let clip = t.clips[0];
    t.cue(vec![Act::Launch { clip }]);
    t.stage.loop_came(first, cutoff(300.0).unwrap(), &finds);
    t.plays_on(2.5, |which, _| cutoff([300.0, 600.0][which]));
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
}

/// The player isn't there any more when the hand's turn is undone, so it's where the hand took it.
#[test]
fn an_undone_turn_leaves_it_where_a_player_that_has_stopped_had_it() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let edit = t.turns(900.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(2.5, gives);
    assert_eq!(t.is(), 900.0);
    t.undoes(edit);
    t.plays_on(2.6, gives);
    assert_eq!((t.is(), t.has()), (500.0, None));
}

/// One more node on the first track, called Both. A Multiply's amount is in %, and a Drive's is in dB.
fn with_a(is: &'static str) -> (Tried, Id) {
    let mut t = tried(false);
    let node = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.tracks[0].into()),
        ("is", is.into()),
        ("name", "Both".into()),
        ("on", true.into()),
    ];
    t.edits(make(node, &fields));
    (t, node)
}

fn amount(value: f64) -> Went {
    Some(Ok(sets("Both.amount", to(value))))
}

/// 90 % would become 36 dB, the end of the range.
#[test]
fn a_number_for_a_node_that_was_swapped_since_is_never_heard_in_another_unit() {
    let (mut t, node) = with_a("multiply");
    let stored = t.stage.is_stored_at(node, "amount");
    let gives = |_, n| match n {
        1 => Some(Ok(Gave {
            notes: Some(vec![]),
            ..Gave::default()
        })),
        2 => amount(90.0),
        _ => amount(20.0),
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.95, gives);
    assert_eq!(t.stage.is_stored_at(node, "amount"), stored);
    t.edits(Step::set(node, "is", "drive"));
    let stored = t.stage.is_stored_at(node, "amount");
    t.plays_on(1.05, gives);
    assert_eq!(t.stage.is_stored_at(node, "amount"), stored);
    assert_eq!((t.has(), t.how(0)), (None, vec![PlayersSetting::IsGone]));
    // The next loop is made for what's there now.
    t.plays_on(2.05, gives);
    let is = t.stage.is_stored_at(node, "amount");
    assert_eq!((is, t.has()), (Some(20.0.into()), Some(0)));
}

#[test]
fn a_player_that_has_a_setting_when_its_node_is_swapped_is_heard_again_from_the_next_loop_on() {
    let (mut t, node) = with_a("multiply");
    let gives = |_, _| amount(20.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    assert_eq!(t.has(), Some(0));
    t.edits(Step::set(node, "is", "drive"));
    let stored = t.stage.sound().value(node, "set.amount");
    t.plays_on(1.7, gives);
    assert_eq!(t.stage.is_stored_at(node, "amount"), stored);
    assert_eq!(t.how(0), [PlayersSetting::IsGone]);
    t.plays_on(3.5, gives);
    let is = t.stage.is_stored_at(node, "amount");
    assert_eq!((is, t.has()), (Some(20.0.into()), Some(0)));
    assert_eq!(t.how(0), [PlayersSetting::Heard]);
}

/// The first turn was undone, so the player had it when the hand came again.
#[test]
fn a_second_turn_that_is_undone_leaves_it_where_the_player_had_it_then() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let first = t.turns(900.0);
    t.plays_on(1.6, gives);
    t.undoes(first);
    t.plays_on(1.8, gives);
    let second = t.turns(3_000.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(2.5, gives);
    assert_eq!(t.is(), 3_000.0);
    t.undoes(second);
    t.plays_on(2.7, gives);
    assert_eq!((t.is(), t.has()), (500.0, None));
}

#[test]
fn a_player_that_someone_else_starts_again_moves_its_settings_for_them() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let ask = Ask::agent(by("a2")).at(When::Now);
    t.stage.cue("it", vec![t.starts(0)], ask).unwrap();
    t.plays_on(3.5, gives);
    let (player, who) = (t.players[0], Who::new("a2"));
    assert_eq!(t.mover(), Some(Mover::Player { player, who }));
}

/// What a player gave for this node is heard, and then the node is swapped. Gives what's heard before and after, and how it is.
fn swapped(
    [was, is]: [&'static str; 2],
    setting: &str,
    gave: Setting,
) -> ([Option<Value>; 2], PlayersSetting) {
    let (mut t, node) = with_a(was);
    let name = format!("Both.{setting}");
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| Some(Ok(sets(&name, Moves::To(gave.clone())))));
    let before = t.stage.is_stored_at(node, setting);
    t.edits(Step::set(node, "is", is));
    t.plays_on(1.7, |_, _| None);
    let after = t.stage.is_stored_at(node, setting);
    let how = t.how(0);
    ([before, after], how[0].clone())
}

#[test]
fn whole_numbers_and_choices_are_heard_and_a_swapped_node_never_gets_what_it_cant_have() {
    let four = Setting::Number(4.0);
    let ([before, _], _) = swapped(["phaser", "filter"], "dips", four);
    assert_eq!(before, Some(Value::Whole(4)));

    // The other node has other choices, and it plays its own.
    let high = Setting::Text("High".into());
    let ([before, after], how) = swapped(["filter", "noise"], "kind", high);
    assert_eq!(before, Some("High".into()));
    assert_eq!((after, how), (Some("White".into()), PlayersSetting::IsGone));

    // In the same unit it goes on, but never past the other's range.
    let most = Setting::Number(120.0);
    let ([before, after], how) = swapped(["echo", "phaser"], "feedback", most);
    assert_eq!(before, Some(120.0.into()));
    assert_eq!((after, how), (Some(90.0.into()), PlayersSetting::Heard));
}
