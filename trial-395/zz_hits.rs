
// ---- A throwaway trial of #395 by reviewer-95. Append it to crates/measure/tests/hits.rs, never commit it there. NOT RUN YET.
// cargo test -p measure --test hits -- zz_ --nocapture --test-threads=1

/// A bright chord that goes on all through, from before the sound was cut.
fn zz_pad(seconds: f64, level: f64) -> Made {
    let mut made = Made::new(48_000, seconds);
    chord(&mut made, -1.0, seconds + 2.0, level, 0.005, 4);
    made
}

/// A quiet hat a little ahead of a loud kick, as a person plays it, over a held chord. One hit, never none.
#[test]
fn zz_a_quiet_hat_just_before_a_kick_does_not_hide_both() {
    let mut wrong = 0;
    for level in [0.0, 0.01, 0.03, 0.06] {
        for hat_level in [0.03, 0.06, 0.12] {
            for ms in [0, 5, 10, 15, 20, 25, 28] {
                for shift in [0.0, 0.0013, 0.0031] {
                    let mut made = zz_pad(1.0, level);
                    let hat = hiss(6_000.0, 15_000.0, 5);
                    let at = 0.5 + shift;
                    made.add(at, 0.15, [1.0, 1.0], |t| hat_level * hat(t) * fall(t, 0.05));
                    made.add(at + ms as f64 / 1_000.0, 0.4, [1.0, 1.0], kick);
                    let near = |h: &&Hit| (h.frame as f64 / 48_000.0 - at).abs() < 0.04;
                    let n = made.hits().iter().filter(near).count();
                    if n != 1 {
                        wrong += 1;
                        println!("chord {level}, hat {hat_level}, {ms} ms ahead, shift {shift}: {n} hits");
                    }
                }
            }
        }
    }
    assert_eq!(wrong, 0);
}

/// Loops that start right on their first drum, with the next one within the 100 ms that say how loud it settles.
#[test]
fn zz_the_first_drum_of_a_quick_loop_is_found() {
    for bpm in [150.0, 160.0, 170.0, 180.0] {
        let found = drums(48_000, bpm, 0.0).found();
        println!("{bpm}: missed {:?}, extra {:?}", found.missed, found.extra);
        assert!(!found.missed.contains(&0.0), "{bpm} bpm");
    }
    // A roll of equal hats.
    for apart in [0.05, 0.06, 0.07, 0.08, 0.09, 0.1] {
        let mut made = Made::new(48_000, 1.0);
        let hat = hiss(6_000.0, 15_000.0, 5);
        for i in 0..8 {
            made.add(i as f64 * apart, 0.15, [1.0, 1.0], |t| 0.2 * hat(t) * fall(t, 0.05));
            made.begins.push(i as f64 * apart);
        }
        let found = made.found();
        println!("a roll {apart} s apart: missed {:?}, extra {:?}", found.missed, found.extra);
        assert!(!found.missed.contains(&0.0), "{apart} s apart");
    }
}
