
/// As a person plays it, over a chord that's held.
#[test]
fn a_quiet_hat_just_before_a_kick_is_one_hit_with_it() {
    let hat = hiss(6_000.0, 15_000.0, 5);
    for level in [0.0, 0.03] {
        let mut chords = Made::new(48_000, 0.8);
        chord(&mut chords, -1.0, 3.0, level, 0.005, 4);
        for ms in [10, 20, 28] {
            let mut made = chords.clone();
            made.add(0.4, 0.15, [1.0, 1.0], |t| 0.06 * hat(t) * fall(t, 0.05));
            made.add(0.4 + ms as f64 / 1_000.0, 0.4, [1.0, 1.0], kick);
            let near = |hit: &&Hit| hit.frame.abs_diff(19_200) < 1_920;
            let found = made.hits();
            let name = format!("{ms} ms ahead, chord {level}");
            assert_eq!(found.iter().filter(near).count(), 1, "{name}: {found:?}");
        }
    }
}
