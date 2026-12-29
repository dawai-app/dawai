//! Players on a setting, with the program's own nodes. They run for each of the song's fours of bars.
use common::{by, finds, movers::*};
use nodes as _;
use players::{Ask as Asked, Gave, Moves, Point, Setting, Then, To};
use song::{Id, Kind, Step, Value, Who};
use stage::{
    Act, Ask, Ended, EndedByIt, Loops, PlayerIs, PlayersSetting, Stage, Taker, Told, When,
};
use time::Ticks;

mod common;

fn on_the_cutoff(t: &mut Tried, code: &str) -> Id {
    on_a(t, t.filter, "cutoff", code)
}

fn on_a(t: &mut Tried, node: Id, setting: &'static str, code: &str) -> Id {
    let player = t.stage.make_steps(|song| song.new_id(Kind::Player));
    let fields = [
        ("on", node.into()),
        ("setting", setting.into()),
        ("name", code.into()),
        ("code", code.into()),
        ("seed", 7i64.into()),
        ("by", "Agent".into()),
    ];
    t.edits(make(player, &fields));
    player
}

fn start(player: Id) -> Act {
    Act::StartPlayer { player }
}

fn end(player: Id) -> Act {
    Act::EndPlayer { player }
}

fn gives(value: Moves) -> Went {
    let value = Some(value);
    Some(Ok(Gave {
        value,
        ..Gave::default()
    }))
}

/// Plays on up to this many bars. Each loop that's asked for is answered at once, if this has an answer. Gives what was asked.
fn plays(t: &mut Tried, bars: f64, answer: impl Fn(&Asked) -> Went) -> Vec<Asked> {
    let to = (bars * SAMPLES as f64) as i64;
    let mut all = vec![];
    loop {
        for (id, ask) in t.stage.loops_to_run() {
            if let Some(went) = answer(&ask) {
                t.stage.loop_came(id, went, &finds);
            }
            all.push(ask);
        }
        if t.stage.played() >= to {
            return all;
        }
        assert!(t.stage.is_playing(), "the song has stopped");
        let next = (t.stage.played() + 480).min(to);
        t.stage.play_to_next(next);
    }
}

/// The player that has the cutoff.
fn has(stage: &Stage) -> Option<Id> {
    let all = stage.settings();
    all.into_iter().find_map(|one| match one.line.by {
        Taker::Player { player } => Some(player),
        _ => None,
    })
}

fn in_short(all: &[Asked]) -> Vec<(u64, i64, f64)> {
    all.iter().map(|ask| (ask.n, ask.bar, ask.beats)).collect()
}

/// It's given what's heard, so it's 400 Hz from the first beat of its four bars, and 800 Hz from the third bar on.
fn two_steps() -> Went {
    let point = |at, value| Point {
        at,
        value: Setting::Number(value),
        then: Then::Hold,
    };
    gives(Moves::Along(vec![point(0.0, 400.0), point(8.0, 800.0)]))
}

#[test]
fn it_runs_for_each_of_the_songs_fours_of_bars_and_they_are_counted_from_a_new_signature() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    let three = t.stage.make_steps(|song| song.new_id(Kind::Signature));
    let fields = [
        ("at", time(6 * BAR)),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    t.edits(make(three, &fields));
    plays(&mut t, 0.5, |_| None);
    t.cue(vec![start(own)]);
    // It goes over to it in the middle of the first four bars, and counts from where they begin.
    let mut all = plays(&mut t, 1.5, |_| two_steps());
    assert_eq!((t.is(), has(&t.stage)), (400.0, Some(own)));
    all.extend(plays(&mut t, 2.5, |_| two_steps()));
    assert_eq!(t.is(), 800.0);
    all.extend(plays(&mut t, 4.5, |_| two_steps()));
    assert_eq!(t.is(), 400.0);
    all.extend(plays(&mut t, 7.0, |_| two_steps()));
    assert!(all.iter().all(|ask| matches!(ask.to, To::Setting)));
    // The second four are cut short after two.
    let expected = [(1, 1, 16.0), (2, 5, 8.0), (3, 7, 12.0)];
    assert_eq!(in_short(&all), expected);
}

#[test]
fn while_bars_go_round_each_time_is_another_loop_of_the_songs_own_four_bars() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    t.stage.jump(Ticks(2 * BAR));
    let (from, to) = (Ticks(2 * BAR), Ticks(3 * BAR));
    t.cue(vec![Act::Loop(Loops::These { from, to }), start(own)]);
    let all = plays(&mut t, 2.4, |ask| match ask.n {
        1 => two_steps(),
        n => gives(to_hz(n)),
    });
    // The third bar is all that's heard of its four.
    let expected = [(1, 1, 16.0), (2, 1, 16.0), (3, 1, 16.0)];
    assert_eq!(in_short(&all), expected);
    assert_eq!(t.is(), 3_000.0);
    let PlayerIs::Running { in_loop, .. } = t.stage.player(own) else {
        panic!("it runs");
    };
    assert_eq!(in_loop.unwrap().n, 3);
}

/// A thousand for each loop.
fn to_hz(n: u64) -> Moves {
    to(n as f64 * 1_000.0)
}

#[test]
fn its_heard_before_any_clips_player_also_while_its_late_and_after_a_hand() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    let answer = |ask: &Asked| match (&ask.to, ask.n) {
        (To::Setting, 2) => None,
        (To::Setting, _) => gives(to(900.0)),
        _ => cutoff(300.0),
    };
    t.cue(vec![start(own)]);
    plays(&mut t, 0.5, answer);
    // It's newer, and that doesn't help it.
    t.cue(vec![t.starts(0)]);
    plays(&mut t, 1.5, answer);
    assert_eq!((t.is(), has(&t.stage)), (900.0, Some(own)));
    assert_eq!(t.how(0), [PlayersSetting::Other(own)]);
    plays(&mut t, 5.5, answer);
    assert_eq!((t.is(), has(&t.stage)), (900.0, Some(own)), "late");
    let edit = t.turns(2_000.0);
    plays(&mut t, 6.0, answer);
    assert_eq!((t.is(), has(&t.stage)), (2_000.0, None));
    t.undoes(edit);
    plays(&mut t, 6.5, answer);
    assert_eq!((t.is(), has(&t.stage)), (900.0, Some(own)));
    // Once it stops, the next in the order is heard.
    t.cue(vec![end(own)]);
    plays(&mut t, 7.0, answer);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
}

#[test]
fn starting_another_on_the_same_setting_stops_the_first_and_its_owner_is_told() {
    let mut t = tried(false);
    let first = on_the_cutoff(&mut t, "first");
    let second = on_the_cutoff(&mut t, "second");
    let answer = |ask: &Asked| gives(to(if ask.code == "first" { 500.0 } else { 700.0 }));
    t.cue(vec![start(first)]);
    plays(&mut t, 0.5, answer);
    assert_eq!((t.is(), has(&t.stage)), (500.0, Some(first)));
    let ask = Ask::agent(by("a2")).at(When::Now);
    t.stage.cue("it", vec![start(second)], ask).unwrap();
    plays(&mut t, 1.0, answer);
    assert_eq!((t.is(), has(&t.stage)), (700.0, Some(second)));
    let how = Ended::TookOver(second);
    let PlayerIs::Ended { how: is, .. } = t.stage.player(first) else {
        panic!("it runs");
    };
    assert_eq!(is, how);
    let mut news = t.stage.take_news().into_iter();
    let told = Told::PlayerEnded { player: first, how };
    assert!(news.any(|news| news.what == told && news.to == Who::new("a1")));
}

#[test]
fn giving_its_setting_back_stops_it_and_so_does_a_launch_with_automation_for_it() {
    let mut t = tried(true);
    let own = on_the_cutoff(&mut t, "own");
    let answer = |ask: &Asked| match ask.to {
        To::Setting => gives(to(900.0)),
        _ => cutoff(300.0),
    };
    let stopped_by = |t: &Tried| match t.stage.player(own) {
        PlayerIs::Ended { how, .. } => Some(how),
        _ => None,
    };
    let a1 = Some(Ended::TookBack(Who::new("a1")));
    t.cue(vec![start(own), t.starts(0)]);
    plays(&mut t, 0.5, answer);
    assert_eq!(has(&t.stage), Some(own));
    t.cue(vec![t.gives_back()]);
    plays(&mut t, 1.5, answer);
    assert!(t.is() <= 200.0, "the clip's automation: {}", t.is());
    assert_eq!(stopped_by(&t), a1);
    assert!(t.runs(0), "a clip's goes on with the rest");

    t.cue(vec![start(own)]);
    plays(&mut t, 2.0, answer);
    assert_eq!((t.is(), has(&t.stage)), (900.0, Some(own)));
    let clip = t.clips[0];
    t.cue(vec![Act::Launch { clip }]);
    plays(&mut t, 2.5, answer);
    assert_eq!(stopped_by(&t), a1);
    // The clip's own counts as starting with it.
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));

    // Given back in the same cue, it has it from the start.
    t.cue(vec![t.gives_back(), start(own)]);
    plays(&mut t, 3.0, answer);
    assert_eq!((t.is(), has(&t.stage)), (900.0, Some(own)));
    // One that hasn't begun yet stops too.
    t.cue(vec![end(own)]);
    t.cue(vec![start(own)]);
    plays(&mut t, 3.1, |_| None);
    t.cue(vec![t.gives_back()]);
    assert_eq!(stopped_by(&t), a1);
}

#[test]
fn turning_all_automation_on_says_that_it_stopped_a_settings_own_player_and_no_other() {
    let mut t = tried(true);
    let own = on_the_cutoff(&mut t, "own");
    t.cue(vec![start(own), t.starts(0)]);
    plays(&mut t, 0.5, |ask| match ask.to {
        To::Setting => gives(to(900.0)),
        _ => cutoff(300.0),
    });
    t.cue(vec![Act::AutomationOn { track: None }]);
    let ended = EndedByIt {
        node: t.filter,
        setting: "cutoff".into(),
        who: Who::new("a1"),
        is_player: true,
    };
    assert_eq!(t.stage.turned_on().next().unwrap().ended, [ended]);
    // The clip's goes on, so it isn't said again.
    assert!(t.runs(0) && !t.stage.settings().iter().any(|one| one.has_curve));
}

#[test]
fn without_its_setting_its_gone_and_what_makes_no_sense_stops_it() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    let late = |ask: &Asked| match ask.n {
        1 => gives(to(1e9)),
        _ => gives(Moves::To(Setting::Text("400 Bananas".into()))),
    };
    t.cue(vec![start(own)]);
    plays(&mut t, 1.0, late);
    assert_eq!(t.is(), 20_000.0);
    let gone = t.edits(Step::Remove(t.filter));
    plays(&mut t, 1.5, late);
    assert_eq!(t.stage.player(own), PlayerIs::NotStarted);
    t.undoes(gone);
    plays(&mut t, 2.0, late);
    assert_eq!(
        t.stage.player(own),
        PlayerIs::NotStarted,
        "an undo starts nothing"
    );
    t.cue(vec![start(own)]);
    plays(&mut t, 4.5, late);
    let PlayerIs::Ended { how, .. } = t.stage.player(own) else {
        panic!("it runs");
    };
    let why = how.to_string();
    assert!(
        why.contains("Its setting can't be \"400 Bananas\""),
        "{why}"
    );
    assert_eq!(t.is(), 20_000.0, "it stays where it was");
}

#[test]
fn its_tried_for_the_next_two_fours_of_bars() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    plays(&mut t, 1.5, |_| None);
    let all = t.stage.loops_to_try(t.stage.song().records(), own);
    assert_eq!(in_short(&all), [(1, 1, 16.0), (2, 5, 16.0)]);
    t.cue(vec![start(own)]);
    plays(&mut t, 2.0, |_| two_steps());
    let all = t.stage.loops_to_try(t.stage.song().records(), own);
    assert_eq!(in_short(&all), [(2, 5, 16.0), (3, 9, 16.0)]);
    assert!(all.iter().all(|ask| matches!(ask.to, To::Setting)));
}

/// 90 % must never become 90 dB, whichever of the two comes first: the swap or the loop.
#[test]
fn when_its_node_is_swapped_for_one_in_another_unit_it_waits_for_new_code() {
    let (mut t, node) = with_a("multiply");
    let own = on_a(&mut t, node, "amount", "own");
    let answer = |ask: &Asked| gives(to([90.0, 80.0, 20.0][ask.n as usize - 1]));
    let is = |t: &Tried| t.stage.is_stored_at(node, "amount").unwrap();
    t.cue(vec![start(own)]);
    plays(&mut t, 1.0, answer);
    assert_eq!((is(&t), has(&t.stage)), (90.0.into(), Some(own)));
    // The second loop is asked for and answered already.
    plays(&mut t, 3.9, answer);
    t.edits(Step::set(node, "is", "drive"));
    let stored = t.stage.sound().value(node, "set.amount").unwrap();
    for bars in [3.95, 4.5, 7.5, 8.5] {
        plays(&mut t, bars, answer);
        assert_eq!(is(&t), stored, "after {bars} bars");
        let how = t.stage.settings_of(own).pop().unwrap().2;
        assert_eq!(how, PlayersSetting::IsGone);
    }
    t.edits(Step::set(own, "code", "own, in dB"));
    plays(&mut t, 12.5, |_| gives(to(20.0)));
    assert_eq!((is(&t), has(&t.stage)), (20.0.into(), Some(own)));
}

#[test]
fn put_on_another_setting_it_leaves_the_first_at_once() {
    let (mut t, node) = with_a("multiply");
    let own = on_a(&mut t, node, "amount", "own");
    let answer = |ask: &Asked| gives(to([90.0, 80.0, 1_000.0][ask.n as usize - 1]));
    t.cue(vec![start(own)]);
    plays(&mut t, 3.9, answer);
    assert_eq!(has(&t.stage), Some(own));
    let steps = vec![
        Step::set(own, "on", t.filter),
        Step::set(own, "setting", "cutoff"),
    ];
    let ask = Ask::person(by("p1"));
    t.stage.edit(steps, ask).unwrap();
    assert_eq!(has(&t.stage), None);
    assert_eq!(t.stage.settings_of(own), []);
    // What it had given already was for the other.
    plays(&mut t, 7.5, answer);
    assert_eq!((has(&t.stage), t.is()), (None, 200.0));
    plays(&mut t, 8.5, answer);
    assert_eq!((has(&t.stage), t.is()), (Some(own), 1_000.0));
}

/// One on a clip, one on a setting and one on the song. The clip is in bars 1 to 8.
#[test]
fn a_file_leaves_out_each_player_that_runs_in_its_bars() {
    let mut t = tried(false);
    let own = on_the_cutoff(&mut t, "own");
    let level = {
        let song = t.stage.song().records();
        let mut all = song.of(Kind::Node);
        let is_level = |node: &song::Record| node.get("is").and_then(Value::text) == Some("level");
        let found = all.find(|(id, node)| is_level(node) && song.track_of(*id) == Some(Id::MAIN));
        found.expect("Master has a level").0
    };
    let on_master = on_a(&mut t, level, "level", "loud");
    let on_song = t.stage.make_steps(|song| song.new_id(Kind::Player));
    let fields = [
        ("on", Id::SONG.into()),
        ("name", "all".into()),
        ("code", "all".into()),
        ("seed", 7i64.into()),
        ("by", "Agent".into()),
    ];
    t.edits(make(on_song, &fields));
    let on_clip = t.players[0];
    let answers = |ask: &Asked| match &*ask.code {
        "own" => gives(to(700.0)),
        "loud" => gives(to(-12.0)),
        _ => Some(Ok(Gave::default())),
    };
    let misses = |t: &Tried, bars: Option<(i64, i64)>, stems| -> Vec<Id> {
        let bars = bars.map(|(first, end)| (Ticks((first - 1) * BAR), Ticks((end - 1) * BAR)));
        let all = t.stage.left_out_of_a_file(bars, stems).into_iter();
        all.map(|one| one.player).collect()
    };
    let (inside, outside) = (Some((8, 10)), Some((9, 13)));
    assert_eq!(misses(&t, None, false), [], "none runs");

    t.cue(vec![t.starts(0)]);
    plays(&mut t, 1.5, answers);
    assert_eq!(misses(&t, None, false), [on_clip]);
    assert_eq!(misses(&t, inside, false), [on_clip]);
    assert_eq!(misses(&t, outside, false), []);
    // Launched, it's heard whichever bars the song is in.
    t.cue(vec![Act::Launch { clip: t.clips[0] }]);
    plays(&mut t, 2.5, answers);
    assert_eq!(misses(&t, outside, false), [on_clip]);
    t.cue(vec![t.ends(0)]);
    assert_eq!(misses(&t, None, false), []);

    // On a setting or the song it runs in all bars. Stems leave Master out by themselves.
    t.cue(vec![start(own), start(on_master), start(on_song)]);
    plays(&mut t, 4.5, answers);
    assert_eq!(misses(&t, outside, false), [own, on_master, on_song]);
    assert_eq!(misses(&t, outside, true), [own, on_song]);
    // What a hand does is in the song, so the file has it.
    t.turns(300.0);
    assert_eq!(misses(&t, None, true), [on_song]);
    t.cue(vec![end(on_song)]);
    assert_eq!(misses(&t, None, true), []);
}
