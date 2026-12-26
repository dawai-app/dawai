//! A person tries a sound that isn't in the song. It's heard as it would be once it's added, and the song is never changed.
use dawai::{Moves, OpenSong, RATE, SOUND_FILES, ready_sounds, test_song};
use engine::{Ready, Start, render};
use link::{Dawai, Of, SOUNDS, Silent, Sort, TryNote, TrySound, add_sound};
use nodes as _; // so that this test program has them too
use song::{
    AddSample, By, ClipAt, Id, Kind, NewClip, NewNote, Part, Recording, RowAt, Song, Step, Who,
};
use stage::{Act, Ask, When};
use time::Ticks;
use translator::{Guest, Performed, Recordings, Translator};

const SECOND: usize = 48_000;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a2"), 0, 1)).at(When::Now)
}

fn open() -> OpenSong {
    OpenSong::new(test_song(1).unwrap(), Moves::Steps)
}

fn empty() -> OpenSong {
    OpenSong::new(Song::new(translator::nodes()), Moves::Steps)
}

fn tries(open: &mut OpenSong, of: Of, note: u64) -> Result<Option<Silent>, String> {
    tries_at(open, of, None, note)
}

fn tries_at(
    open: &mut OpenSong,
    of: Of,
    pitch: Option<u8>,
    note: u64,
) -> Result<Option<Silent>, String> {
    let velocity = 100;
    let sound = TrySound {
        of,
        pitch,
        velocity,
    };
    Dawai::try_sound(open, (1, note), sound)
}

fn lets_go(open: &mut OpenSong, note: u64) {
    Dawai::let_go_note(open, (1, note));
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

/// How far apart two sounds are at most.
fn apart(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    let pairs = a.as_flattened().iter().zip(b.as_flattened());
    pairs.fold(0.0, |most, (a, b)| (a - b).abs().max(most))
}

/// Everything there is in the song, how many edits it had and how much has happened.
fn kept(open: &OpenSong) -> (Song, usize, usize) {
    let song = open.stage().song();
    let edits = song.since(0).count();
    (song.clone(), edits, open.stage().log_since(0).count())
}

#[track_caller]
fn same(a: &(Song, usize, usize), b: &(Song, usize, usize)) {
    assert!(a.0.records() == b.0.records(), "the song is another");
    assert_eq!((a.1, a.2), (b.1, b.2));
}

/// Everything in the list that makes a sound by itself.
fn all_sounds() -> Vec<&'static str> {
    let listed = SOUNDS.iter().filter(|sound| sound.sort != Sort::Effect);
    let files = SOUND_FILES.iter().map(|(id, _)| *id);
    listed.map(|sound| sound.id).chain(files).collect()
}

#[test]
fn each_sound_is_heard_on_its_own_note_and_the_song_stays_as_it_is() {
    for id in all_sounds() {
        let mut open = open();
        let (before, at) = (kept(&open), open.sounding().at);
        assert_eq!(tries(&mut open, Of::Sound(id), 1), Ok(None), "{id}");
        assert!(loudest(&plays(&mut open, SECOND)) > 0.005, "{id}");
        lets_go(&mut open, 1);
        plays(&mut open, SECOND);
        same(&before, &kept(&open));
        assert_eq!(open.sounding().at, at);
        assert!(!open.sounding().is_playing);
    }
    // An effect makes none, and nor does what isn't there.
    let mut open = open();
    for id in ["echo", "nothing"] {
        assert!(tries(&mut open, Of::Sound(id), 1).is_err(), "{id}");
    }
    let gone = Of::Recording(Id::new(Kind::Sample, 99));
    assert!(tries(&mut open, gone, 1).is_err());
    assert_eq!(loudest(&plays(&mut open, SECOND)), 0.0);
}

#[test]
fn it_sounds_as_it_does_once_it_is_added() {
    let (mut tried, mut added) = (empty(), empty());
    tries_at(&mut tried, Of::Sound("saw"), Some(50), 1).unwrap();
    let (track, steps) = added.make_steps(|song| {
        let mut draft = song.draft();
        let track = add_sound(&mut draft, ready_sounds(), Of::Sound("saw"), None);
        (track.ok().expect("it's added"), draft.done().0)
    });
    added.edit(steps, Ask::person(by())).unwrap();
    let (pitch, velocity) = (50, 100);
    let note = TryNote {
        track,
        pitch,
        velocity,
    };
    Dawai::try_note(&mut added, (1, 1), note).unwrap();
    let [a, b] = [&mut tried, &mut added].map(|open| loudest(&plays(open, SECOND)));
    assert!(a > 0.01 && (a / b - 1.0).abs() < 0.05, "{a} and {b}");
}

/// The test song with a clip of one long note in the grid.
fn with_a_clip_to_launch() -> (Song, Id) {
    let mut song = test_song(1).unwrap();
    let tracks = song.records().of(Kind::Track).map(|(id, _)| id);
    let track = tracks.filter(|id| *id != Id::MAIN).last().unwrap();
    let note = NewNote {
        at: Ticks(0),
        pitch: 52,
        len: Ticks(900),
        vel: 110,
    };
    let row = RowAt::New("Row 1".into());
    let clip = NewClip {
        name: "Idea".into(),
        repeats: Ticks(960),
        from: Ticks(0),
        notes: vec![note],
        curves: vec![],
        signature: None,
        to: ClipAt::Grid { track, row },
    };
    let mut draft = song.draft();
    let clip = draft.put_clip(clip).unwrap().clip;
    let (steps, _) = draft.done();
    song.edit(steps, by()).unwrap();
    (song, clip)
}

/// Also right before a bar, where a launched clip comes in: it lands on the very same sample.
#[test]
fn while_the_song_plays_it_goes_on_as_it_would_have() {
    const BAR: Ticks = Ticks(3_840);
    for before in [40_000, 3_000, 600, 200, 40] {
        let (song, clip) = with_a_clip_to_launch();
        let [mut with, mut without] = [song.clone(), song].map(|x| OpenSong::new(x, Moves::Steps));
        for each in [&mut with, &mut without] {
            each.play_aloud().unwrap();
            plays(each, 10_000);
            let launch = vec![Act::Launch { clip }];
            each.performs("Launch", launch, None, by()).unwrap();
        }
        // To so many samples before the bar.
        let bar = without.stage().time_map();
        let bar = (bar.seconds(BAR).0 * f64::from(RATE)) as usize;
        for each in [&mut with, &mut without] {
            plays(each, bar - 10_000 - before);
        }
        assert_eq!(tries(&mut with, Of::Sound("kick"), 1), Ok(None));
        let sounds = [&mut with, &mut without].map(|each| plays(each, 10_000));
        assert!(apart(&sounds[0], &sounds[1]) > 0.01, "it's heard at once");
        lets_go(&mut with, 1);
        // The limiter on the final mix takes a moment to be as if there had been nothing.
        let after = [&mut with, &mut without].map(|each| {
            plays(each, 2 * SECOND);
            plays(each, SECOND)
        });
        assert!(loudest(&after[1]) > 0.01);
        let apart = apart(&after[0], &after[1]);
        assert!(apart < 1e-4, "{before} before the bar: {apart}");
        same(&kept(&with), &kept(&without));
        assert_eq!(with.sounding(), without.sounding());
    }
}

/// Both while the key is down and while its sound dies away.
#[test]
fn an_edit_meanwhile_does_not_cut_it() {
    let [mut open, mut quiet] = [empty(), empty()];
    for each in [&mut open, &mut quiet] {
        each.play_aloud().unwrap();
        plays(each, 5_000);
        tries(each, Of::Sound("pluck"), 1).unwrap();
        plays(each, 10_000);
    }
    let adds = |open: &mut OpenSong, name: &str| {
        let (_, steps) = open.make_steps(|song| song.new_track(name, 1, 1.0));
        open.edit(steps, agent()).unwrap();
    };
    adds(&mut open, "One");
    let held = [&mut open, &mut quiet].map(|each| plays(each, 10_000));
    assert!(loudest(&held[1]) > 0.001);
    assert!(apart(&held[0], &held[1]) < 1e-4);
    for each in [&mut open, &mut quiet] {
        lets_go(each, 1);
        plays(each, 480);
    }
    adds(&mut open, "Two");
    let ends = [&mut open, &mut quiet].map(|each| plays(each, 10_000));
    assert!(loudest(&ends[1]) > 0.0);
    assert!(apart(&ends[0], &ends[1]) < 1e-4);
}

#[test]
fn another_sound_takes_its_place_and_the_same_one_stays() {
    let mut open = open();
    tries(&mut open, Of::Sound("saw"), 1).unwrap();
    tries_at(&mut open, Of::Sound("saw"), Some(67), 2).unwrap();
    plays(&mut open, SECOND);
    lets_go(&mut open, 2);
    plays(&mut open, SECOND);
    assert!(
        loudest(&plays(&mut open, 4_800)) > 0.005,
        "the first is held"
    );
    tries(&mut open, Of::Sound("kick"), 3).unwrap();
    assert!(loudest(&plays(&mut open, 4_800)) > 0.005);
    lets_go(&mut open, 3);
    plays(&mut open, 3 * SECOND);
    assert_eq!(loudest(&plays(&mut open, 4_800)), 0.0, "none hangs");
}

#[test]
fn a_solo_leaves_it_heard_and_a_muted_master_says_so() {
    let mut open = open();
    let records = open.stage().song().records();
    let track = records.of(Kind::Track).map(|(id, _)| id);
    let track = track.filter(|id| *id != Id::MAIN).last().unwrap();
    let solo = vec![Act::Solo { track }];
    open.performs("Solo", solo, None, by()).unwrap();
    assert_eq!(tries(&mut open, Of::Sound("saw"), 1), Ok(None));
    assert!(loudest(&plays(&mut open, SECOND)) > 0.005);
    lets_go(&mut open, 1);
    let mute = open.stage().song().records().own_node(Id::MAIN, Part::Mute);
    let mutes = vec![Step::set(mute.unwrap(), "set.mute", true)];
    open.edit(mutes, Ask::person(by())).unwrap();
    let says = tries(&mut open, Of::Sound("saw"), 2);
    assert_eq!(says, Ok(Some(Silent::Muted)));
}

#[test]
fn while_the_song_plays_with_its_sound_off_its_refused() {
    let mut open = open();
    open.play().unwrap();
    let why = tries(&mut open, Of::Sound("saw"), 1).unwrap_err();
    assert!(why.contains("Hear it"), "{why}");
}

/// A recording of three seconds.
fn rain() -> AddSample {
    AddSample {
        name: "Rain".into(),
        of: Recording {
            file: "rain.wav".into(),
            rate: i64::from(RATE),
            frames: 3 * i64::from(RATE),
            channels: 2,
            source: None,
        },
        root: None,
        beats: None,
        loops: None,
    }
}

/// A press before it's there never begins late. The next one is heard, and one on a track that plays it says the same.
#[test]
fn a_recording_is_heard_once_it_is_loaded() {
    let mut open = empty();
    let ((sample, track), steps) = open.make_steps(|song| {
        let mut draft = song.draft();
        let sample = draft.add_sample(rain()).unwrap();
        let track = add_sound(&mut draft, ready_sounds(), Of::Recording(sample), None);
        ((sample, track.ok().expect("it's added")), draft.done().0)
    });
    open.edit(steps, Ask::person(by())).unwrap();
    let of = Of::Recording(sample);
    assert_eq!(tries(&mut open, of, 1), Ok(Some(Silent::NotLoaded)));
    assert_eq!(loudest(&plays(&mut open, 4_800)), 0.0);
    open.loaded(vec![("rain.wav", RATE, vec![[0.25; 2]; 3 * SECOND])]);
    assert_eq!(loudest(&plays(&mut open, 4_800)), 0.0, "never late");
    lets_go(&mut open, 1);
    assert_eq!(tries(&mut open, of, 2), Ok(None));
    assert!(loudest(&plays(&mut open, 24_000)) > 0.01);
    lets_go(&mut open, 2);
    plays(&mut open, SECOND);
    let (pitch, velocity) = (60, 100);
    let note = TryNote {
        track,
        pitch,
        velocity,
    };
    assert_eq!(Dawai::try_note(&mut open, (1, 3), note), Ok(None));
}

/// Also after the next cut has moved.
#[test]
fn a_slice_is_heard_alone_up_to_the_next_cut() {
    const HALF: usize = SECOND / 2;
    let mut open = empty();
    let (sample, steps) = open.make_steps(|song| {
        let mut draft = song.draft();
        let sample = draft.add_sample(rain()).unwrap();
        let cuts = [0, SECOND, SECOND + HALF].map(|at| at as i64);
        draft.cut(sample, &cuts).unwrap();
        (sample, draft.done().0)
    });
    open.edit(steps, Ask::person(by())).unwrap();
    // Silent in the first slice, and loud from the second on to the very end.
    let sound = (0..3 * SECOND).map(|i| match i < SECOND {
        true => [0.0; 2],
        false => [0.5 * (i as f32 * 0.05).sin(); 2],
    });
    open.loaded(vec![("rain.wav", RATE, sound.collect::<Vec<_>>())]);
    let slice_at = |open: &OpenSong, at: usize| {
        let records = open.stage().song().records();
        let mut slices = records.naming_of(sample, Kind::Entry);
        let is_it = |id: &Id| records.value(*id, "set.at") == Some((at as i64).into());
        slices.find(is_it).expect("it's cut there")
    };
    let (slice, next) = (slice_at(&open, SECOND), slice_at(&open, SECOND + HALF));
    let of = Of::Recording(slice);

    assert_eq!(tries(&mut open, of, 1), Ok(None));
    assert!(loudest(&plays(&mut open, HALF - 4_800)) > 0.01);
    plays(&mut open, 9_600);
    let after = loudest(&plays(&mut open, HALF));
    assert!(after < 1e-4, "the key is still down: {after}");
    lets_go(&mut open, 1);
    plays(&mut open, 4_800);

    let later = vec![Step::set(next, "set.at", 2 * SECOND as i64)];
    open.edit(later, Ask::person(by())).unwrap();
    assert_eq!(tries(&mut open, of, 2), Ok(None));
    plays(&mut open, HALF + 4_800);
    assert!(loudest(&plays(&mut open, 4_800)) > 0.01);
    lets_go(&mut open, 2);

    open.edit(vec![Step::Remove(slice)], Ask::person(by()))
        .unwrap();
    let why = tries(&mut open, of, 3).unwrap_err();
    assert!(why.contains("isn't in the song"), "{why}");
}

/// Whoever adds a sound that delays what it gives has to look here first: with such a guest everything else would come later, and
/// again earlier once it goes. The chief architect decides then.
#[test]
fn a_guest_never_changes_when_anything_else_is_heard() {
    let song = test_song(1).unwrap();
    let recordings = Recordings::default();
    let heard = |guest: Option<&Guest>| {
        let made = Translator::default().plan(song.records(), &Performed::default(), &recordings);
        let mut plan = made.unwrap();
        if let Some(guest) = guest {
            guest.join(&mut plan, song.records()).unwrap();
        }
        let mut sound = vec![];
        let ready = Ready::new(plan, RATE).unwrap_or_else(|no| panic!("{no}"));
        let failed = render(ready, Start::at(Ticks(0)), SECOND, |piece| {
            sound.extend_from_slice(piece)
        });
        assert_eq!(failed.unwrap(), []);
        sound
    };
    let alone = heard(None);
    assert!(loudest(&alone) > 0.01);
    for (number, id) in all_sounds().into_iter().enumerate() {
        let mut small = Song::new(translator::nodes());
        let mut draft = small.draft();
        let track = add_sound(&mut draft, ready_sounds(), Of::Sound(id), None);
        let track = track.ok().expect("it's added");
        let (steps, _) = draft.done();
        small.edit(steps, by()).unwrap();
        let guest = Guest::new(small.records(), track, &recordings, number as u32 + 1);
        assert!(heard(Some(&guest.unwrap())) == alone, "{id}");
    }
}
