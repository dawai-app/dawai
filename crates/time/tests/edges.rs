//! Places that are easy to get wrong.
use time::*;

/// A song in one signature, with tempos given as where, how fast, and whether it glides.
fn map(top: u32, bottom: u32, tempos: &[(i64, f64, bool)]) -> Result<TimeMap, TimeError> {
    let tempos: Vec<_> = tempos
        .iter()
        .map(|&(at, bpm, glides)| TempoChange {
            at: Ticks(at),
            bpm,
            glides,
        })
        .collect();
    TimeMap::new(
        &[SignatureChange {
            at: Ticks(0),
            top,
            bottom,
        }],
        &tempos,
    )
}

#[test]
fn three_decimals_of_a_quarter_note_give_every_tick_back() {
    for tick in (0..10_000).chain(1_000_000_000..1_000_010_000) {
        let written = format!("{:.3}", Ticks(tick).quarters());
        assert_eq!(Ticks::from_quarters(written.parse().unwrap()), Ticks(tick));
    }
}

#[test]
fn before_the_song_the_first_signature_and_tempo_carry_on_backwards() {
    let map = map(4, 4, &[(0, 120.0, true), (3840, 60.0, false)]).unwrap();
    assert_eq!(map.bar_beat(Ticks(-960)), BarBeat { bar: 0, beat: 4.0 });
    assert_eq!(map.seconds(Ticks(-960)), Seconds(-0.5));
    assert_eq!(map.ticks_at_seconds(Seconds(-0.5)), FineTicks(-960.0));
    assert_eq!(map.next(Line::Bar, Ticks(-960)), Ticks(0));
    assert_eq!(map.next(Line::Beat, Ticks(-961)), Ticks(-960));
}

#[test]
fn a_place_on_a_line_is_still_on_it_after_going_through_seconds() {
    let map = map(4, 4, &[(0, 133.7, false)]).unwrap();
    for bar in 0..100_000 {
        let line = Ticks(bar * 3840);
        let now = map.ticks_at_seconds(map.seconds(line));
        assert_eq!(map.next(Line::Bar, now.next_whole()), line);
    }
    // One sample later is past it, even at the slowest tempo and a very high sample rate.
    assert_eq!(
        FineTicks(3840.0 + 320.0 / 192_000.0).next_whole(),
        Ticks(3841)
    );
}

#[test]
fn the_slightest_glide_takes_as_long_as_none() {
    let end = 100_000_000;
    for to in [120.0, 120.0 + 1e-13, 120.0 - 1e-10] {
        let map = map(4, 4, &[(0, 120.0, true), (end, to, false)]).unwrap();
        let found = map.seconds(Ticks(end)).0;
        assert!(
            (found - end as f64 / 1920.0).abs() < 1e-6,
            "gliding to {to}: {found}"
        );
    }
}

#[test]
fn the_ends_of_what_is_allowed_are_allowed() {
    for (top, bottom, bpm) in [(1, 1, 20.0), (32, 32, 400.0)] {
        assert!(map(top, bottom, &[(0, bpm, false)]).is_ok());
    }
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    for bpm in [f64::NAN, f64::INFINITY, -120.0] {
        assert!(map(4, 4, &[(0, bpm, false)]).is_err());
    }
    let map = map(4, 4, &[(0, 120.0, false)]).unwrap();
    for beat in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(map.ticks_at_bar_beat(BarBeat { bar: 1, beat }).is_err());
    }
    let refusal = map
        .ticks_at_bar_beat(BarBeat {
            bar: i64::MAX,
            beat: 1.0,
        })
        .unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "Bar 9223372036854775807 is too far away to count in ticks."
    );
}

/// A panic while playing would stop the sound.
#[test]
fn no_position_or_time_makes_it_panic() {
    let map = map(32, 1, &[(0, 120.0, true), (3840, 60.0, false)]).unwrap();
    for tick in [i64::MIN, i64::MAX] {
        map.bar_beat(Ticks(tick));
        map.next(Line::Bars(std::num::NonZeroU32::MAX), Ticks(tick));
        map.seconds(Ticks(tick));
    }
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        map.ticks_at_seconds(Seconds(number)).next_whole();
        map.seconds(FineTicks(number)).nearest_sample(48_000.0);
        map.first_tick(i64::MIN, number);
        map.first_tick(i64::MAX, number);
    }
}

#[test]
fn other_bars_are_the_same_tempo() {
    let steady = map(4, 4, &[(0, 120.0, false)]).unwrap();
    assert!(steady.has_the_tempo_of(&map(3, 4, &[(0, 120.0, false)]).unwrap()));
    let glides = [(0, 120.0, true), (3_840, 121.0, false)];
    let steps = [(0, 120.0, false), (3_840, 121.0, false)];
    for tempos in [&[(0, 120.5, false)][..], &glides, &steps] {
        assert!(!steady.has_the_tempo_of(&map(4, 4, tempos).unwrap()));
    }
    let [glides, steps] = [glides, steps].map(|tempos| map(4, 4, &tempos).unwrap());
    assert!(!glides.has_the_tempo_of(&steps));
}
