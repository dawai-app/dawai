use super::*;
use crate::plan::Note;
use time::Ticks;

const RULES: Rules = Rules {
    voices: 2,
    lowest: 0.0,
    highest: 127.0,
    velocity: 1.0,
    play: Play::Poly,
    glide: 0.0,
    to_the_end: false,
};

fn note(key: u8, sample: usize, ends: i64) -> Event {
    Event::Begins(Begins {
        note: Note {
            at: Ticks(0),
            long: Ticks(1),
            key,
            velocity: 127,
        },
        sample,
        ends,
        new: true,
        written: Written {
            key,
            ..Written::NOWHERE
        },
        gone: 0.0,
        since: 0.0,
        seed: 0,
        cut_off: false,
    })
}

fn begin(voices: &mut Voices, rules: &Rules, key: u8, sample: usize, ends: i64) {
    voices.take(note(key, sample, ends), rules, (0.0, 0.0));
}

/// The keys that play, and those that fade.
fn keys(voices: &Voices) -> (Vec<u8>, Vec<u8>) {
    let which = |taken| {
        let these = voices.all.iter().filter(|v| v.on && v.is_taken() == taken);
        let mut keys: Vec<_> = these.map(|v| v.key as u8).collect();
        keys.sort();
        keys
    };
    (which(false), which(true))
}

/// As if every voice had played a block, and is this loud now.
fn next(voices: &mut Voices, loud: impl Fn(u8) -> f32) {
    voices.now += BLOCK as i64;
    for voice in voices.all.iter_mut().filter(|v| v.on) {
        voice.blocks += 1;
        voice.now = loud(voice.key as u8);
    }
}

#[test]
fn the_quietest_that_was_let_go_makes_room_and_then_the_oldest() {
    let rules = Rules { voices: 3, ..RULES };
    let mut voices = Voices::new(3, 240);
    for (key, ends) in [(60, 9_000), (61, 20), (62, 20)] {
        begin(&mut voices, &rules, key, 0, ends);
    }
    next(&mut voices, |key| if key == 62 { 0.2 } else { 0.3 });
    begin(&mut voices, &rules, 63, 5, 9_000);
    assert_eq!(keys(&voices), (vec![60, 61, 63], vec![62]));
    begin(&mut voices, &rules, 64, 5, 9_000);
    assert_eq!(keys(&voices), (vec![60, 63, 64], vec![61, 62]));
    begin(&mut voices, &rules, 65, 6, 9_000);
    assert_eq!(keys(&voices), (vec![63, 64, 65], vec![60, 61, 62]));
}

#[test]
fn of_two_that_are_equal_the_older_goes() {
    let mut voices = Voices::new(2, 240);
    begin(&mut voices, &RULES, 60, 0, 3);
    begin(&mut voices, &RULES, 61, 0, 3);
    next(&mut voices, |_| 0.5);
    begin(&mut voices, &RULES, 62, 0, 9_000);
    assert_eq!(keys(&voices), (vec![61, 62], vec![60]));
}

#[test]
fn a_note_that_has_not_begun_makes_room_without_a_sound() {
    let mut voices = Voices::new(2, 240);
    for key in 60..65 {
        begin(&mut voices, &RULES, key, 7, 9_000);
    }
    assert_eq!(keys(&voices), (vec![63, 64], vec![]));
}

#[test]
fn with_every_spare_one_fading_the_nearest_to_silent_is_cut() {
    let mut voices = Voices::new(2, 240);
    assert_eq!(voices.all.len(), 16);
    // Two play and fourteen fade.
    for key in 0..16 {
        begin(&mut voices, &RULES, key, key as usize, 9_000);
    }
    next(&mut voices, |key| if key == 9 { 0.1 } else { 1.0 });
    begin(&mut voices, &RULES, 100, 0, 9_000);
    let (play, fade) = keys(&voices);
    assert_eq!(play, [15, 100]);
    assert_eq!(fade, (0..15).filter(|key| *key != 9).collect::<Vec<_>>());
}

#[test]
fn one_that_has_nearly_faded_is_cut_before_one_that_was_quieter() {
    let mut voices = Voices::new(2, 240);
    begin(&mut voices, &RULES, 0, 0, 9_000);
    begin(&mut voices, &RULES, 1, 0, 9_000);
    next(&mut voices, |_| 1.0);
    begin(&mut voices, &RULES, 2, 0, 9_000); // the first one begins to fade
    for _ in 0..6 {
        next(&mut voices, |_| 1.0);
    }
    for key in 3..16 {
        begin(&mut voices, &RULES, key, key as usize, 9_000);
    }
    next(&mut voices, |key| match key {
        0 => 0.5,
        5 => 0.2,
        _ => 1.0,
    });
    begin(&mut voices, &RULES, 100, 0, 9_000);
    let (play, fade) = keys(&voices);
    assert_eq!(play, [15, 100]);
    assert_eq!(fade, (1..15).collect::<Vec<_>>());
}

#[test]
fn in_a_late_box_one_is_only_silent_once_its_sound_has_left() {
    // By its own time the first has faded, but it's heard 160 samples later, so it's still louder than the sixth.
    let mut voices = Voices::new(2, 240);
    voices.late = 160;
    begin(&mut voices, &RULES, 0, 0, 9_000);
    begin(&mut voices, &RULES, 1, 0, 9_000);
    next(&mut voices, |_| 1.0);
    begin(&mut voices, &RULES, 2, 0, 9_000); // the first one begins to fade
    for _ in 0..7 {
        next(&mut voices, |_| 1.0);
    }
    for key in 3..16 {
        begin(&mut voices, &RULES, key, key as usize, 9_000);
    }
    next(&mut voices, |key| if key == 5 { 0.2 } else { 1.0 });
    begin(&mut voices, &RULES, 100, 0, 9_000);
    assert!(keys(&voices).1.contains(&0) && !keys(&voices).1.contains(&5));
}

#[test]
fn a_voice_knows_which_note_it_plays() {
    let mut voices = Voices::new(2, 240);
    let Event::Begins(begins) = note(64, 3, 9_000) else {
        unreachable!()
    };
    let written = Written {
        at: Ticks(-70),
        ..begins.written
    };
    voices.take(
        Event::Begins(Begins { written, ..begins }),
        &RULES,
        (0.0, 0.0),
    );
    let voice = &voices.all[voices.newest().unwrap()];
    assert_eq!((voice.key, voice.written.at), (64.0, written.at));
}

#[test]
fn fewer_voices_take_more_away_at_the_next_note() {
    let mut voices = Voices::new(8, 240);
    let eight = Rules { voices: 8, ..RULES };
    for key in 60..68 {
        begin(&mut voices, &eight, key, 0, 9_000);
    }
    next(&mut voices, |_| 1.0);
    begin(&mut voices, &RULES, 70, 0, 9_000);
    assert_eq!(keys(&voices).0, [67, 70]);
}

#[test]
fn only_notes_in_the_range_play_and_velocity_is_squared() {
    let rules = Rules {
        lowest: 60.0,
        highest: 61.0,
        velocity: 0.5,
        voices: 8,
        ..RULES
    };
    let mut voices = Voices::new(8, 240);
    for key in [59, 60, 61, 62] {
        begin(&mut voices, &rules, key, 0, 9_000);
    }
    assert_eq!(keys(&voices).0, [60, 61]);
    let Event::Begins(mut soft) = note(60, 0, 9_000) else {
        unreachable!()
    };
    soft.note.velocity = 64;
    voices.take(Event::Begins(soft), &rules, (0.0, 0.0));
    let voice = voices.all[voices.newest().unwrap()];
    let square = (64.0f32 / 127.0).powi(2);
    assert_eq!(voice.velocity, 64.0 / 127.0);
    assert!((voice.loud.to - (0.5 + 0.5 * square)).abs() < 1e-6);
    assert_eq!(voices.all[0].loud.to, 1.0);
}

#[test]
fn a_taken_voice_fades_from_what_it_has_not_given_yet() {
    let mut voices = Voices::new(1, 240);
    let one = Rules { voices: 1, ..RULES };
    begin(&mut voices, &one, 60, 20, 9_000);
    next(&mut voices, |_| 1.0);
    // Its own block has already given up to sample 20 of this one.
    begin(&mut voices, &one, 61, 4, 9_000);
    let old = voices.all[0];
    assert_eq!(old.left(old.next() - 1, 240), 1.0);
    assert!((old.left(old.next(), 240) - 239.0 / 240.0).abs() < 1e-6);
    assert_eq!(old.left(old.next() + 239, 240), 0.0);
}
