use kit::*;

node! {
    id: "saw", name: "Saw",
    about: "A bright, buzzing tone at the pitch of the note. With several copies it's thick and wide.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
        copies as "Voices": Count(1.0..7.0) = 1.0, "How many saws play at once, slightly apart, for a thicker sound. It's also called unison, or a supersaw. Together they're about as loud as one.";
        detune: Semitones(0.0..1.0)   = 0.2,   "How far apart the copies are in pitch: the outermost are this far below and above the note. It needs 2 copies or more.";
        spread as "Detune spread": Percent(0.0..100.0) = 70.0, "How far the copies go to the left and right. At 0 % they're all in the middle. It needs 2 copies or more. With just 2, the further apart they go, the less they wobble against each other.";
    }
    // With one copy `detune` and `spread` do nothing.
    test_with: { copies: 3.0 }
}

/// The most copies there are.
const MOST: usize = 7;

pub struct State<const V: usize> {
    rate: SampleRate,
    saws: [Saw<V>; MOST],
    /// What each copy's pitch is multiplied by. One that's on its way out keeps what it had.
    ratio: [Wide<V>; MOST],
    /// How loud each copy is now, left and right.
    gain: [[Wide<V>; 2]; MOST],
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
    /// Every voice has one copy, all the way up, and nothing left of any other. Then none of the rest has to be worked out.
    plain: bool,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            saws: [(); MOST].map(|_| Saw::new(rate)),
            ratio: [Wide::ONE; MOST],
            gain: [[Wide::ZERO; 2]; MOST],
            new: Which::ALL,
            plain: false,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let copies = set.copies.end();
        // One saw, as cheap as it is by itself: every song has some, and most have only the one copy.
        if self.plain && copies.0.iter().all(|n| *n < 2.0) {
            if self.new.any() {
                self.saws[0].begin(self.new, io.note.luck);
                self.new = Which::NONE;
            }
            for i in 0..BLOCK {
                let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
                io.sound[i] = Stereo::both(self.saws[0].next(hz) * set.level.at(i));
            }
            return;
        }

        // How the copies lie, worked out for each voice, which may have its own number of them.
        let detune = set.detune.end();
        let spread = set.spread.end() * 0.01;
        let mut semitones = [Wide::<V>::ZERO; MOST];
        let mut target = [[Wide::<V>::ZERO; 2]; MOST];
        let mut plays = [Which::<V>::NONE; MOST];
        for v in 0..V {
            let n = (copies.0[v] as usize).clamp(1, MOST);
            for k in 0..n {
                let place = if n == 1 {
                    0.0
                } else {
                    (2 * k) as f32 / (n - 1) as f32 - 1.0
                };
                // The inner ones are closer together. Evenly spaced, they'd all beat at one speed, like a machine.
                semitones[k].0[v] = place * (0.4 + 0.6 * place.abs()) * detune.0[v];
                // Every other pair changes sides, so the high ones aren't all on the right.
                let turned = !k.min(n - 1 - k).is_multiple_of(2);
                let side = place * spread.0[v] * if turned { -1.0 } else { 1.0 };
                target[k][0].0[v] = ((1.0 - side) / n as f32).sqrt();
                target[k][1].0[v] = ((1.0 + side) / n as f32).sqrt();
                plays[k].0[v] = true;
            }
        }

        // Each note begins somewhere else in the cycle, so that several at once don't add up to one hard edge. Outside a
        // Notes box it carries on through a new note, because starting again would click.
        let new = self.new;
        self.new = Which::NONE;
        let step = BLOCK as f32 / self.rate.samples(5.0) as f32;
        let from = self.gain;
        let mut runs = [false; MOST];
        for k in 0..MOST {
            let ratio = (semitones[k] / 12.0).pow2();
            self.ratio[k] = plays[k].pick(ratio, self.ratio[k]);
            for side in 0..2 {
                // A new voice is as loud as it should be at once. After that it goes there over 5 ms.
                let now = new.pick(target[k][side], self.gain[k][side]);
                let left = target[k][side] - now;
                let far = left.abs().above(step);
                self.gain[k][side] = far.pick(now + left.max(-step).min(step), target[k][side]);
            }
            let was = from[k][0] + from[k][1];
            let is = self.gain[k][0] + self.gain[k][1];
            runs[k] = (was + is).above(0.0).any();
            // One that comes in begins again, so it doesn't matter whether other voices ran it meanwhile.
            let comes_in = was.below(1e-9).and(is.above(0.0));
            let begins = new.or(comes_in);
            if begins.any() {
                let mut turn = io.note.luck;
                if k > 0 {
                    for v in 0..V {
                        turn.0[v] = io.random_at(v, k as i64) * 0.5 + 0.5;
                    }
                }
                self.saws[k].begin(begins, turn);
            }
        }

        for i in 0..BLOCK {
            let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
            let gone = (i + 1) as f32 / BLOCK as f32;
            let mut sound = Stereo::SILENCE;
            for k in (0..MOST).filter(|k| runs[*k]) {
                let x = self.saws[k].next(hz * self.ratio[k]);
                // A new voice didn't come from anywhere.
                let [left, right] = [0, 1].map(|side| {
                    let was = new.pick(self.gain[k][side], from[k][side]);
                    was + (self.gain[k][side] - was) * gone
                });
                sound.left += x * left;
                sound.right += x * right;
            }
            io.sound[i] = sound * set.level.at(i);
        }
        self.plain = (0..MOST).all(|k| {
            let want = if k == 0 { 1.0 } else { 0.0 };
            self.gain[k]
                .iter()
                .all(|side| side.0.iter().all(|x| *x == want))
        });
    }

    fn clear(&mut self, which: Which<V>) {
        self.new = self.new.or(which);
    }
}

#[test]
fn plays_the_note_and_tune_moves_it() {
    let hz = |saw: Try| saw.play(2.0).hz(0.0, 2.0);
    let saw = Try::node("saw").set("copies", 1.0);
    assert_near(hz(saw.note(69.0, 4.0)) / 440.0, 1.0);
    assert_near(hz(saw.note(69.0, 4.0).set("tune", 12.0)) / 880.0, 1.0);
    assert_near(hz(saw.note(45.0, 4.0).set("tune", 7.0)) / 164.81, 1.0);
    assert_near(hz(saw.note(69.0, 4.0).rate(96_000.0)) / 440.0, 1.0);
}

#[test]
fn a_sound_can_move_its_pitch_within_each_cycle() {
    // Up an octave for half of each thousandth of a second, and down one for the rest. On average that's 1.25 times.
    let sway = |t: f64| if t * 1000.0 % 1.0 < 0.5 { 1.0 } else { -1.0 };
    let saw = Try::node("saw")
        .set("copies", 1.0)
        .note(57.0, 4.0)
        .moves("tune", 12.0, sway);
    assert_near(saw.play(2.0).hz(0.0, 2.0) / 275.0, 1.0);
}

#[test]
fn begins_where_its_luck_says() {
    // `Try` gives it 0.5: halfway up, so near 0. At the start of its cycle it would be near an end.
    let saw = Try::node("saw").set("copies", 1.0);
    let heard = saw.note(33.0, 4.0).play(0.1).sound;
    assert!(heard[1..4].iter().all(|x| x.abs() < 0.01));
}

/// Every song with a saw in it relies on this.
#[test]
fn one_copy_is_the_saw_as_it_was() {
    let one = Try::node("saw").set("copies", 1.0).set("detune", 1.0);
    let one = one.set("spread", 100.0).set("level", 0.0);
    let heard = one.note(69.0, 4.0).play(1.0);
    let mut by_itself = Saw::<1>::new(SampleRate(48_000.0));
    by_itself.begin(Which::ALL, 0.5);
    for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
        let x = by_itself.next(Wide::all(440.0)).0[0];
        assert_eq!((*left, *right), (x, x), "sample {i}");
    }
}

#[test]
fn two_copies_are_apart_in_pitch_and_from_left_to_right() {
    let two = Try::node("saw").set("copies", 2.0).set("detune", 0.5);
    let two = two.set("spread", 100.0);
    let heard = two.note(69.0, 8.0).play(4.0);
    let left = heard.hz(0.0, 4.0);
    assert!((left - 427.5).abs() < 1.0, "{left} on the left");
    // How often the right side rises through 0, over the same two seconds.
    let rises = heard.right.windows(2);
    let rises = rises.filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    let right = rises as f32 / 2.0;
    assert!((right - 452.9).abs() < 1.0, "{right} on the right");
}

#[test]
fn seven_copies_are_about_as_loud_as_one() {
    let note = Try::node("saw").note(57.0, 8.0);
    let [one, seven] = [1.0, 7.0].map(|copies| note.set("copies", copies).play(8.0));
    for (one, seven) in [(&one.sound, &seven.sound), (&one.right, &seven.right)] {
        let power = |sound: &[f32]| sound.iter().map(|x| x * x).sum::<f32>();
        let db = 10.0 * (power(seven) / power(one)).log10();
        assert!(db.abs() < 1.5, "{db} dB");
    }
}

#[test]
fn turning_copies_in_a_note_does_not_click() {
    let one = Try::node("saw").set("copies", 1.0).set("detune", 0.0);
    let one = one.set("spread", 0.0).set("level", 0.0).note(57.0, 8.0);
    let plain = one.play(4.0).sound;
    let heard = one.then(1.0, "copies", 2.0).then(2.0, "copies", 1.0);
    let heard = heard.play(4.0).sound;
    let off: Vec<f32> = heard.iter().zip(&plain).map(|(a, b)| a - b).collect();
    // The second copy comes in over 5 ms, so what it changes starts from nothing.
    let from = off.iter().position(|x| *x != 0.0).expect("no second copy");
    assert!((23_900..24_100).contains(&from), "from {from}");
    let first = off[from..from + 10].iter();
    assert!(first.fold(0.0f32, |most, x| most.max(x.abs())) < 0.1);
    // 10 ms after it's gone, it's the one saw again, sample for sample.
    assert!(
        off[48_480..].iter().all(|x| *x == 0.0),
        "it isn't the one saw"
    );
}
