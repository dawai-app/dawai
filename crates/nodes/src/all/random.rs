use kit::*;

choices!(When: Beat, Pace, Note, Hit);

node! {
    id: "random", name: "Random",
    about: "Random values, kept until the next beat, note or hit, or at an uneven pace of their own: for steps, drift and irregular faults. Also sample and hold: turn random to 0 % and move value.",
    takes: [trigger],
    gives: Control(fast),
    settings: {
        when:      Choice(When) = When::Beat,  "When it takes a new value: on the beat, at a pace of its own, once for each note in a Notes box, or on each hit of its trigger.";
        every as "Sync": Beats(0.0625..64.0) = 1.0, "With Beat: how many beats each value lasts.";
        pace as "Rate": Hz(0.01..50.0) = 2.0, "With Pace: how many new values a second, whatever the song's tempo.";
        uneven:    Percent(0.0..100.0) = 0.0,  "With Pace: how irregular it is. At 0 % it's steady, and at 100 % the gaps are of every length.";
        threshold: Db(-60.0..0.0)      = -30.0, "With Hit: how loud its trigger must be to count.";
        random:    Percent(0.0..100.0) = 100.0, "How far each new value can land from value, either way. At 0 % it only takes and keeps value.";
        value:     Percent(-100.0..100.0) fast = 0.0, "The middle of the random values. Move it, and that's what it takes and keeps.";
        slide:     Ms(0.1..10000.0)    = 0.1,  "How long it takes to get to each new value. A long one drifts.";
        depth:     Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
    // At 120 beats a minute this is 7,560 samples, so the beat falls in both halves of a block, where `value` is taken.
    test_with: { every: 0.315 }
}

/// How long the trigger has to be quiet before it can be hit again, so that a low sound's own wave doesn't count.
const QUIET_MS: f32 = 20.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
    /// Which `every` of the song it's in, and what `every` was at the end of the last block.
    count: [f64; V],
    every: Wide<V>,
    /// How much of the gap to the next value at its own pace is still to go. 1 is a steady gap.
    left: [f64; V],
    /// How many samples the trigger has been quiet for.
    quiet: [usize; V],
    /// What it gives, before `depth`, and the line it's on: where to, how far each sample, and for how many more.
    now: [f32; V],
    goal: [f32; V],
    step: [f32; V],
    to_go: [usize; V],
}

/// The length of one gap, where 1 is a steady one. Fully uneven, they're as far apart as clicks from something broken:
/// many short gaps and a few long ones.
fn gap(uneven: f32, random: f32) -> f64 {
    let uneven = uneven / 100.0;
    let long = (-((random + 1.0) / 2.0).max(1e-9).ln()).min(5.0);
    f64::from(1.0 - uneven + uneven * long)
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            new: Which::ALL,
            count: [0.0; V],
            every: Wide::ZERO,
            left: [0.0; V],
            quiet: [0; V],
            now: [0.0; V],
            goal: [0.0; V],
            step: [0.0; V],
            to_go: [0; V],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let every = set.every.end();
        let hold = self.rate.samples(QUIET_MS);
        for i in 0..BLOCK {
            let when = set.when.at(i);
            let heard = io
                .trigger
                .map_or(Wide::ZERO, |trigger| trigger[i].loudest());
            let loud = heard.above(set.threshold.at(i).from_db());
            for v in 0..V {
                let first = i == 0 && (self.new.0[v] || io.jumped);
                // All four ways are counted, whichever is chosen.
                // Half a sample on, so that a beat falls on the nearest sample. While `every` is on its way to another value
                // it passes others, which mustn't each take one.
                let beat = io.age.beat[v] + io.age.each * (i as f64 + 0.5);
                let count = (beat / f64::from(every.0[v])).floor();
                let on_beat = count != self.count[v] && every.0[v] == self.every.0[v];
                self.count[v] = count;

                let mut on_pace = false;
                if first {
                    self.left[v] = gap(set.uneven.at(i).0[v], io.random_for(v));
                } else {
                    self.left[v] -= f64::from(set.pace.at(i).0[v]) / f64::from(self.rate.0);
                    // A hair short of the end is the end, or rounding would make it a sample late.
                    if self.left[v] <= 1e-9 {
                        self.left[v] += gap(set.uneven.at(i).0[v], io.random_for(v));
                        on_pace = true;
                    }
                }

                if first {
                    self.quiet[v] = hold;
                }
                let hit = loud.0[v] && self.quiet[v] >= hold;
                self.quiet[v] = if loud.0[v] {
                    0
                } else {
                    self.quiet[v].saturating_add(1)
                };

                let due = match when {
                    When::Beat => on_beat,
                    When::Pace => on_pace,
                    When::Note => false,
                    When::Hit => hit,
                };
                if first || due {
                    // Asked for even when `random` is 0, so that turning it up doesn't change which numbers come.
                    // On the beat and once a note, the number belongs to the beat or the note, so it's the same wherever
                    // the song is started. The other two count their own time.
                    let number = match when {
                        When::Beat => io.random_at(v, self.count[v] as i64),
                        When::Note => io.random_at(v, 0),
                        When::Pace | When::Hit => io.random_for(v),
                    };
                    let random = number * set.random.at(i).0[v] / 100.0;
                    let goal = (set.value.at(i).0[v] / 100.0 + random).clamp(-1.0, 1.0);
                    self.goal[v] = goal;
                    if first {
                        self.now[v] = goal;
                        self.to_go[v] = 0;
                    } else {
                        let long = self.rate.samples(set.slide.at(i).0[v]).max(1);
                        self.step[v] = (goal - self.now[v]) / long as f32;
                        self.to_go[v] = long;
                    }
                }
                if self.to_go[v] > 0 {
                    self.to_go[v] -= 1;
                    self.now[v] = if self.to_go[v] == 0 {
                        self.goal[v]
                    } else {
                        self.now[v] + self.step[v]
                    };
                }
                io.controls[i].0[v] = self.now[v] * (set.depth.at(i).0[v] / 100.0);
            }
            if i == 0 {
                // From here on, a beat within this block counts for a voice that has only just begun.
                self.every = every;
            }
        }
        self.new = Which::NONE;
    }

    fn clear(&mut self, which: Which<V>) {
        self.new = self.new.or(which);
    }
}

/// The samples at which it starts on its way to another value.
#[cfg(test)]
fn takes(control: &[f32]) -> Vec<usize> {
    let moves = |n: usize| control[n] != control[n - 1];
    (1..control.len())
        .filter(|n| moves(*n) && (*n == 1 || !moves(n - 1)))
        .collect()
}

#[test]
fn on_the_beat_it_takes_what_value_is_on_that_sample() {
    // A slow ramp: with `random` at 0, what it keeps says on which sample it took it.
    let ramp = |t: f64| (t / 4.0 - 0.5) as f32;
    for rate in [48_000.0, 96_000.0] {
        let node = Try::node("random").set("every", 1.0).set("random", 0.0);
        let node = node.bpm(90.0).rate(rate).moves("value", 100.0, ramp);
        let heard = node.play(4.0).control;
        let beat = (rate * 2.0 / 3.0) as usize;
        for n in 1..4 {
            let at = n * beat;
            let was = ramp(((n - 1) * beat) as f64 / rate);
            let want = ramp(at as f64 / rate);
            assert!(
                (heard[at - 1] - was).abs() < 1e-5,
                "it moved before beat {n}"
            );
            assert!(heard[at] != heard[at - 1], "it didn't move on beat {n}");
            assert!((heard[at + beat - 1] - want).abs() < 1e-5, "beat {n}");
        }
    }
}

#[test]
fn a_steady_pace_takes_a_value_every_so_often_to_the_sample() {
    for rate in [48_000.0, 96_000.0] {
        let node = Try::node("random")
            .set("when", When::Pace)
            .set("pace", 10.0);
        let takes = takes(&node.rate(rate).play(2.0).control);
        let every = rate as usize / 10;
        let want: Vec<_> = (1..10).map(|n| n * every).collect();
        assert_eq!(takes, want, "at {rate}");
    }
}

/// An uneven pace of 10 a second for so long.
#[cfg(test)]
fn uneven_for(seconds: f64, rate: f64, low: f64, high: f64) {
    let node = Try::node("random").set("when", When::Pace);
    let node = node.set("pace", 10.0).set("uneven", 100.0);
    let takes = takes(&node.rate(rate).play(seconds * 2.0).control);
    let came = takes.len() as f64 / seconds;
    assert!((low..high).contains(&came), "{came} a second");
    let gaps = takes.windows(2).map(|w| (w[1] - w[0]) as f64 / rate);
    let (shortest, longest) = gaps.fold((f64::MAX, 0.0), |(a, b), gap| (gap.min(a), gap.max(b)));
    assert!(
        shortest < 0.02 && longest > 0.25,
        "from {shortest} to {longest} s"
    );
}

#[test]
fn an_uneven_pace_has_short_and_long_gaps() {
    uneven_for(5.0, 48_000.0, 7.0, 13.0);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn an_uneven_pace_has_short_and_long_gaps_in_full() {
    for rate in [48_000.0, 96_000.0] {
        uneven_for(60.0, rate, 8.0, 12.0);
    }
}

#[test]
fn a_long_sound_is_one_hit_and_two_short_ones_are_two() {
    let node = Try::node("random").set("when", When::Hit);
    // A low tone that begins after a tenth of a second.
    let low = |t: f64| {
        let tone = (t * 60.0 * f64::from(TAU)).cos() as f32;
        if t < 0.1 { 0.0 } else { tone }
    };
    assert_eq!(takes(&node.trigger_wave(low).play(2.0).control).len(), 1);
    let two = |t: f64| {
        let on = (0.1..0.11).contains(&t) || (0.21..0.22).contains(&t);
        if on { 0.5 } else { 0.0 }
    };
    let takes = takes(&node.trigger_wave(two).play(1.0).control);
    assert_eq!(takes, [4_800, 10_080]);
}

#[test]
fn started_from_another_beat_it_gives_those_beats_their_values() {
    let node = Try::node("random").set("every", 1.0);
    let whole = node.play(6.0).control;
    // On a beat, in the middle of one, and in the middle of a block of 32.
    for from in [2.0, 2.37, 2.0 + 16.0 / 24_000.0] {
        let part = node.jump_to(from).play(3.0).control;
        let at = (from * 24_000.0_f64).round() as usize;
        // It slides over its first few samples where a beat begins.
        for n in 5..part.len() {
            if (at + n) % 24_000 >= 5 {
                assert_eq!(part[n], whole[at + n], "from beat {from}, sample {n}");
            }
        }
    }
}

#[test]
fn once_a_note_it_keeps_its_value_and_another_note_has_another() {
    let node = Try::node("random").set("when", When::Note);
    let first = node.play(4.0).control;
    assert!(first.iter().all(|x| *x == first[0]));
    assert!(node.random(1).play(0.1).control[0] != first[0]);
}

/// So many values, one after another.
#[cfg(test)]
fn spread_of(values: usize, off: f32) {
    let node = Try::node("random").set("when", When::Pace);
    let heard = node.set("pace", 50.0).play(values as f64 / 25.0).control;
    // The last sample of each.
    let each: Vec<_> = (0..values).map(|n| heard[n * 960 + 959]).collect();
    let average = each.iter().sum::<f32>() / values as f32;
    assert!(average.abs() < off, "they average {average}");
    assert!(each.iter().any(|x| *x > 0.9) && each.iter().any(|x| *x < -0.9));
    assert!(each.windows(2).all(|w| w[0] != w[1]));
}

#[test]
fn its_values_are_spread_over_the_whole_range() {
    spread_of(150, 0.15);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn its_values_are_spread_over_the_whole_range_in_full() {
    spread_of(1_000, 0.06);
}

#[test]
fn slide_is_how_long_it_takes_to_get_there() {
    let node = Try::node("random").set("when", When::Pace);
    let heard = node.set("slide", 100.0).play(1.8).control;
    // At 2 a second, the second value begins at sample 24,000.
    let (from, to) = (heard[23_999], heard[28_800]);
    assert!(from != to);
    assert_near(heard[26_399], (from + to) / 2.0);
    assert!(heard[28_798] != to);
    assert!(heard[28_799..].iter().all(|x| *x == to));
}

#[test]
fn turning_every_takes_no_more_than_one_before_the_next_beat_due() {
    let node = Try::node("random").set("every", 4.0);
    let takes = takes(&node.then(1.1, "every", 0.5).play(1.75).control);
    let due = 36_000; // beat 1.5
    assert!(takes.iter().filter(|n| **n < due).count() <= 1, "{takes:?}");
    assert!(takes.contains(&due), "{takes:?}");
}

#[test]
fn far_into_the_song_it_still_falls_on_the_beats_own_sample() {
    // Days of music in.
    let node = Try::node("random").set("every", 1.0).jump_to(1_000_000.0);
    assert_eq!(takes(&node.play(3.0).control), [24_000, 48_000]);
}
