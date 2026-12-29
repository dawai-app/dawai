//! When the guest goes, and what happens if a node of it breaks. What's heard of it is in `tests/tries_a_sound.rs`.
use super::super::PlayedBy;
use super::*;
use link::{Dawai, TryNote};
use song::Part;
use stage::{Act, Ask, When};

const SECOND: usize = 48_000;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn open() -> OpenSong {
    OpenSong::new(crate::test_song(1).unwrap(), super::super::Moves::Steps)
}

fn press(open: &mut OpenSong, note: u64) -> Result<Option<Silent>, String> {
    press_on(open, "saw", note)
}

fn press_on(open: &mut OpenSong, id: &str, note: u64) -> Result<Option<Silent>, String> {
    let sound = TrySound {
        of: Of::Sound(id),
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
    // Its clips are long over by then, but it plays on.
    let end = Step::set(Id::SONG, "end", time::Ticks::from_quarters(400.0));
    open.edit(vec![end], Ask::person(by())).unwrap();
    open.play().unwrap();
    press(&mut open, 1).unwrap();
    // The player lets go of a key after 30 seconds, and the guest stays while it's down.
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
    open.drops_its_player();
    plays(&mut open, 480); // it fades in 5 ms
    assert_eq!(plays(&mut open, 4_800), 0.0);
    open.play().unwrap();
    assert!(open.guests.plays().is_none());
    // Also if there's another at once, as when an agent plays after a key.
    press(&mut open, 2).unwrap();
    assert!(open.guests.plays().is_some());
    let now = open.stage.now();
    open.new_player(now.song, now.running, false).unwrap();
    assert!(open.guests.plays().is_none());
}

/// Which player there is. Another one is made before this one goes, so it's never in the same place.
fn player(open: &OpenSong) -> *const engine::Player {
    match &open.heard.as_ref().unwrap().by {
        PlayedBy::Steps(player, _) => &raw const **player,
        PlayedBy::Device(_) => panic!("there's no device"),
    }
}

/// The guest that's there is another from now on: on its track there's so much turned up that the last of it breaks. It's done
/// with nodes that there are, because one made for this test would also get into the random songs of the others.
fn breaks(open: &mut OpenSong) {
    let mut small = Song::new(translator::nodes());
    let of = TriedSound::Listed("saw".into());
    let track = open.makes_it_in(&mut small, &of, None).unwrap();
    let records = small.records();
    let mute = records.own_node(track, Part::Mute).unwrap();
    let is_box = |(_, node): &(Id, &Record)| {
        node.owner() == Some(track) && node.get("is") == Some(&"notes".into())
    };
    let mut from = records.of(Kind::Node).find(is_box).unwrap().0;
    let mut steps = vec![];
    for n in 0..30 {
        let node = small.new_id(Kind::Node);
        let fields: [(&str, Value); 5] = [
            ("in", track.into()),
            ("is", "level".into()),
            ("name", format!("Up {n}").as_str().into()),
            ("on", true.into()),
            ("set.level", 6.0.into()),
        ];
        steps.push(Step::make(node, fields));
        for (from, to) in [(from, node), (node, mute)] {
            if to == mute && n < 29 {
                continue;
            }
            let ends: [(&str, Value); 3] = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", "sound".into()),
            ];
            steps.push(Step::make(small.new_id(Kind::Cable), ends));
        }
        from = node;
    }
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
            open.play().unwrap();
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
            open.play().unwrap();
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

/// Then what's said of the one that broke isn't for this one, and it's heard with the first press.
#[test]
fn another_sound_is_heard_right_after_one_that_broke() {
    for playing in [false, true] {
        let mut open = open();
        if playing {
            open.play().unwrap();
        }
        press(&mut open, 1).unwrap();
        breaks(&mut open);
        press(&mut open, 1).unwrap();
        plays(&mut open, 4_800);
        assert!(open.guest_has_failed());
        assert_eq!(press_on(&mut open, "kick", 2), Ok(None));
        assert!(plays(&mut open, SECOND) > 0.1, "playing: {playing}");
        assert!(!open.guest_has_failed());
    }
}

/// An agent's stop lands right after the press, so the plan that would have brought the sound never comes.
#[test]
fn a_press_right_before_a_stop_is_never_heard_later() {
    let to_the_stop = || {
        let mut open = open();
        open.play().unwrap();
        plays(&mut open, 1_000); // right at the start of a bar, that bar would count
        let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::Bar);
        open.cue("stop", vec![Act::Stop], ask).unwrap();
        open
    };
    // The stage is ahead of what's heard, so the stop is a little before the bar: as far as what's asked for at once is long.
    let mut open = to_the_stop();
    let stops = (1..20_000).find(|_| {
        plays(&mut open, 10);
        !open.stage.is_playing()
    });
    let stops = stops.expect("it stops");
    let hear = |open: &mut OpenSong, samples: usize| {
        let mut sound = vec![];
        open.go_on(samples, |piece| sound.extend_from_slice(piece))
            .unwrap();
        sound.into_flattened()
    };
    for before in [40, 20, 10, 4, 1] {
        let next = [true, false].map(|is_pressed| {
            let mut open = to_the_stop();
            (before..stops).for_each(|_| {
                plays(&mut open, 10);
            });
            assert!(open.stage.is_playing());
            if is_pressed {
                press(&mut open, 1).unwrap();
                Dawai::let_go_note(&mut open, (1, 1));
            }
            plays(&mut open, 3 * SECOND);
            assert!(!open.stage.is_playing());
            assert!(!open.owes_a_key(), "{before}0 before the stop");
            open.jump(time::Ticks(0)).unwrap();
            open.play().unwrap();
            hear(&mut open, SECOND)
        });
        let pairs = next[0].iter().zip(&next[1]);
        let apart = pairs.fold(0f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(apart < 1e-4, "{before}0 before the stop: {apart}");
    }
}
