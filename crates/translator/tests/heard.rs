//! Songs as they sound, with the real nodes.
use common::*;
use song::{Id, Kind, Part, Step};

mod common;

/// A song with one track that holds one level for as long as the clip's note lasts.
struct Tone {
    desk: Desk,
    track: Id,
    clip: Id,
}

/// Half of full loudness, for ten seconds.
const LEVEL: f32 = 0.5;

fn tone(desk: &mut Desk, name: &str, at: f64, long: f64) -> (Id, Id) {
    let track = desk.track(name);
    let sample = desk.sample(name, vec![[LEVEL; 2]; 480_000], &[]);
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, mute);
    let clip = desk.clip(track, at, long, long, 0.0);
    desk.notes(clip, &[(0.0, long, 60, 127)]);
    (track, clip)
}

impl Tone {
    fn new() -> Tone {
        let mut desk = Desk::default();
        desk.no_limiter();
        let (track, clip) = tone(&mut desk, "Tone", 1.0, 8.0);
        Tone { desk, track, clip }
    }
}

/// The sound at a beat, counted from where it began.
#[track_caller]
fn at(heard: &[[f32; 2]], beat: f64) -> f32 {
    heard[(beat * BEAT as f64) as usize][0]
}

#[track_caller]
fn near(x: f32, want: f32) {
    assert!(
        (x - want).abs() < want.abs() * 0.01 + 1e-4,
        "{x}, not {want}"
    );
}

#[test]
fn a_note_is_heard_from_its_beat_to_its_end() {
    let mut t = Tone::new();
    let heard = t.desk.hear(0.0, 10 * BEAT);
    assert!(heard[..BEAT].iter().all(|x| *x == [0.0; 2]));
    assert_ne!(heard[BEAT + 10], [0.0; 2]);
    for beat in [1.5, 5.0, 8.9] {
        near(at(&heard, beat), LEVEL);
    }
    assert_eq!(at(&heard, 9.5), 0.0);
}

#[test]
fn a_song_can_be_played_with_nothing_or_with_no_clips_in_it() {
    let mut desk = Desk::default();
    assert!(desk.hear(0.0, 2_000).iter().all(|x| *x == [0.0; 2]));
    desk.track("Empty");
    assert!(desk.hear(0.0, 2_000).iter().all(|x| *x == [0.0; 2]));
}

#[test]
fn a_clips_automation_is_heard_each_time_it_goes_round() {
    let mut t = Tone::new();
    let level = t.desk.own(t.track, Part::Level);
    // The clip lasts two rounds of four beats.
    t.desk.set(t.clip, "loop", beats(4.0));
    let points = [(0.0, 0.0, "hold"), (2.0, -6.0, "hold")];
    t.desk.curve(Some(t.clip), level, "level", &points);
    t.desk.curve(None, level, "level", &[(0.0, -20.0, "hold")]);
    let heard = t.desk.hear(0.0, 9 * BEAT);
    let down = 10f32.powf(-6.0 / 20.0);
    for round in [1.0, 5.0] {
        near(at(&heard, round + 1.0), LEVEL);
        near(at(&heard, round + 3.0), LEVEL * down);
    }
}

#[test]
fn a_macro_moves_a_macro_that_moves_an_lfo_and_a_level() {
    let mut t = Tone::new();
    let level = t.desk.own(t.track, Part::Level);
    let energy = t.desk.node(Id::SONG, "macro", &[]);
    let dirt = t.desk.node(Id::SONG, "macro", &[]);
    t.desk.moves(energy, dirt, "value", 50.0);
    t.desk.moves(dirt, level, "level", -12.0);
    let square = [
        ("shape", "Square".into()),
        ("cycle", 2.0.into()),
        ("depth", 0.0.into()),
    ];
    let lfo = t.desk.node(t.track, "lfo", &square);
    t.desk.moves(energy, lfo, "depth", 100.0);
    let shaken = t.desk.node(t.track, "macro", &[("value", 0.0.into())]);
    t.desk.moves(lfo, shaken, "value", 100.0);
    let still = t.desk.hear(0.0, 6 * BEAT);
    near(at(&still, 4.5), LEVEL);

    // All the way up, the second goes halfway, so the level goes down by 6 dB.
    t.desk.set(energy, "set.value", 100.0);
    let moved = t.desk.hear(0.0, 6 * BEAT);
    near(at(&moved, 4.5), LEVEL * 10f32.powf(-6.0 / 20.0));
    // And with the LFO on the level too, it goes up and down.
    t.desk.moves(shaken, level, "level", -20.0);
    let shaken = t.desk.hear(0.0, 6 * BEAT);
    let both = [at(&shaken, 4.5), at(&shaken, 5.5)];
    assert!((both[0] / both[1]).log10().abs() > 0.5, "{both:?}");
}

#[test]
fn a_muted_kick_still_ducks_the_bass() {
    let mut t = Tone::new();
    let (kick, _) = tone(&mut t.desk, "Kick", 4.0, 1.0);
    let muted = t.desk.own(kick, Part::Mute);
    t.desk.set(muted, "set.mute", true);
    let mute = t.desk.own(t.track, Part::Mute);
    let into = t.desk.song.records().naming_of(mute, Kind::Cable);
    // The bass goes through a compressor that listens to the kick.
    let into: Vec<_> = into.collect();
    let goes_in = into.into_iter().find(|cable| {
        let from = t.desk.song.records().get(*cable).unwrap().get("from");
        let from = from.and_then(song::Value::id).unwrap();
        from.kind() == Kind::Node && t.desk.is(from) == "notes"
    });
    let set = [
        ("threshold", (-40.0).into()),
        ("ratio", 20.0.into()),
        ("attack", 1.0.into()),
        ("release", 50.0.into()),
    ];
    let duck = t.desk.node(t.track, "compressor", &set);
    t.desk.set(goes_in.unwrap(), "to", duck);
    t.desk.cable(duck, mute);
    let cable = t.desk.join(kick, "raw", duck, "trigger", None);
    let heard = t.desk.hear(0.0, 7 * BEAT);
    near(at(&heard, 3.5), LEVEL);
    assert!(
        at(&heard, 4.5) < LEVEL / 10.0,
        "it's ducked: {}",
        at(&heard, 4.5)
    );
    near(at(&heard, 6.5), LEVEL);
    // After the mute there's nothing to duck to.
    t.desk.set(cable, "tap", "before");
    let heard = t.desk.hear(0.0, 7 * BEAT);
    near(at(&heard, 4.5), LEVEL);
}

#[test]
fn a_send_adds_to_what_is_heard() {
    let mut t = Tone::new();
    let echo = t.desk.track("Return");
    let out = t.desk.own(t.track, Part::Level);
    let feed = t.desk.song.new_id(Kind::Node);
    let cable = [out, feed].map(|_| t.desk.song.new_id(Kind::Cable));
    let feed_is = [
        ("in", t.track.into()),
        ("is", "feed".into()),
        ("name", "Feed".into()),
        ("on", true.into()),
        ("set.level", (-6.0).into()),
    ];
    t.desk.edit(vec![
        Step::make(feed, feed_is),
        Step::make(
            cable[0],
            [
                ("from", out.into()),
                ("to", feed.into()),
                ("into", "sound".into()),
            ],
        ),
        Step::make(cable[1], [("from", feed.into()), ("to", echo.into())]),
    ]);
    let heard = t.desk.hear(0.0, 4 * BEAT);
    near(at(&heard, 3.0), LEVEL * (1.0 + 10f32.powf(-6.0 / 20.0)));
}

#[test]
fn playing_from_the_middle_of_a_held_note_plays_the_rest_of_its_recording() {
    let mut desk = Desk::default();
    desk.no_limiter();
    let (track, _) = tone(&mut desk, "Long", 1.0, 16.0);
    // It gets louder all through, so how loud it is says how far into it this is.
    let rises = (0..480_000).map(|i| [i as f32 / 480_000.0; 2]);
    desk.recordings.add("Long", RATE, rises.collect());
    let whole = desk.hear(0.0, 18 * BEAT);
    near(at(&whole, 9.0), 0.4);
    for from in [2.0, 9.0, 13.3] {
        let part = desk.hear(from, 2 * BEAT);
        // After a few ms in which the note begins.
        for beat in [0.1, 1.0, 1.9] {
            near(at(&part, beat), at(&whole, from + beat));
        }
    }
    // It isn't played in a clip that only begins after the note has ended.
    desk.clip(track, 17.0, 4.0, 4.0, 0.0);
    assert_eq!(at(&desk.hear(17.5, BEAT), 0.5), 0.0);
}
