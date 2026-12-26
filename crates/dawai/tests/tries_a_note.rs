//! A person presses a key in the window: the note is heard through its track, playing or stopped, and is never in the song.
use dawai::{Moves, OpenSong, test_song};
use link::{Dawai, Silent, TryNote};
use song::{By, Id, Kind, Part, Step, Who};
use stage::{Act, Ask, When};
use time::Ticks;

/// A second.
const SECOND: usize = 48_000;
/// What a note takes to end, and the final mix's limiter.
const ENDS: usize = SECOND / 2;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn agent() -> By {
    By::new(&Who::new("a2"), 0, 1)
}

fn open() -> OpenSong {
    OpenSong::new(test_song(1).unwrap(), Moves::Steps)
}

fn track(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    tracks.find(|id| records.name(*id) == Some(name)).unwrap()
}

/// The window presses a key for the bass, with this number of its own.
fn presses(open: &mut OpenSong, note: u64) -> Result<Option<Silent>, String> {
    let track = track(open, "Bass");
    presses_on(open, track, note)
}

fn presses_on(open: &mut OpenSong, track: Id, note: u64) -> Result<Option<Silent>, String> {
    let tried = TryNote {
        track,
        pitch: 48,
        velocity: 100,
    };
    Dawai::try_note(open, (1, note), tried)
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

/// How loud it still is once everything that was let go has ended.
fn is_left(open: &mut OpenSong) -> f32 {
    plays(open, ENDS);
    loudest(&plays(open, SECOND / 10))
}

/// Everything that's kept of the song and of what was done.
fn kept(open: &OpenSong) -> (String, usize, usize) {
    let stage = open.stage();
    let records = format!(
        "{:?}",
        stage.song().records().of(Kind::Note).collect::<Vec<_>>()
    );
    let edits = stage.song().since(0).count();
    (records, edits, stage.log_since(0).count())
}

#[test]
fn while_the_song_is_stopped_the_note_is_heard_and_nothing_else_happens() {
    let mut open = open();
    let (before, at) = (kept(&open), open.sounding().at);
    assert_eq!(presses(&mut open, 7), Ok(None));
    assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
    assert!(is_left(&mut open) > 0.01, "it's held");
    Dawai::let_go_note(&mut open, (2, 7)); // another window's
    Dawai::let_go_note(&mut open, (1, 8));
    assert!(is_left(&mut open) > 0.01, "it's still held");
    Dawai::let_go_note(&mut open, (1, 7));
    assert_eq!(is_left(&mut open), 0.0);
    Dawai::let_go_note(&mut open, (1, 7)); // it's over already
    assert!(!open.sounding().is_playing);
    assert_eq!((kept(&open), open.sounding().at), (before, at));
    // The song plays from where it stood.
    open.play_aloud().unwrap();
    assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
    assert!(open.sounding().at > at);
}

#[test]
fn while_the_song_plays_it_goes_on_as_it_would_have() {
    let [mut with, mut without] = [open(), open()];
    for each in [&mut with, &mut without] {
        each.play_aloud().unwrap();
        plays(each, 10_000);
    }
    assert_eq!(presses(&mut with, 1), Ok(None));
    let sounds = [plays(&mut with, 10_000), plays(&mut without, 10_000)];
    assert!(sounds[0] != sounds[1], "it's heard at once");
    Dawai::let_go_note(&mut with, (1, 1));
    // The limiter on the final mix takes a moment to be as if there had been nothing.
    let after = [&mut with, &mut without].map(|each| {
        plays(each, 2 * SECOND);
        plays(each, SECOND)
    });
    let pairs = after[0].as_flattened().iter().zip(after[1].as_flattened());
    assert!(pairs.fold(0f32, |most, (a, b)| most.max((a - b).abs())) < 1e-4);
    assert_eq!(kept(&with), kept(&without));
    assert_eq!(with.sounding(), without.sounding());
}

/// The window lets go, or its connection does, or the person pauses. A number that's used again lets go of the first.
#[test]
fn a_note_ends_with_its_key_its_window_or_a_pause() {
    let mut open = open();
    presses(&mut open, 1).unwrap();
    presses(&mut open, 1).unwrap();
    Dawai::let_go_note(&mut open, (1, 1));
    assert_eq!(is_left(&mut open), 0.0, "neither of the two hangs");
    for ends in [
        |open: &mut OpenSong| Dawai::lets_go_of_notes(open, 1),
        |open: &mut OpenSong| open.pause().unwrap(),
        |open: &mut OpenSong| open.silence(),
    ] {
        presses(&mut open, 1).unwrap();
        presses(&mut open, 2).unwrap();
        assert!(is_left(&mut open) > 0.01);
        ends(&mut open);
        assert_eq!(is_left(&mut open), 0.0);
    }
}

/// While stopped, an agent's edit is heard with the next key, though what rings doesn't hear it before that.
#[test]
fn it_goes_through_the_track_as_it_is_now() {
    let mut open = open();
    let bass = track(&open, "Bass");
    let level = |open: &OpenSong| {
        let records = open.stage().song().records();
        records.own_node(bass, Part::Level).unwrap()
    };
    presses(&mut open, 1).unwrap();
    let before = loudest(&plays(&mut open, SECOND));
    let down = Step::set(level(&open), "set.level", -40.0);
    open.edit(vec![down], Ask::agent(agent()).at(When::Now))
        .unwrap();
    assert!(loudest(&plays(&mut open, SECOND)) > before / 2.0);
    Dawai::let_go_note(&mut open, (1, 1));
    plays(&mut open, ENDS);
    presses(&mut open, 2).unwrap();
    let after = loudest(&plays(&mut open, SECOND));
    assert!(after > 0.0 && after < before / 20.0, "{after} and {before}");
}

/// The final mix is one, so nobody could hear the note without what the agent plays.
#[test]
fn while_the_song_plays_with_its_sound_off_its_refused() {
    let mut open = open();
    open.play().unwrap();
    let why = presses(&mut open, 1).unwrap_err();
    assert!(why.contains("Hear it"), "{why}");
    open.play_aloud().unwrap();
    assert_eq!(presses(&mut open, 1), Ok(None));
}

#[test]
fn it_says_why_nobody_hears_it() {
    let mut open = open();
    let (bass, tune) = (track(&open, "Bass"), track(&open, "Tune"));
    let master = presses_on(&mut open, Id::MAIN, 1);
    assert_eq!(master, Ok(Some(Silent::NoInstrument)));
    assert!(presses_on(&mut open, Id::new(Kind::Track, 999), 1).is_err());
    let solo = vec![Act::Solo { track: tune }];
    open.performs("Solo Tune", solo, None, by()).unwrap();
    assert_eq!(presses(&mut open, 1), Ok(Some(Silent::NotSoloed)));
    assert_eq!(loudest(&plays(&mut open, SECOND)), 0.0);
    let all = vec![Act::Unsolo { track: None }];
    open.performs("Solo off", all, None, by()).unwrap();
    let mute = open.stage().song().records().own_node(bass, Part::Mute);
    let mutes = vec![Step::set(mute.unwrap(), "set.mute", true)];
    open.edit(mutes, Ask::person(by())).unwrap();
    assert_eq!(presses(&mut open, 2), Ok(Some(Silent::Muted)));
    assert_eq!(is_left(&mut open), 0.0);
    assert_eq!(open.sounding().at, Ticks(0));
}

/// A group is a track that others go through. Another way out is enough.
#[test]
fn a_muted_group_says_so_for_the_tracks_in_it() {
    let mut open = open();
    let bass = track(&open, "Bass");
    let (group, steps) = open.make_steps(|song| song.new_track("Group", 1, 9.0));
    open.edit(steps, Ask::person(by())).unwrap();
    let records = open.stage().song().records();
    let end = |cable: &song::Record, end| cable.get(end).and_then(|end| end.id());
    let mut cables = records.of(Kind::Cable);
    let out = cables.find(|(_, c)| end(c, "from") == Some(bass) && end(c, "to") == Some(Id::MAIN));
    let into_it = Step::set(out.unwrap().0, "to", group);
    let mute = records.own_node(group, Part::Mute).unwrap();
    drop(cables);
    open.edit(vec![into_it], Ask::person(by())).unwrap();
    assert_eq!(presses(&mut open, 1), Ok(None));
    assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
    Dawai::let_go_note(&mut open, (1, 1));
    let mutes = vec![Step::set(mute, "set.mute", true)];
    open.edit(mutes, Ask::person(by())).unwrap();
    assert_eq!(presses(&mut open, 2), Ok(Some(Silent::Muted)));
    assert_eq!(is_left(&mut open), 0.0);
}
