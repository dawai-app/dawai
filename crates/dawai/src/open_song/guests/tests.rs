//! When the guest goes, and what happens if a node of it breaks. What's heard of it is in `tests/tries_a_sound.rs`.
use super::super::PlayedBy;
use super::*;
use link::{Dawai, TryNote};
use song::{Part, Step};
use stage::{Ask, When};

/// A node that goes wrong as soon as it plays.
mod broken {
    use kit::*;
    node! {
        id: "test_guest_breaks", name: "Breaks", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
        }
    }
}

const SECOND: usize = 48_000;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn open() -> OpenSong {
    OpenSong::new(crate::test_song(1).unwrap(), super::super::Moves::Steps)
}

fn press(open: &mut OpenSong, note: u64) -> Result<Option<Silent>, String> {
    let sound = TrySound {
        of: Of::Sound("saw"),
        pitch: Some(60),
        velocity: 100,
    };
    Dawai::try_sound(open, (1, note), sound)
}

fn plays(open: &mut OpenSong, samples: usize) -> f32 {
    let mut most = 0f32;
    let piece = |piece: &[[f32; 2]]| {
        let all = piece.as_flattened().iter();
        most = all.fold(most, |most, x| x.abs().max(most));
    };
    open.go_on(samples, piece).unwrap();
    most
}

/// An agent's edit that needs another plan at once, while the song plays.
fn edit(open: &mut OpenSong) {
    let (_, steps) = open.make_steps(|song| song.new_track("More", 1, 9.0));
    let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::Now);
    open.edit(steps, ask).unwrap();
    plays(open, 2_000);
}

#[test]
fn it_goes_with_the_first_plan_half_a_minute_after_the_last_key() {
    let mut open = open();
    open.play_aloud().unwrap();
    press(&mut open, 1).unwrap();
    // The song has ended by then, but it plays on. The player lets go of a key after 30 seconds, and the guest stays while it's down.
    plays(&mut open, 40 * SECOND);
    edit(&mut open);
    assert!(open.guests.plays().is_some(), "the key is down");
    Dawai::let_go_note(&mut open, (1, 1));
    plays(&mut open, 29 * SECOND);
    edit(&mut open);
    assert!(open.guests.plays().is_some(), "it could still ring");
    plays(&mut open, 2 * SECOND);
    assert!(open.guests.plays().is_some(), "no plan is made for that");
    edit(&mut open);
    assert!(open.guests.plays().is_none());
    press(&mut open, 2).unwrap();
    assert!(plays(&mut open, SECOND) > 0.005, "it comes again");
}

/// With its player: the next Play begins without it.
#[test]
fn it_goes_with_its_player() {
    let mut open = open();
    press(&mut open, 1).unwrap();
    plays(&mut open, 4_800);
    assert!(open.guests.plays().is_some());
    open.silence();
    assert_eq!(plays(&mut open, 4_800), 0.0);
    open.play_aloud().unwrap();
    assert!(open.guests.plays().is_none());
}

/// Which player there is. Another one is made before this one goes, so it's never in the same place.
fn player(open: &OpenSong) -> *const engine::Player {
    match &open.heard.as_ref().unwrap().by {
        PlayedBy::Steps(player, _) => &raw const **player,
        PlayedBy::Device(_) => panic!("there's no device"),
    }
}

/// The guest that's there is another from now on, with a node on its track that breaks.
fn breaks(open: &mut OpenSong) {
    let mut small = Song::new(translator::nodes());
    let of = TriedSound::Listed("saw".into());
    let track = open.makes_it_in(&mut small, &of, None).unwrap();
    let mute = small.records().own_node(track, Part::Mute).unwrap();
    let (node, cable) = (small.new_id(Kind::Node), small.new_id(Kind::Cable));
    let fields: [(&str, Value); 4] = [
        ("in", track.into()),
        ("is", "test_guest_breaks".into()),
        ("name", "Breaks".into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", node.into()),
        ("to", mute.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(node, fields), Step::make(cable, ends)];
    small.edit(steps, by()).unwrap();
    let guest = Guest::new(small.records(), track, &open.recordings, 1_000).unwrap();
    let now = open.guests.now.as_mut().unwrap();
    (now.is, now.is_in) = (guest, false);
}

/// The one that's there gets a node that breaks. A track of the song goes on, and nobody is told that the song is broken.
#[test]
fn one_that_breaks_costs_the_song_nothing() {
    for playing in [false, true] {
        let mut open = open();
        if playing {
            open.play_aloud().unwrap();
            plays(&mut open, 1_000);
        }
        press(&mut open, 1).unwrap();
        breaks(&mut open);
        press(&mut open, 1).unwrap();
        plays(&mut open, 4_800);
        assert!(open.guest_has_failed(), "playing: {playing}");
        assert_eq!(open.how_are_you().off, []);
        let bass = |open: &OpenSong| {
            let records = open.stage.song().records();
            let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
            tracks.find(|id| records.name(*id) == Some("Bass")).unwrap()
        };
        let had = player(&open);
        if playing {
            assert!(plays(&mut open, SECOND) > 0.01, "the song goes on");
        } else {
            let note = TryNote {
                track: bass(&open),
                pitch: 48,
                velocity: 100,
            };
            Dawai::try_note(&mut open, (1, 2), note).unwrap();
            assert!(plays(&mut open, SECOND) > 0.005);
            Dawai::let_go_note(&mut open, (1, 2));
            open.play_aloud().unwrap();
            assert!(plays(&mut open, SECOND) > 0.01);
        }
        assert_eq!(player(&open), had, "the song kept its player");
        // Its next key says so if it's still there, and the one after that is heard.
        let next = press(&mut open, 3);
        assert_eq!(next.is_err(), playing, "{next:?}");
        plays(&mut open, 4_800);
        press(&mut open, 4).unwrap();
        plays(&mut open, 4_800);
        assert!(!open.guest_has_failed() && open.guests.plays().is_some());
    }
}
