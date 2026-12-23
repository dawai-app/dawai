
/// Whatever is still sounding where a recording was cut doesn't begin there.
#[test]
fn low_sounds_cut_in_the_middle_have_no_hit() {
    let mut low = Made::new(48_000, 1.2);
    chord_from(33.0, &mut low, 0.0, 2.0, 0.06, 0.005, 3);
    let mut note = Made::new(48_000, 1.2);
    bass(&mut note, 0.0, 2.0, 31.0);
    for (name, made) in [("a chord", low), ("a bass note", note)] {
        for cut in 0..8 {
            // Not a whole number of its waves apart.
            let from = 9_600 + cut * 1_237;
            let hits = hits(48_000, &made.sound[from..from + 24_000], CLEAR).unwrap();
            assert!(hits.is_empty(), "{name} cut at {from}: {hits:?}");
        }
    }
}

/// The next drum comes before the first has settled.
#[test]
fn a_quick_loop_has_a_hit_on_its_first_drum() {
    for bpm in [150.0, 180.0] {
        let found = drums(48_000, bpm, 0.0).found();
        assert!(!found.missed.contains(&0.0), "{bpm} bpm: {found:?}");
    }
}
