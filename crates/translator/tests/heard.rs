//! Songs as they sound, with the real nodes.
use common::*;
use engine::Start;
use song::{Id, Kind, Part, Step};
use translator::{ByPlayer, Given, Plays};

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
    let sample = desk.sample(name, vec![[LEVEL; 2]; 480_000], &[]);
    let (track, clip) = track_of(desk, name, sample, at, long);
    desk.notes(clip, &[(0.0, long, 60, 127)]);
    (track, clip)
}

/// A track that plays this recording in a Notes box, with an empty clip.
fn track_of(desk: &mut Desk, name: &str, sample: Id, at: f64, long: f64) -> (Id, Id) {
    let track = desk.track(name);
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, mute);
    (track, desk.clip(track, at, long, long, 0.0))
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
fn a_recording_at_44_100_keeps_its_pitch_and_its_length() {
    // One second of 441 Hz: 100 samples each time round there, and 108.8 as it's heard.
    let turn = |i: usize, each: f64| (i as f64 / each * std::f64::consts::TAU).sin() as f32;
    let sound = (0..44_100).map(|i| [turn(i, 100.0) * LEVEL; 2]).collect();
    let mut desk = Desk::default();
    desk.no_limiter();
    let sample = desk.sample_at(44_100, "tone.wav", sound, &[]);
    let (_, clip) = track_of(&mut desk, "Tone", sample, 0.0, 4.0);
    desk.notes(clip, &[(0.0, 4.0, 60, 127)]);
    let heard = desk.hear(0.0, 4 * BEAT);
    for (i, [left, _]) in heard[..48_000].iter().enumerate().skip(300) {
        let wants = turn(i, 48_000.0 / 441.0) * LEVEL;
        // Its end may ring a little.
        if i < 47_900 {
            assert!(
                (left - wants).abs() < 2e-3,
                "at {i} it's {left}, not {wants}"
            );
        }
    }
    assert!(heard[48_100..].iter().all(|x| x[0].abs() < 1e-4));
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
    desk.recordings.add("Long", RATE, rises.collect::<Vec<_>>());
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

/// A track with a recording of two seconds that never stops, and a sampler with one slice of it on each key from 60 up.
struct Chops {
    desk: Desk,
    kit: Id,
    clip: Id,
    /// The recording, played whole by one note.
    whole: Vec<[f32; 2]>,
}

/// Two tones, never the same twice and far from silent at any cut. The sides differ.
fn ringing(rate: u32) -> Vec<[f32; 2]> {
    let tone = |i: usize, hz: f64| (i as f64 / rate as f64 * hz * std::f64::consts::TAU).cos();
    (0..2 * rate as usize)
        .map(|i| [tone(i, 97.3), tone(i, 211.7)].map(|x| (0.3 * x + 0.3 * tone(i, 440.1)) as f32))
        .collect()
}

impl Chops {
    fn new(rate: u32) -> Chops {
        Chops::of(rate, ringing(rate))
    }

    /// Two seconds, cut in 8, each half a beat.
    fn of(rate: u32, sound: Vec<[f32; 2]>) -> Chops {
        let mut desk = Desk::default();
        desk.no_limiter();
        let track = desk.track("Chops");
        let sample = desk.make(
            Kind::Sample,
            &[
                ("name", "ringing.wav".into()),
                ("file", "ringing.wav".into()),
                ("rate", i64::from(rate).into()),
                ("frames", (sound.len() as i64).into()),
                ("channels", 2i64.into()),
            ],
        );
        desk.recordings.add("ringing.wav", rate, sound);
        let kit = desk.node(track, "notes", &[]);
        let sampler = desk.node(kit, "sampler", &[]);
        let line = desk.entry(sampler, "samples", Some(0.0), &[("sample", sample.into())]);
        desk.cable(sampler, kit);
        let mute = desk.own(track, Part::Mute);
        desk.cable(kit, mute);
        let clip = desk.clip(track, 0.0, 8.0, 8.0, 0.0);
        let note = desk.notes(clip, &[(0.0, 5.0, 60, 127)])[0];
        let whole = desk.hear(0.0, 5 * BEAT);

        desk.edit(vec![Step::Remove(line), Step::Remove(note)]);
        let places: Vec<i64> = (0..8).map(|i| i * i64::from(rate) / 4).collect();
        let cuts = desk.song.cut(sample, &places);
        desk.edit(cuts);
        for (i, at) in places.iter().enumerate() {
            let records = desk.song.records();
            let mut slices = records.naming_of(sample, Kind::Entry);
            let here = |id: &Id| records.value(*id, "set.at") == Some((*at).into());
            let slice = slices.find(here).unwrap();
            drop(slices);
            let key = 60 + i as i64;
            let plays = [
                ("sample", slice.into()),
                ("lowest", key.into()),
                ("highest", key.into()),
                ("follow", false.into()),
            ];
            desk.entry(sampler, "samples", Some(i as f64 + 1.0), &plays);
        }
        Chops {
            desk,
            kit,
            clip,
            whole,
        }
    }

    /// Each slice in turn, for as long as it lasts.
    fn in_a_row(&mut self) -> Vec<[f32; 2]> {
        let notes: Vec<_> = (0..8).map(|i| (i as f64 * 0.5, 0.5, 60 + i, 127)).collect();
        self.desk.notes(self.clip, &notes);
        self.desk.hear(0.0, 5 * BEAT)
    }

    /// How far a row of slices ever is from the recording, against its loudest. Its very end isn't looked at: the last
    /// slice fades there.
    fn off(&mut self) -> f32 {
        let row = self.in_a_row();
        let all = 0..4 * BEAT - 60;
        let far = |(a, b): (&[f32; 2], &[f32; 2])| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        let off = row[all.clone()]
            .iter()
            .zip(&self.whole[all.clone()])
            .map(far);
        let loudest = self.whole[all]
            .iter()
            .flatten()
            .fold(0.0f32, |most, x| most.max(x.abs()));
        assert!(loudest > 0.4, "{loudest}");
        off.fold(0.0, f32::max) / loudest
    }

    /// How much quieter and how much louder than the recording a row of slices gets for 3 ms, near any of the cuts, in dB.
    fn strays(&mut self) -> [f32; 2] {
        let row = self.in_a_row();
        let power = |sound: &[[f32; 2]]| sound.iter().flatten().map(|x| x * x).sum::<f32>();
        let mut most = [0f32; 2];
        for cut in (1..8).map(|i| i * BEAT / 2) {
            for from in cut - 300..cut + 300 {
                let stretch = from..from + 144;
                let [is, was] = [&row, &self.whole].map(|sound| power(&sound[stretch.clone()]));
                let db = 10.0 * (is / was).log10();
                most = [most[0].max(-db), most[1].max(db)];
            }
        }
        most
    }
}

#[test]
fn slices_in_a_row_are_the_recording_again() {
    // At another rate the two fades are up to half a sample apart, and there are 48 in one.
    for (rate, near) in [(48_000, 0.001), (44_100, 0.015), (96_000, 0.015)] {
        let mut chops = Chops::new(rate);
        chops.desk.set(chops.kit, "set.until", "The end");
        let off = chops.off();
        println!("{rate}: at most {:.3} % off", off * 100.0);
        assert!(off < near, "{rate}: {off}");
    }
}

/// Then the note's own release takes some of the last millisecond too.
#[test]
fn slices_let_go_at_each_cut_are_nearly_the_recording() {
    let mut chops = Chops::new(48_000);
    let off = chops.off();
    println!("let go at each cut: at most {:.1} % off", off * 100.0);
    assert!(off < 0.1, "{off}");
}

#[test]
fn a_slice_that_ends_loud_does_not_click() {
    for i in 0..8 {
        let mut chops = Chops::new(48_000);
        chops.desk.set(chops.kit, "set.until", "The end");
        chops.desk.notes(chops.clip, &[(0.0, 4.0, 60 + i, 127)]);
        let heard = chops.desk.hear(0.0, BEAT);
        let steps = heard.windows(2).map(|two| (two[1][0] - two[0][0]).abs());
        let most = steps.fold(0.0, f32::max);
        // The recording's own steps are up to 0.022, and a fade over 1 ms adds up to 0.0125.
        assert!(most < 0.036, "slice {i} jumps by {most}");
        assert!(heard[BEAT / 2 + 60..].iter().all(|x| *x == [0.0; 2]));
    }
}

/// One voice takes over from itself, and still brings the next slice in while the one before goes.
#[test]
fn slices_in_a_row_in_mono_are_hardly_quieter_at_a_cut() {
    let mut chops = Chops::new(48_000);
    chops.desk.set(chops.kit, "set.until", "The end");
    chops.desk.set(chops.kit, "set.play", "Mono");
    let [quieter, louder] = chops.strays();
    println!("mono: {quieter:.2} dB quieter and {louder:.2} dB louder for 3 ms");
    assert!(quieter < 0.5 && louder < 0.5, "{quieter} and {louder}");
}

/// What the fade costs: with a quicker attack the next slice is all there while the one before is still going.
#[test]
fn slices_with_the_quickest_attack_are_too_loud_for_a_moment_at_a_cut() {
    let mut chops = Chops::new(48_000);
    chops.desk.set(chops.kit, "set.until", "The end");
    chops.desk.set(chops.kit, "set.attack", 0.1);
    let [quieter, louder] = chops.strays();
    println!("attack of 0.1 ms: {quieter:.2} dB quieter and {louder:.2} dB louder for 3 ms");
    // Two of the same sound at once would be 6 dB, all the time.
    assert!(louder < 4.0 && quieter < 0.5, "{quieter} and {louder}");
    chops = Chops::new(48_000);
    chops.desk.set(chops.kit, "set.until", "The end");
    let [quieter, louder] = chops.strays();
    assert!(
        louder < 0.05 && quieter < 0.05,
        "with the usual one: {quieter} and {louder}"
    );
}

/// Three clips, each with one note as long as itself: before the four bars, in them, and after them.
#[test]
fn what_a_player_gives_a_whole_track_is_heard_between_the_clips_around_it() {
    let mut t = Tone::new(); // from beat 1 to 9
    for beat in [12.0, 22.0] {
        let clip = t.desk.clip(t.track, beat, 2.0, 2.0, 0.0);
        t.desk.notes(clip, &[(0.0, 2.0, 60, 127)]);
    }
    let note = |at| engine::Note {
        at: beats(at),
        long: beats(1.0),
        key: 60,
        velocity: 127,
    };
    let given = Given {
        clip: None,
        from: beats(4.0),
        begins: beats(4.0),
        long: beats(16.0),
        notes: [note(1.0), note(12.0)].into(),
    };
    let by = ByPlayer {
        over: beats(4.0),
        given: vec![given],
    };
    t.desk.performed.players.insert(t.track, by);
    let heard = t.desk.hear(0.0, 25 * BEAT);
    // The player's are at 5 and 16. What's written in its bars is silent.
    let is_heard = |beat: f64| at(&heard, beat).abs() > LEVEL.abs() / 10.0;
    let all: Vec<usize> = (0..25).filter(|n| is_heard(*n as f64 + 0.5)).collect();
    assert_eq!(
        all.iter().filter(|n| **n > 9).copied().collect::<Vec<_>>(),
        [16, 22, 23]
    );
    assert!([1, 2, 3, 5].iter().all(|n| all.contains(n)) && !all.contains(&0));
}

/// A tone from beat 1 to 9 in a song that ends at 5, of which the level slides down from beat 3 to 7.
fn cut_at_five() -> (Tone, Vec<[f32; 2]>) {
    let mut t = Tone::new();
    let level = t.desk.own(t.track, Part::Level);
    let points = [(3.0, 0.0, "line"), (7.0, -12.0, "hold")];
    t.desk.curve(None, level, "level", &points);
    let whole = t.desk.hear(0.0, 12 * BEAT);
    t.desk.set(Id::SONG, "end", beats(5.0));
    (t, whole)
}

/// Not one sample is different up to it. The note that's held there is let go, and later clips are silent.
#[test]
fn a_song_is_silent_after_its_end_and_the_same_up_to_it() {
    let (mut t, whole) = cut_at_five();
    let heard = t.desk.hear(0.0, 12 * BEAT);
    // A setting slides to where it's going a little ahead, so the last few milliseconds may be on their way.
    let same = 5 * BEAT - 480;
    assert!(heard[..same] == whole[..same]);
    near(at(&heard, 4.9), at(&whole, 4.9));
    let silent = |heard: &[[f32; 2]]| heard.iter().all(|x| x[0].abs() < 1e-4);
    assert!(silent(&heard[5 * BEAT + 2_400..]));
    // From after it, and in bars after it that go round.
    assert!(silent(&t.desk.hear(6.0, 4 * BEAT)));
    let round = Start {
        at: beats(6.0),
        round: Some((beats(6.0), beats(8.0))),
    };
    assert!(silent(&hear(t.desk.plan(), round, 6 * BEAT)));
    // Bars across it: a beat of sound and a beat of silence, each time.
    let round = Start {
        at: beats(4.0),
        round: Some((beats(4.0), beats(6.0))),
    };
    let heard = hear(t.desk.plan(), round, 6 * BEAT);
    for time in [0.0, 2.0, 4.0] {
        assert!(at(&heard, time + 0.5).abs() > 0.2, "{time}");
        assert!(at(&heard, time + 1.5).abs() < 1e-4, "{time}");
    }
    // One that begins later is silent too, and is there again once the end is taken away.
    let later = t.desk.clip(t.track, 10.0, 2.0, 2.0, 0.0);
    t.desk.notes(later, &[(0.0, 2.0, 60, 127)]);
    assert!(silent(&t.desk.hear(9.5, 3 * BEAT)));
    t.desk.edit(vec![Step::clear(Id::SONG, "end")]);
    assert!(at(&t.desk.hear(9.5, 3 * BEAT), 1.0).abs() > 0.1);
}

/// What's launched and what a player gives a whole track go on, at the level that automation has come to at the end.
#[test]
fn after_the_end_automation_stays_and_what_is_launched_or_played_goes_on() {
    let (mut t, _) = cut_at_five();
    // Halfway from 0 dB to -12.
    let stays = LEVEL * 10f32.powf(-6.0 / 20.0);
    let row = t.desk.make(
        Kind::Row,
        &[("name", "Row 1".into()), ("order", 1.0.into())],
    );
    let grid = t.desk.make(
        Kind::Clip,
        &[
            ("in", t.track.into()),
            ("name", "Idea".into()),
            ("loop", beats(4.0).into()),
            ("from", beats(0.0).into()),
            ("row", row.into()),
        ],
    );
    t.desk.notes(grid, &[(0.0, 4.0, 60, 127)]);
    let launched = Plays::Clip {
        clip: grid,
        since: beats(0.0),
    };
    t.desk.performed.tracks.insert(t.track, launched);
    let heard = t.desk.hear(0.0, 12 * BEAT);
    for beat in [5.5, 7.5, 9.5, 11.5] {
        near(at(&heard, beat), stays);
    }
    t.desk.performed.tracks.clear();
    let note = engine::Note {
        at: beats(1.0),
        long: beats(2.0),
        key: 60,
        velocity: 127,
    };
    let given = Given {
        clip: None,
        from: beats(6.0),
        begins: beats(6.0),
        long: beats(4.0),
        notes: [note].into(),
    };
    let by = ByPlayer {
        over: beats(6.0),
        given: vec![given],
    };
    t.desk.performed.players.insert(t.track, by);
    let heard = t.desk.hear(0.0, 12 * BEAT);
    near(at(&heard, 8.5), stays);
    assert!(at(&heard, 6.5).abs() < 1e-4);
}
