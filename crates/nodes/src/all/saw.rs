use kit::*;

node! {
    id: "saw", name: "Saw",
    about: "A bright, buzzing tone at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
    }
}

pub struct State<const V: usize> {
    saw: Saw<V>,
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            saw: Saw::new(rate),
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Each note begins somewhere else in the cycle, so that several at once don't add up to one hard edge. Outside a
        // Notes box it carries on through a new note, because starting again would click.
        self.saw.begin(self.new, io.note.luck);
        self.new = Which::NONE;
        for i in 0..BLOCK {
            let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
            io.sound[i] = Stereo::both(self.saw.next(hz) * set.level.at(i));
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.new = self.new.or(which);
    }
}

#[test]
fn plays_the_note_and_tune_moves_it() {
    let hz = |saw: Try| saw.play(2.0).hz(0.0, 2.0);
    let saw = Try::node("saw");
    assert_near(hz(saw.note(69.0, 4.0)) / 440.0, 1.0);
    assert_near(hz(saw.note(69.0, 4.0).set("tune", 12.0)) / 880.0, 1.0);
    assert_near(hz(saw.note(45.0, 4.0).set("tune", 7.0)) / 164.81, 1.0);
    assert_near(hz(saw.note(69.0, 4.0).rate(96_000.0)) / 440.0, 1.0);
}

#[test]
fn a_sound_can_move_its_pitch_within_each_cycle() {
    // Up an octave for half of each thousandth of a second, and down one for the rest. On average that's 1.25 times.
    let sway = |t: f64| if t * 1000.0 % 1.0 < 0.5 { 1.0 } else { -1.0 };
    let saw = Try::node("saw").note(57.0, 4.0).moves("tune", 12.0, sway);
    assert_near(saw.play(2.0).hz(0.0, 2.0) / 275.0, 1.0);
}

#[test]
fn begins_where_its_luck_says() {
    // `Try` gives it 0.5: halfway up, so near 0. At the start of its cycle it would be near an end.
    let heard = Try::node("saw").note(33.0, 4.0).play(0.1).sound;
    assert!(heard[1..4].iter().all(|x| x.abs() < 0.01));
}
