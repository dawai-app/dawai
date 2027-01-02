use kit::*;

node! {
    id: "stutter", name: "Stutter",
    about: "While it's held, repeats the last slice of sound in time with the song, like a glitch.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {
        hold:  Switch = false, "While this is on, the last slice of sound repeats. A beat or two of it makes a fill.";
        slice: Beats(0.03125..4.0) = 0.25, "How long each repeat is.";
        fade:  Percent(0.0..100.0) = 0.0, "How much quieter each repeat gets.";
    }
    test_with: { hold: true }
}

/// The longest slice at the slowest tempo there is: four beats at 20 a minute.
const LONGEST_MS: f32 = 12_000.0;
/// How long it takes to smooth over a place where the sound jumps.
const SMOOTH_MS: f32 = 3.0;

/// One fill, from when `hold` goes on.
struct Fill {
    /// How many samples ago it began, and how far into the slice it's playing.
    done: usize,
    place: usize,
    /// The beat this repeat began on, and how many beats it lasts.
    began: f64,
    slice: f64,
    /// Half a sample after the last beat it played, so that a repeat begins on whichever sample is nearest.
    played: f64,
    repeats: i32,
}

/// What's left after so many repeats, when each leaves this much of the one before. It's `powi`, but it stops at 0 once
/// nothing can be heard (-370 dB): some processors take many times as long for the tiny numbers that `powi` would go on with.
fn after(mut repeats: i32, mut each: f32) -> f32 {
    let mut left = 1.0;
    while repeats > 0 {
        // `left` is never less than `each` here, so neither of the two products below gets too small.
        if each < 2e-19 {
            return 0.0;
        }
        if repeats % 2 == 1 {
            left *= each;
        }
        each *= each;
        repeats /= 2;
    }
    left
}

pub struct State<const V: usize> {
    longest: usize,
    /// Everything since the fill began, up to the longest slice.
    line: Line<V>,
    fill: Option<Fill>,
    /// What `slice` was at the end of the last block.
    slice: f32,
    /// What came out last. Where the sound jumps, how far it jumped, and how much of that is left, from 1 to 0.
    last: Stereo<V>,
    jump: Stereo<V>,
    left: f32,
    smooth: f32,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let longest = rate.samples(LONGEST_MS);
        State {
            longest,
            line: Line::new(longest),
            fill: None,
            slice: 0.0,
            last: Stereo::SILENCE,
            jump: Stereo::SILENCE,
            left: 0.0,
            smooth: 1.0 / rate.samples(SMOOTH_MS) as f32,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let slice = set.slice.end().0[0];
        // On its way to a new value it passes others, which mustn't start a repeat of their own.
        let settled = slice == self.slice;
        self.slice = slice;
        // When the song jumps, what it caught belongs to another place. The sound jumps too, from the repeat to what comes in.
        let dropped = io.jumped && self.fill.take().is_some();
        for i in 0..BLOCK {
            let mut jumps = dropped && i == 0;
            if set.hold.at(i) {
                let beat = io.song.beat[0] + io.song.each * i as f64;
                let near = beat + io.song.each / 2.0;
                let fill = self.fill.get_or_insert(Fill {
                    done: 0,
                    place: 0,
                    began: beat,
                    slice: slice as f64,
                    played: near,
                    repeats: 0,
                });
                if settled {
                    fill.slice = slice as f64;
                }
                // By the beat, and not by counting samples, so it stays in time when the tempo changes. A new `slice` is
                // counted from where this repeat began, so what's playing goes on until the next one is due.
                let slices = |beat: f64| ((beat - fill.began) / fill.slice).floor();
                let gone = slices(near);
                if gone > slices(fill.played) && gone >= 1.0 {
                    fill.began += gone * fill.slice;
                    fill.slice = slice as f64;
                    fill.place = 0;
                    fill.repeats += 1;
                    jumps = true;
                }
                fill.played = near;
                // It never has more than this. Only a song that stands still gets here.
                if fill.place >= self.longest {
                    fill.place = 0;
                    jumps = true;
                }
                // It goes on listening underneath, so a longer slice has something to play.
                if fill.done < self.longest {
                    self.line.push(io.sound[i]);
                }
                let newest = fill.done.min(self.longest - 1);
                let quieter = 1.0 - set.fade.at(i) / 100.0;
                let quieter = quieter.map(|x| after(fill.repeats, x));
                io.sound[i] = self.line.ago(newest.saturating_sub(fill.place)) * quieter;
                fill.done += 1;
                fill.place += 1;
            } else if self.fill.take().is_some() {
                jumps = true;
            }
            // What follows a jump is played as it is, so a drum there keeps its attack. Only the step itself is taken away
            // over a few ms, or it would click.
            if jumps {
                self.jump = self.last + io.sound[i] * -1.0;
                self.left = 1.0;
            }
            if self.left > 0.0 {
                io.sound[i] = io.sound[i] + self.jump * (self.left * self.left);
                self.left -= self.smooth;
            }
            self.last = io.sound[i];
        }
    }
}

/// A sound that never repeats by itself: how many seconds have gone by.
#[cfg(test)]
fn seconds() -> Try {
    Try::node("stutter").set("hold", false).wave(|t| t as f32)
}

/// How long after a jump it may still differ, in samples.
#[cfg(test)]
const SMOOTHED: usize = 145;

#[test]
fn repeats_exactly_from_where_the_fill_starts() {
    // It starts in the middle of a block.
    let heard = seconds().then(1.001, "hold", true).play(3.0).sound;
    let (from, slice) = (24_024, 6_000); // beat 1.001, and a quarter of a beat
    let came = |i: usize| (i as f64 / 48_000.0) as f32;
    // Up to the end of the first slice the sound is as it came.
    assert!((0..from + slice).all(|i| heard[i] == came(i)));
    for i in from + SMOOTHED..from + slice {
        assert_eq!(heard[i + slice], came(i));
        assert_eq!(heard[i + 3 * slice], came(i));
    }
}

#[test]
fn a_new_slice_begins_when_it_is_due_and_keeps_the_caught_sound() {
    let fill = seconds().then(1.0, "hold", true).set("slice", 0.5);
    let heard = fill.then(2.7, "slice", 0.125).play(4.0).sound;
    let caught = |i: usize| ((24_000 + i) as f64 / 48_000.0) as f32;
    // From beat 2.5 it plays half a beat's slice. The change comes at 2.7, and the next eighth is at 2.75.
    let at = |beat: f64| (beat * 24_000.0) as usize;
    assert!((SMOOTHED..at(0.25)).all(|i| heard[at(2.5) + i] == caught(i)));
    for n in 0..8 {
        let from = at(2.75) + n * 3_000;
        assert!(
            (SMOOTHED..3_000).all(|i| heard[from + i] == caught(i)),
            "repeat {n}"
        );
    }
}

#[test]
fn a_new_slice_counts_only_once_it_gets_there() {
    // From 4 beats it slides down to half a beat, past lengths that would end the slice at an odd moment.
    let fill = seconds().then(1.0, "hold", true).set("slice", 4.0);
    let at = |beat: f64| (beat * 24_000.0) as usize;
    let came = |i: usize| (i as f64 / 48_000.0) as f32;
    for from in [1.1, 1.3, 1.5, 1.7] {
        // It gets there at beat 3.9.
        let slides = move |t: f64| -((t * 2.0 - from) / (3.9 - from)).clamp(0.0, 1.0) as f32;
        let heard = fill.moves("slice", 8.0, slides).play(5.0).sound;
        let first = (0..at(3.9)).find(|i| heard[*i] != came(*i));
        assert_eq!(first, None, "sliding from beat {from}");
        for beat in [4.0, 4.5] {
            let mut slice = SMOOTHED..at(0.5);
            assert!(slice.all(|i| heard[at(beat) + i] == came(at(1.0) + i)));
        }
    }
}

#[test]
fn catches_the_longest_slice_at_the_slowest_tempo() {
    let fill = seconds().set("hold", true).set("slice", 4.0).bpm(20.0);
    let heard = fill.play(8.0).sound;
    let slice = 12 * 48_000;
    assert!((SMOOTHED..slice).all(|i| heard[slice + i] == (i as f64 / 48_000.0) as f32));
}

#[test]
fn never_clicks_where_it_jumps() {
    // A low tone that's caught, repeated, repeated faster and let go wherever that falls.
    let tone = |t: f64| (t * 97.0 * TAU as f64).sin() as f32;
    let fill = Try::node("stutter").set("hold", false).wave(tone);
    let fill = fill.then(1.0, "hold", true).then(2.3, "slice", 0.17);
    let heard = fill.then(3.1, "hold", false).play(4.0).sound;
    let fastest = heard
        .windows(2)
        .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    // The tone alone gets to 0.0127, and a step of its whole height smoothed over 3 ms adds 0.028.
    assert!(fastest < 0.042, "it jumps by {fastest}");
}

#[test]
fn letting_go_brings_the_sound_back_at_once() {
    let heard = seconds()
        .then(1.0, "hold", true)
        .then(1.9, "hold", false)
        .play(3.0)
        .sound;
    for i in 45_600 + SMOOTHED..heard.len() {
        assert_eq!(heard[i], (i as f64 / 48_000.0) as f32);
    }
}

#[test]
fn fade_makes_each_repeat_quieter() {
    let heard = Try::node("stutter")
        .set("fade", 50.0)
        .sound(0.8)
        .play(2.0)
        .sound;
    for repeat in 0..8 {
        let ratio = heard[repeat * 6_000 + 3_000] / 0.8;
        assert_near(ratio * 2f32.powi(repeat as i32), 1.0);
    }
}

#[test]
fn what_is_left_is_the_power_until_nobody_can_hear_it() {
    for each in [0.0, 0.01, 0.4, 0.9, 0.999, 1.0f32] {
        for repeats in 0..3_000 {
            let (left, power) = (after(repeats, each), each.powi(repeats));
            assert!(
                left == power || left == 0.0 && power < 1e-18,
                "{each} after {repeats}: {left}, not {power}"
            );
            assert!(left == 0.0 || left.is_normal());
        }
    }
}

#[test]
fn each_side_repeats_what_came_on_it() {
    let sides = |t: f64| [t as f32, -2.0 * t as f32];
    let heard = Try::node("stutter").stereo(sides).play(1.0);
    let caught = |i: usize| {
        (
            (i as f64 / 48_000.0) as f32,
            (-2.0 * i as f64 / 48_000.0) as f32,
        )
    };
    for i in SMOOTHED..6_000 {
        let [left, right] = [&heard.sound, &heard.right].map(|side| side[6_000 + i]);
        assert_eq!((left, right), caught(i));
    }
}
