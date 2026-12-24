//! The table of units in plan/node-files.md: how each is written, moved by a cable, and scaled.
use kit::Wide;
use kit::describe::{Setting, Unit};

const fn setting(unit: Unit, lowest: f32, highest: f32) -> Setting {
    Setting {
        id: "it",
        unit,
        lowest,
        highest,
        start: lowest,
        choices: &[],
        fast: false,
        help: "Help.",
    }
}
const CUTOFF: Setting = setting(Unit::Hz, 20.0, 20_000.0);
const TUNE: Setting = setting(Unit::Semitones, -48.0, 48.0);
const THRESHOLD: Setting = setting(Unit::Db, -60.0, 0.0);
const LEVEL: Setting = setting(Unit::Level, -60.0, 6.0);
const DEPTH: Setting = setting(Unit::Percent, 0.0, 100.0);
const ATTACK: Setting = setting(Unit::Ms, 0.1, 20_000.0);
const CYCLE: Setting = setting(Unit::Beats, 0.0625, 64.0);
const RATIO: Setting = setting(Unit::Ratio, 1.0, 20.0);
const VOICES: Setting = setting(Unit::Count, 1.0, 64.0);
const KEY: Setting = setting(Unit::Pitch, 0.0, 127.0);
const SHAPE: Setting = Setting {
    choices: &["Sine", "Saw", "Square"],
    ..setting(Unit::Choice, 0.0, 2.0)
};
const HOLD: Setting = Setting {
    choices: &["off", "on"],
    ..setting(Unit::Switch, 0.0, 1.0)
};

#[test]
fn how_each_is_written() {
    for (setting, x, words) in [
        (&CUTOFF, 800.0, "800 Hz"),
        (&CUTOFF, 1200.0, "1.2 kHz"),
        (&CUTOFF, 1234.56, "1.23456 kHz"),
        (&CUTOFF, 999.9999, "1 kHz"),
        (&TUNE, 7.0, "+7 st"),
        (&TUNE, -0.5, "-0.5 st"),
        (&TUNE, 0.0, "0 st"),
        (&THRESHOLD, -60.0, "-60 dB"),
        (&THRESHOLD, -0.0, "0 dB"),
        (&LEVEL, -6.0, "-6 dB"),
        (&LEVEL, -60.0, "off"),
        (&DEPTH, 35.0, "35 %"),
        (&ATTACK, 0.1, "0.1 ms"),
        (&ATTACK, 120.0, "120 ms"),
        (&ATTACK, 1500.0, "1.5 s"),
        (&CYCLE, 0.5, "0.5 beats"),
        (&CYCLE, 0.0625, "0.0625 beats"),
        (&CYCLE, 1.0, "1 beat"),
        (&CYCLE, 2.0, "2 beats"),
        (&RATIO, 4.0, "4:1"),
        (&VOICES, 3.0, "3"),
        (&KEY, 24.0, "C1"),
        (&KEY, 60.0, "C4"),
        (&KEY, 69.0, "A4"),
        (&KEY, 0.0, "C-1"),
        (&KEY, 61.0, "C#4"),
        (&SHAPE, 1.0, "Saw"),
        (&HOLD, 1.0, "on"),
    ] {
        assert_eq!(setting.written(x), words);
        let read = setting.read(words).unwrap();
        assert!(
            (read - f64::from(x)).abs() <= read.abs() * 1e-5,
            "{words}: {read}"
        );
        // As the words for a change have it, and in capitals.
        assert_eq!(
            setting.read(&words.replace(' ', "\u{a0}")),
            Some(read),
            "{words}"
        );
        assert_eq!(setting.read(&words.to_uppercase()), Some(read), "{words}");
    }
}

#[test]
fn other_ways_to_write_each() {
    for (setting, words, x) in [
        (&CUTOFF, "400", 400.0),
        (&CUTOFF, "400Hz", 400.0),
        (&CUTOFF, " 1.23457kHz ", 1234.57),
        (&CUTOFF, "2k", 2000.0),
        (&TUNE, "-3", -3.0),
        (&TUNE, "\u{2212}3 semitones", -3.0),
        (&LEVEL, "-60 dB", -60.0),
        (&DEPTH, "35%", 35.0),
        (&ATTACK, "1.5 seconds", 1500.0),
        (&ATTACK, "1/4 s", 250.0),
        (&CYCLE, "1/3 beats", 0.333333),
        (&CYCLE, "1/16 beats", 0.0625),
        (&CYCLE, "0.25", 0.25),
        (&RATIO, "4", 4.0),
        (&KEY, "60", 60.0),
        (&KEY, "Db4", 61.0),
        (&KEY, "D♭4", 61.0),
        (&KEY, "bb3", 58.0),
        (&KEY, "b3", 59.0),
        (&KEY, "Cb4", 59.0),
        (&KEY, "B#3", 60.0),
        (&KEY, "F♯-1", 6.0),
        // A note, and how agents are shown one.
        (&CUTOFF, "F1", 43.6535),
        (&CUTOFF, "f#1", 46.2493),
        (&CUTOFF, " Gb1 ", 46.2493),
        (&CUTOFF, "A♭2", 103.826),
        (&CUTOFF, "a4", 440.0),
        (&CUTOFF, "43.6535 Hz (F1)", 43.6535),
        (&CUTOFF, "1.76\u{a0}kHz (A6)", 1760.0),
        // Out of range, which isn't for this to say.
        (&CUTOFF, "1 Hz", 1.0),
        (&CUTOFF, "C-1", 8.1758),
    ] {
        assert_eq!(setting.read(words), Some(x), "{words}");
    }
}

#[test]
fn what_cannot_be_read_is_not_guessed() {
    for (setting, words) in [
        (&CUTOFF, ""),
        (&CUTOFF, "Hz"),
        (&CUTOFF, "400 dB"),
        (&CUTOFF, "400 Hz or so"),
        (&CUTOFF, "4 400 Hz"),
        (&CUTOFF, "1/0"),
        (&CUTOFF, "nan"),
        (&CUTOFF, "inf"),
        (&CUTOFF, "off"),
        (&CUTOFF, "F"),
        (&CUTOFF, "H1"),
        (&CUTOFF, "(F1)"),
        (&CUTOFF, "400 Hz (or so)"),
        (&CUTOFF, "C100000"),
        // Only Hz is a note.
        (&TUNE, "F1"),
        (&ATTACK, "120 ms (F1)"),
        (&THRESHOLD, "off"),
        (&CYCLE, "2 bars"),
        // To a musician that's a note, and a beat has four of them.
        (&CYCLE, "1/16"),
        (&CYCLE, "1/3"),
        (&RATIO, "4:2"),
        (&VOICES, "3 voices"),
        (&KEY, "H2"),
        (&KEY, "C"),
        (&KEY, "C##4"),
        (&KEY, "C999999999999"),
        (&KEY, "C2000000000"),
        (&SHAPE, "1"),
        (&SHAPE, "Sin"),
        (&HOLD, "yes"),
    ] {
        assert_eq!(setting.read(words), None, "{words}");
    }
    assert_eq!(setting(Unit::Sample, 0.0, 0.0).read("1"), None);
    assert_eq!(setting(Unit::Text, 0.0, 0.0).read("1"), None);
}

#[test]
fn how_a_cable_moves_each() {
    // What it's set to, the amount as written in a song, how that reads, and where it is when the control gives 1 and -1.
    for (setting, set, amount, words, up, down) in [
        (&CUTOFF, 1000.0, 12.0, "+12 st", 2000.0, 500.0),
        (&TUNE, 1.0, 7.0, "+7 st", 8.0, -6.0),
        (&THRESHOLD, -20.0, 6.0, "+6 dB", -14.0, -26.0),
        (&LEVEL, -20.0, -6.0, "-6 dB", -26.0, -14.0),
        (&DEPTH, 50.0, 20.0, "+20 %", 70.0, 30.0),
        (&ATTACK, 100.0, 2.0, "x2", 200.0, 50.0),
        (&CYCLE, 4.0, 0.5, "x0.5", 2.0, 8.0),
        (&RATIO, 4.0, 2.0, "x2", 8.0, 2.0),
        (&VOICES, 8.0, 3.0, "+3", 11.0, 5.0),
    ] {
        assert_eq!(setting.amount_written(amount).unwrap(), words);
        for words in [words, words.trim_start_matches(['+', 'x'])] {
            assert_eq!(setting.read_amount(words), Some(amount.into()), "{words}");
        }
        let by = setting.amount(amount).unwrap();
        let Wide([moved_up, moved_down, still]) = setting.moved(set, Wide([by, -by, 0.0]));
        assert!((moved_up / up - 1.0).abs() < 1e-5, "{words}: {moved_up}");
        assert!(
            (moved_down / down - 1.0).abs() < 1e-5,
            "{words}: {moved_down}"
        );
        assert_eq!(still, set, "nothing moving it leaves it exactly as it was");
    }
    for only_set in [&KEY, &SHAPE, &HOLD] {
        assert_eq!(
            (only_set.amount(1.0), only_set.amount_written(1.0)),
            (None, None)
        );
        assert_eq!(only_set.moved(1.0, Wide([1.0])), Wide([1.0]));
    }
    assert_eq!(
        (ATTACK.amount(0.0), ATTACK.amount(-2.0)),
        (None, None),
        "a times is always above 0"
    );
}

#[test]
fn moving_stays_in_range_and_counts_stay_whole() {
    assert_eq!(
        CUTOFF.moved(10_000.0, Wide([60.0, -200.0])),
        Wide([20_000.0, 20.0])
    );
    // Rounded once, after everything has been added: 8.4 and 0.4 more is 8.8, so 9.
    assert_eq!(
        VOICES.moved(8.0, Wide([0.4, 0.4 + 0.4, -100.0])),
        Wide([8.0, 9.0, 1.0])
    );
}

#[test]
fn ramps_and_knobs_follow_the_scale() {
    assert!((CUTOFF.between(100.0, 6400.0, 0.5) - 800.0).abs() < 0.01);
    assert!((ATTACK.between(1.0, 100.0, 0.5) - 10.0).abs() < 0.001);
    assert_eq!(DEPTH.between(0.0, 50.0, 0.5), 25.0);
    assert_eq!(VOICES.between(1.0, 4.0, 0.5), 3.0); // whole
    assert_eq!(
        (SHAPE.between(0.0, 2.0, 0.9), SHAPE.between(0.0, 2.0, 1.0)),
        (0.0, 2.0)
    ); // only at the end
    for setting in [&CUTOFF, &TUNE, &LEVEL, &DEPTH, &ATTACK, &CYCLE, &RATIO] {
        assert_eq!(
            (setting.at_place(0.0), setting.at_place(1.0)),
            (setting.lowest, setting.highest)
        );
        for i in 0..=10 {
            let place = i as f32 / 10.0;
            assert!((setting.place(setting.at_place(place)) - place).abs() < 1e-4);
        }
    }
    assert_eq!(
        (KEY.at_place(0.5), SHAPE.at_place(0.5), HOLD.at_place(1.0)),
        (64.0, 1.0, 1.0)
    );
    assert_eq!((TUNE.centre(), DEPTH.centre()), (Some(0.0), None));
}

#[test]
fn a_wrong_value_is_told_in_words() {
    assert_eq!(CYCLE.check(4.0), Ok(()));
    assert_eq!(
        CYCLE.check(100.0).unwrap_err(),
        "it goes from 0.0625 beats to 64 beats, not 100 beats"
    );
    assert_eq!(
        LEVEL.check(20.0).unwrap_err(),
        "it goes from off to 6 dB, not 20 dB"
    );
    assert_eq!(
        VOICES.check(2.5).unwrap_err(),
        "it is a whole number, not 2.5"
    );
    assert_eq!(
        SHAPE.check(3.0).unwrap_err(),
        "it is one of Sine, Saw, Square, counted from 0, not 3"
    );
    assert!(CYCLE.check(f32::NAN).is_err());
}

#[test]
fn an_amount_that_cannot_be_read_is_not_guessed() {
    for (setting, words) in [
        (&CUTOFF, "x2"),
        (&CUTOFF, "+400 Hz"),
        (&ATTACK, "+20 ms"),
        (&LEVEL, "off"),
        (&KEY, "+7"),
        // In Hz, or in semitones?
        (&CUTOFF, "100"),
        (&CUTOFF, "+100"),
        // Longer, or half as long?
        (&ATTACK, "+0.5"),
        (&CYCLE, "+2"),
        (&RATIO, "x+2"),
        (&HOLD, "on"),
    ] {
        assert_eq!(setting.read_amount(words), None, "{words}");
    }
    assert_eq!(ATTACK.read_amount("X\u{a0}1.5"), Some(1.5));
    assert_eq!(ATTACK.read_amount("2"), Some(2.0));
    assert_eq!(TUNE.read_amount("+7"), Some(7.0));
}
