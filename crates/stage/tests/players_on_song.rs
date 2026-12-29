//! Players on the song, with the program's own nodes. They run for each of the song's fours of bars and give notes by track.
//!
//! The clip on Bass and the one on Drums go round every bar for eight bars, each with a note on its first beat.
use common::{by, finds, movers::*};
use nodes as _;
use players::{Ask as Asked, Gave, Note, To};
use song::{Id, Kind, Step};
use stage::{Act, Ask, OnTrack, Stage, When};
use time::Ticks;
use translator::{ByPlayer, Given};

mod common;

/// Its code says how it plays: each track with the pitch it gives there, such as `Bass 40 Drums 50`. Without a pitch it's silence.
fn on_the_song(t: &mut Tried, code: &str) -> Id {
    let player = t.stage.make_steps(|song| song.new_id(Kind::Player));
    let fields = [
        ("on", Id::SONG.into()),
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

/// One note on the third beat of each bar, or of its clip's.
fn notes(pitch: f64, beats: f64) -> Vec<Note> {
    let bars = (beats / 4.0).ceil() as usize;
    let note = |bar| Note {
        at: bar as f64 * 4.0 + 2.0,
        pitch,
        length: 1.0,
        velocity: 90.0,
    };
    (0..bars).map(note).collect()
}

fn as_its_code_says(ask: &Asked) -> Went {
    let mut gave = Gave::default();
    if let To::Clip(_) = ask.to {
        gave.notes = Some(notes(60.0, ask.beats));
        return Some(Ok(gave));
    }
    assert!(matches!(ask.to, To::Song));
    for part in ask.code.split(", ") {
        let (track, pitch) = part.split_once(' ').unwrap_or((part, ""));
        let its = pitch.parse().map(|pitch| notes(pitch, ask.beats));
        gave.tracks.push((track.into(), its.unwrap_or_default()));
    }
    Some(Ok(gave))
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

fn by_player(stage: &Stage, track: Id) -> Option<ByPlayer> {
    stage.performed(Ticks(0)).players.remove(&track)
}

fn given(stage: &Stage, track: Id) -> Option<Given> {
    by_player(stage, track)?.given.pop()
}

/// The pitch that a player gives each of the two tracks. Nothing if what's written plays, and 0 for silence.
fn hears(t: &Tried) -> [Option<u8>; 2] {
    t.tracks.map(|track| {
        let given = given(&t.stage, track)?;
        // The last, because what's written can play on in the first ones.
        Some(given.notes.last().map_or(0, |note| note.key))
    })
}

#[test]
fn it_gives_notes_for_tracks_and_one_that_it_leaves_out_plays_as_written() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one)]);
    let asked = plays(&mut t, 8.5, as_its_code_says);
    let short: Vec<_> = asked.iter().map(|a| (a.n, a.bar, a.beats)).collect();
    assert_eq!(short, [(1, 1, 16.0), (2, 5, 16.0), (3, 9, 16.0)]);
    let names: Vec<&str> = asked[0].tracks.iter().map(|(name, _)| &**name).collect();
    assert_eq!(names, ["Bass", "Drums"]);
    assert_eq!(hears(&t), [Some(40), None]);
    // No clip is there any more, and it's heard all the same.
    let is = by_player(&t.stage, t.tracks[0]).unwrap();
    let given = is.given[0].clone();
    assert_eq!((given.clip, given.from), (None, Ticks(8 * BAR)));
    assert_eq!((given.long, is.over), (Ticks(4 * BAR), Ticks(8 * BAR)));
}

#[test]
fn an_empty_list_is_silence_and_isnt_the_same_as_leaving_a_track_out() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Drums");
    t.cue(vec![start(one)]);
    plays(&mut t, 1.0, as_its_code_says);
    assert_eq!(hears(&t), [None, Some(0)]);
}

/// One for drums and one for bass, and then two that both give bass.
#[test]
fn the_newest_is_heard_and_the_older_one_once_that_stops_but_not_while_its_late() {
    let mut t = tried(false);
    let [both, bass] = ["Bass 40, Drums 50", "Bass 41"].map(|code| on_the_song(&mut t, code));
    t.cue(vec![start(both)]);
    plays(&mut t, 0.5, as_its_code_says);
    assert_eq!(hears(&t), [Some(40), Some(50)]);
    t.cue(vec![start(bass)]);
    // Its second and third loops never come.
    let late = |ask: &Asked| match ask.n {
        2 | 3 if ask.code == "Bass 41" => None,
        _ => as_its_code_says(ask),
    };
    plays(&mut t, 3.9, late);
    assert_eq!(hears(&t), [Some(41), Some(50)]);
    for bars in [4.1, 8.1] {
        plays(&mut t, bars, late);
        assert_eq!(hears(&t), [None, Some(50)], "after {bars} bars");
    }
    plays(&mut t, 12.1, late);
    assert_eq!(hears(&t), [Some(41), Some(50)]);
    t.cue(vec![end(bass)]);
    assert_eq!(hears(&t), [Some(40), Some(50)]);
    t.cue(vec![end(both)]);
    assert_eq!(hears(&t), [None, None]);
}

#[test]
fn the_older_one_says_which_track_the_newer_one_has() {
    let mut t = tried(false);
    let [old, new] = ["Bass 40, Drums 50", "Bass 41"].map(|code| on_the_song(&mut t, code));
    t.cue(vec![start(old)]);
    plays(&mut t, 0.5, as_its_code_says);
    assert_eq!(t.stage.not_heard(old), []);
    t.cue(vec![start(new)]);
    plays(&mut t, 1.5, as_its_code_says);
    assert_eq!(hears(&t), [Some(41), Some(50)]);
    assert_eq!(t.stage.not_heard(old), [(t.tracks[0], new)]);
    assert_eq!(t.stage.not_heard(new), []);
}

/// Where it wasn't the one heard, another goes on.
#[test]
fn a_late_one_keeps_only_the_tracks_where_it_was_heard() {
    let mut t = tried(false);
    let [both, bass] = ["Bass 40, Drums 50", "Bass 41"].map(|code| on_the_song(&mut t, code));
    t.cue(vec![start(both)]);
    t.cue(vec![start(bass)]);
    let late = |ask: &Asked| match ask.n {
        1 => as_its_code_says(ask),
        _ if ask.code == "Bass 41" => as_its_code_says(ask),
        _ => None,
    };
    plays(&mut t, 4.1, late);
    assert_eq!(hears(&t), [Some(41), None]);
    // The newest stops, and the late one was never heard there, so what's written plays.
    t.cue(vec![end(bass)]);
    assert_eq!(hears(&t), [None, None]);
}

#[test]
fn one_that_has_never_been_ready_takes_no_track() {
    let mut t = tried(false);
    let old = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(old)]);
    plays(&mut t, 0.5, as_its_code_says);
    let new = on_the_song(&mut t, "Bass 41");
    t.cue(vec![start(new)]);
    let late = |ask: &Asked| match ask.code.as_str() {
        "Bass 41" => None,
        _ => as_its_code_says(ask),
    };
    plays(&mut t, 4.5, late);
    assert_eq!(hears(&t), [Some(40), None]);
}

/// Its own bar 3 and 4 only. The song's player has the rest, and at each change what sounded before is over.
#[test]
fn a_clip_with_its_own_player_has_its_part_of_the_four_bars() {
    let mut t = tried(false);
    for (field, to) in [("at", 2 * BAR), ("for", 2 * BAR)] {
        t.edits(Step::set(t.clips[0], field, Ticks(to)));
    }
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one), t.starts(0)]);
    let bass = t.tracks[0];
    let mut each = vec![];
    for bars in [1.5, 2.5, 3.5, 4.5] {
        plays(&mut t, bars, as_its_code_says);
        let is = by_player(&t.stage, bass).unwrap();
        each.push((hears(&t)[0], is.given[0].clone().clip, is.over.0));
    }
    let clip = Some(t.clips[0]);
    let says = [
        (Some(40), None, each[0].2),
        (Some(60), clip, 2 * BAR),
        (Some(60), clip, 3 * BAR),
        (Some(40), None, 4 * BAR),
    ];
    assert_eq!(each, says);
}

/// The clip ends in the middle of the four bars.
#[test]
fn after_the_clip_its_player_leaves_the_track_to_the_songs() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[0], "for", Ticks(2 * BAR)));
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one), t.starts(0)]);
    plays(&mut t, 1.9, as_its_code_says);
    assert_eq!(hears(&t)[0], Some(60));
    plays(&mut t, 2.1, as_its_code_says);
    let is = by_player(&t.stage, t.tracks[0]).unwrap();
    assert_eq!((hears(&t)[0], is.over), (Some(40), Ticks(2 * BAR)));
    let given = is.given[0].clone();
    assert_eq!((given.from, given.long), (Ticks(0), Ticks(4 * BAR)));
}

#[test]
fn a_clips_player_that_only_gives_settings_leaves_the_notes_to_the_songs() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one), t.starts(0)]);
    plays(&mut t, 4.5, |ask| match ask.to {
        To::Clip(_) => cutoff(500.0),
        _ => as_its_code_says(ask),
    });
    assert_eq!((hears(&t)[0], t.is()), (Some(40), 500.0));
}

/// Through a loop's beginning, a late loop and a new start.
#[test]
fn a_stopped_track_stays_silent() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40, Drums 50");
    let track = t.tracks[0];
    t.cue(vec![start(one)]);
    plays(&mut t, 1.5, as_its_code_says);
    t.cue(vec![Act::Silence { track }]);
    let late = |ask: &Asked| match (ask.n, ask.bar) {
        (3, 9) => None,
        _ => as_its_code_says(ask),
    };
    let is_silent = |t: &Tried| {
        let all = t.stage.tracks();
        let its = all.into_iter().find(|one| one.track == track).unwrap();
        matches!(its.plays, OnTrack::Nothing { .. }) && hears(t)[0].is_none()
    };
    for bars in [1.6, 4.5, 8.5, 12.5] {
        plays(&mut t, bars, late);
        assert!(is_silent(&t), "after {bars} bars");
    }
    assert_eq!(hears(&t)[1], Some(50));
    t.cue(vec![start(one)]);
    plays(&mut t, 13.5, late);
    assert!(is_silent(&t));
    t.cue(vec![Act::Back { track: Some(track) }]);
    assert_eq!(hears(&t), [Some(40), Some(50)]);
}

/// A launched clip goes by the running clock, so the notes in its place do too.
#[test]
fn its_heard_in_the_place_of_a_launched_clip_also_after_the_song_went_back() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    let clip = t.clips[0];
    t.cue(vec![start(one)]);
    plays(&mut t, 1.5, as_its_code_says);
    t.cue(vec![Act::Launch { clip }]);
    plays(&mut t, 4.5, as_its_code_says);
    let is = given(&t.stage, t.tracks[0]).unwrap();
    assert_eq!((hears(&t)[0], is.from), (Some(40), Ticks(4 * BAR)));
    // Back to bar 2, when five bars have been played.
    plays(&mut t, 5.0, as_its_code_says);
    let from = Some(Ticks(BAR));
    t.cue(vec![Act::Play { from }]);
    plays(&mut t, 5.5, as_its_code_says);
    let is = given(&t.stage, t.tracks[0]).unwrap();
    assert_eq!((hears(&t)[0], is.from), (Some(40), Ticks(4 * BAR)));
    // Without the clip there, the track is silent.
    t.edits(Step::Remove(clip));
    assert_eq!(hears(&t)[0], None);
}

/// It's ready in the middle of its four bars. On Bass a written note has begun since the jump, so its own count from there on. On
/// Drums none has, so that track begins afresh.
#[test]
fn after_a_jump_each_track_goes_over_to_it_once_its_ready() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[1], "at", Ticks(100 * BAR)));
    let one = on_the_song(&mut t, "Bass 40, Drums 50");
    t.cue(vec![start(one)]);
    plays(&mut t, 1.5, as_its_code_says);
    let from = Some(Ticks(4 * BAR + BAR / 2));
    t.cue(vec![Act::Play { from }]);
    let ask = t.stage.loops_to_run().pop().unwrap();
    assert_eq!((ask.1.n, ask.1.bar), (2, 5));
    plays(&mut t, 2.75, |_| None);
    assert_eq!(hears(&t), [None, None]);
    let landed = t
        .stage
        .loop_came(ask.0, as_its_code_says(&ask.1).unwrap(), &finds);
    let landed = landed.unwrap();
    assert_eq!(
        (landed.loops, landed.afresh),
        (t.tracks.to_vec(), vec![t.tracks[1]])
    );
    let at = |track| {
        let notes = given(&t.stage, track).unwrap().notes;
        notes
            .iter()
            .map(|note| (note.at.0, note.key))
            .collect::<Vec<_>>()
    };
    // The song is at three quarters of bar 6, which is the second of its four.
    let third = |bar: i64| bar * BAR + BAR / 2;
    let written = [(0, 36), (BAR, 36)];
    let its = [2, 3].map(|bar| (third(bar), 40));
    assert_eq!(at(t.tracks[0]), [written, its].concat());
    assert_eq!(at(t.tracks[1]), [0, 1, 2, 3].map(|bar| (third(bar), 50)));
}

/// While bars go round it's the song's own four bars, and a track's name is what it was when the loop was asked for.
#[test]
fn a_track_that_is_renamed_before_its_loop_comes_still_gets_its_notes() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one)]);
    let ask = t.stage.loops_to_run().pop().unwrap();
    t.edits(Step::set(t.tracks[0], "name", "Low"));
    t.stage
        .loop_came(ask.0, as_its_code_says(&ask.1).unwrap(), &finds);
    assert_eq!(hears(&t), [Some(40), None]);
}

#[test]
fn on_a_setting_a_clips_player_is_ahead_of_it_and_a_newer_one_on_the_song_ahead_of_an_older() {
    let mut t = tried(false);
    let [old, new] = ["old", "new"].map(|code| on_the_song(&mut t, code));
    let answer = |ask: &Asked| match (&ask.to, ask.code.as_str()) {
        (To::Clip(_), _) => cutoff(300.0),
        (_, "old") => cutoff(400.0),
        _ => cutoff(500.0),
    };
    t.cue(vec![t.starts(0)]);
    t.cue(vec![start(new)]);
    plays(&mut t, 0.5, answer);
    assert_eq!(t.is(), 300.0);
    t.cue(vec![t.ends(0)]);
    plays(&mut t, 0.6, answer);
    assert_eq!(t.is(), 500.0);
    t.cue(vec![start(old)]);
    plays(&mut t, 0.7, answer);
    assert_eq!(t.is(), 400.0);
    t.cue(vec![end(old)]);
    plays(&mut t, 0.8, answer);
    assert_eq!(t.is(), 500.0);
}

/// The setting was the other's when its last loop was ready.
#[test]
fn a_late_one_on_the_song_keeps_only_the_settings_that_it_had() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "one");
    let answer = |ask: &Asked| match (&ask.to, ask.n) {
        (To::Clip(_), _) => cutoff(300.0),
        (_, 1) => cutoff(400.0),
        _ => None,
    };
    t.cue(vec![start(one), t.starts(0)]);
    plays(&mut t, 4.5, answer);
    t.cue(vec![t.ends(0)]);
    plays(&mut t, 4.6, answer);
    assert_eq!((t.is(), t.has()), (300.0, None));
}

#[test]
fn any_number_run_at_once_and_starting_one_again_stops_no_other() {
    let mut t = tried(false);
    let all = ["Bass 40", "Drums 50", "Bass 41"].map(|code| on_the_song(&mut t, code));
    let ask = || Ask::agent(by("a1")).at(When::Now);
    for player in all {
        t.stage.cue("it", vec![start(player)], ask()).unwrap();
    }
    plays(&mut t, 0.5, as_its_code_says);
    assert_eq!(hears(&t), [Some(41), Some(50)]);
    t.stage.cue("it", vec![start(all[0])], ask()).unwrap();
    plays(&mut t, 0.7, as_its_code_says);
    assert_eq!(hears(&t), [Some(40), Some(50)]);
    let runs = |player: &Id| {
        let is = t.stage.player(*player);
        matches!(is, stage::PlayerIs::Running { .. })
    };
    assert!(all.iter().all(runs));
}

/// Its second loop is asked for before the new name lands, and heard after that.
#[test]
fn a_loop_goes_by_the_names_that_will_be_there_when_it_begins() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one)]);
    let ask = Ask::person(by("p1")).at(When::AtBar(5));
    let steps = vec![
        Step::set(t.tracks[0], "name", "Low"),
        Step::set(t.tracks[1], "name", "Bass"),
    ];
    t.stage.edit(steps, ask).unwrap();
    plays(&mut t, 3.9, as_its_code_says);
    assert_eq!(hears(&t), [Some(40), None]);
    plays(&mut t, 4.1, as_its_code_says);
    assert_eq!(hears(&t), [None, Some(40)]);
}

/// Where the notes are that a track is given, and their pitch.
fn notes_on(t: &Tried, which: usize) -> Vec<(i64, u8)> {
    let given = given(&t.stage, t.tracks[which]).unwrap();
    let notes = given.notes.iter();
    notes.map(|note| (note.at.0, note.key)).collect()
}

fn third(bars: [i64; 4], pitch: u8) -> Vec<(i64, u8)> {
    bars.map(|bar| (bar * BAR + BAR / 2, pitch)).to_vec()
}

/// The clip's loop is eight bars long, with a note as long as that, and another that begins right before the first loop of a player
/// on the song comes, in the middle.
#[test]
fn behind_a_clips_own_player_it_keeps_only_its_own_notes() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[0], "loop", Ticks(8 * BAR)));
    let long_note = |at, length| Note {
        at,
        pitch: 60.0,
        length,
        velocity: 90.0,
    };
    let long = |ask: &Asked| match ask.to {
        To::Clip(_) => Some(Ok(Gave {
            notes: Some(vec![long_note(0.0, 32.0), long_note(21.0, 11.0)]),
            ..Gave::default()
        })),
        _ => as_its_code_says(ask),
    };
    t.cue(vec![t.starts(0)]);
    plays(&mut t, 5.2, long);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one)]);
    let (id, ask) = t.stage.loops_to_run().pop().unwrap();
    plays(&mut t, 5.4, long);
    t.stage.loop_came(id, long(&ask).unwrap(), &finds);
    assert_eq!(notes_on(&t, 0), [(0, 60), (5 * BAR + BAR / 4, 60)]);
    t.cue(vec![t.ends(0)]);
    assert_eq!(notes_on(&t, 0), third([0, 1, 2, 3], 40));
}

/// The older one's second loop comes in the middle, while the newer one is heard.
#[test]
fn behind_a_newer_one_on_the_song_it_keeps_only_its_own_notes() {
    let mut t = tried(false);
    let [older, newer] = ["Bass 40", "Bass 41"].map(|code| on_the_song(&mut t, code));
    t.cue(vec![start(older)]);
    t.cue(vec![start(newer)]);
    plays(&mut t, 4.7, |ask| {
        let is_late = ask.code == "Bass 40" && ask.n == 2;
        as_its_code_says(ask).filter(|_| !is_late)
    });
    assert_eq!(notes_on(&t, 0), third([0, 1, 2, 3], 41));
    // The song goes on from there, so its loop is asked for anew, and it comes once the newer one's is there.
    let from = Some(Ticks(4 * BAR + BAR / 4));
    t.cue(vec![Act::Play { from }]);
    let asked = t.stage.loops_to_run();
    assert_eq!(asked.len(), 2);
    for (code, bars) in [("Bass 41", 5.0), ("Bass 40", 5.3)] {
        plays(&mut t, bars, |_| None);
        let (id, ask) = asked.iter().find(|(_, ask)| ask.code == code).unwrap();
        t.stage
            .loop_came(*id, as_its_code_says(ask).unwrap(), &finds);
        assert!(notes_on(&t, 0).iter().any(|(_, pitch)| *pitch == 41));
    }
    t.cue(vec![end(newer)]);
    assert_eq!(notes_on(&t, 0), third([0, 1, 2, 3], 40));
}

/// Nothing of it is joined then, so the last notes of the one before ring out.
#[test]
fn a_start_right_where_four_bars_begin_lets_go_of_what_was_there() {
    for starts_again in [true, false] {
        let mut t = tried(false);
        let [one, other] = ["Bass 40", "Bass 41"].map(|code| on_the_song(&mut t, code));
        t.cue(vec![start(one)]);
        plays(&mut t, 3.5, as_its_code_says);
        let player = if starts_again { one } else { other };
        let ask = Ask::agent(by("a1")).at(When::Bar);
        t.stage.cue("it", vec![start(player)], ask).unwrap();
        plays(&mut t, 4.1, as_its_code_says);
        let is = by_player(&t.stage, t.tracks[0]).unwrap();
        assert_eq!(is.over, Ticks(4 * BAR), "again: {starts_again}");
        let pitch = if starts_again { 40 } else { 41 };
        assert_eq!(notes_on(&t, 0), third([0, 1, 2, 3], pitch));
    }
}

/// On Bass the clip's own player is heard, bar by bar. On Drums it was, for two bars, and then the song's.
#[test]
fn where_the_clock_goes_back_into_its_loop_each_track_has_over_what_it_had() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[1], "for", Ticks(2 * BAR)));
    let one = on_the_song(&mut t, "Bass 40, Drums 50");
    t.cue(vec![start(one), t.starts(0), t.starts(1)]);
    let over = |t: &Tried| {
        t.tracks
            .map(|track| by_player(&t.stage, track).unwrap().over.0)
    };
    plays(&mut t, 3.99, as_its_code_says);
    assert_eq!(
        (hears(&t), over(&t)),
        ([Some(60), Some(50)], [3 * BAR, 2 * BAR])
    );
    plays(&mut t, 4.004, as_its_code_says);
    assert_eq!(over(&t), [4 * BAR, 4 * BAR]);
    t.stage.pause();
    let near = Ticks(4 * BAR - 7);
    t.stage.was_heard_to(time::Next {
        tick: near,
        running: near,
    });
    assert_eq!(
        (hears(&t), over(&t)),
        ([Some(60), Some(50)], [3 * BAR, 2 * BAR])
    );
}

/// Its first run comes after the song's player gave a note that its own has too. That isn't hit again.
#[test]
fn a_clips_own_player_that_joins_goes_by_what_was_heard() {
    let mut t = tried(false);
    let one = on_the_song(&mut t, "Bass 40");
    t.cue(vec![start(one)]);
    plays(&mut t, 1.4, as_its_code_says);
    t.cue(vec![t.starts(0)]);
    let (id, ask) = t.stage.loops_to_run().pop().unwrap();
    plays(&mut t, 1.6, |_| None);
    t.stage
        .loop_came(id, as_its_code_says(&ask).unwrap(), &finds);
    let is = given(&t.stage, t.tracks[0]).unwrap();
    assert_eq!((is.clip, is.from), (Some(t.clips[0]), Ticks(BAR)));
    assert_eq!(notes_on(&t, 0), [(BAR / 2, 40)]);
}
