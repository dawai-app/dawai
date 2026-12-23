use kit::*;

/// How long it takes to fade, so that it doesn't click.
const FADE_MS: f32 = 5.0;

node! {
    id: "mute", name: "Mute",
    about: "Silences the sound.",
    takes: [sound],
    gives: Sound,
    settings: {
        mute: Switch = false, "Whether it's silent.";
    }
}

pub struct State<const V: usize> {
    /// How far a fade goes in one sample.
    each: f32,
    /// What the sound is multiplied by now, from 0 to 1.
    open: Wide<V>,
    /// Voices that haven't played yet. They begin open or shut, with no fade.
    new: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            each: 1.0 / rate.samples(FADE_MS) as f32,
            open: Wide::ONE,
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let begins = if set.mute.at(0) { 0.0 } else { 1.0 };
        self.open = self.new.pick(begins, self.open);
        self.new = Which::NONE;
        for i in 0..BLOCK {
            let by = if set.mute.at(i) {
                -self.each
            } else {
                self.each
            };
            self.open = (self.open + by).max(0.0).min(1.0);
            io.sound[i] = io.sound[i] * self.open;
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.new = self.new.or(which);
    }
}

/// A low, loud tone, so a click has nothing to hide behind. It's at its loudest at beat 1.01, on sample 24,240.
#[cfg(test)]
fn tone(t: f64) -> f32 {
    ((t * 50.0).fract() as f32 * TAU).sin()
}

/// The furthest the sound jumps from one sample to the next. The tone by itself never goes further than 0.0066.
#[cfg(test)]
fn jump(sound: &[f32]) -> f32 {
    sound
        .windows(2)
        .fold(0.0, |most, w| most.max((w[1] - w[0]).abs()))
}

#[test]
fn fades_to_real_silence_and_back_without_a_click() {
    let track = Try::node("mute").wave(tone);
    let open = track.play(4.0).sound;
    let heard = track
        .then(1.01, "mute", true)
        .then(2.01, "mute", false)
        .play(4.0)
        .sound;
    assert_eq!(heard[..24_240], open[..24_240]); // untouched until the exact sample
    assert!(heard[24_240] != open[24_240]);
    assert!(heard[24_481..48_240].iter().all(|x| *x == 0.0)); // 5 ms later
    assert!(heard[48_240] != 0.0);
    assert_eq!(heard[48_481..], open[48_481..]);
    // A cut would jump by 1, and a fade over one block by 0.03.
    assert!(jump(&heard) < 0.012, "it jumped by {}", jump(&heard));
}

#[test]
fn turning_back_halfway_through_a_fade_does_not_click() {
    let track = Try::node("mute").wave(tone);
    let open = track.play(2.0).sound;
    let heard = track
        .then(1.01, "mute", true)
        .then(1.0142, "mute", false) // 2.1 ms later
        .play(2.0)
        .sound;
    assert!((24_240..24_400).all(|i| heard[i] > open[i] * 0.55)); // it never gets to silence
    assert!(jump(&heard) < 0.012, "it jumped by {}", jump(&heard));
}

#[test]
fn muted_from_the_start_is_silent_from_the_first_sample() {
    let muted = Try::node("mute").sound(1.0).set("mute", true);
    for from_the_start in [muted.alone(), muted.note(57.0, 1.0).reused(1.0)] {
        assert!(from_the_start.play(1.0).sound.iter().all(|x| *x == 0.0));
    }
}

#[test]
fn a_new_note_does_not_fade_in_from_the_last_one() {
    // Its voice was muted partway through the note before, and this one begins with the sound on.
    let note = Try::node("mute").sound(1.0).note(57.0, 1.0);
    let heard = note.then(0.5, "mute", true).reused(1.0).play(0.4);
    assert!(heard.sound.iter().all(|x| *x == 1.0));
}
