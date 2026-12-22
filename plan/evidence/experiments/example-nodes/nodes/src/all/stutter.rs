use kit::*;

node! {
    id: "stutter", name: "Stutter",
    about: "While it's held, repeats the last slice of sound in time with the song.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {
        hold:  Switch = false, "Repeat while this is on. Draw it on the timeline to make a fill.";
        slice: Beats(0.03125..4.0) = 0.25, "How long each repeat is.";
        fade:  Percent(0.0..100.0) = 0.0, "How much quieter each repeat gets.";
    }
    test_with: { hold: true }
}

/// Four beats at 20 bpm, the slowest tempo there is.
const LONGEST: f32 = 12_000.0;

pub struct State<const V: usize> {
    longest: usize,
    /// Everything since the fill started, up to the longest slice.
    line: Line<V>,
    /// While held: how many samples have gone by since the fill started.
    held: Option<usize>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let longest = rate.samples(LONGEST);
        State { longest, line: Line::new(longest), held: None }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let slice = ((set.slice.end().0[0] as f64 / io.song.each).round() as usize).clamp(1, self.longest);
        for i in 0..BLOCK {
            if !set.hold.at(i) {
                self.held = None;
                continue;
            }
            let done = self.held.unwrap_or(0);
            // It goes on listening underneath, so `slice` can grow or shrink and still repeat what was caught.
            if done < self.longest {
                self.line.push(io.sound[i]);
            }
            let newest = done.min(self.longest - 1);
            let quieter = (1.0 - set.fade.at(i) / 100.0).map(|x| x.powi((done / slice) as i32));
            io.sound[i] = self.line.ago(newest - done % slice) * quieter;
            self.held = Some(done + 1);
        }
    }
}

#[test]
fn repeats_exactly_from_where_the_fill_starts() {
    // A sound that never repeats by itself. The fill starts in the middle of a block.
    let s = Try::node("stutter").set("hold", 0.0).then(1.001, "hold", 1.0).wave(|t| t as f32);
    let heard = s.play(3.0).sound;
    let (from, slice) = (24_024, 6_000); // beat 1.001, and a quarter of a beat, at 120 bpm
    // Right up to the end of the first slice, the sound is as it came.
    assert_eq!(heard[from + slice - 1], (from + slice - 1) as f32 / 48000.0);
    for i in from..from + slice {
        assert_eq!(heard[i], heard[i + slice]);
        assert_eq!(heard[i], heard[i + 2 * slice]);
    }
}

#[test]
fn a_new_slice_keeps_the_caught_sound() {
    let s = Try::node("stutter").set("hold", 0.0).then(1.0, "hold", 1.0).wave(|t| t as f32);
    let heard = s.then(1.5, "slice", 0.5).then(3.0, "slice", 0.125).play(4.0).sound;
    let from = 24_000;
    for i in 0..3_000 {
        assert_eq!(heard[from + 24_000 + 9_000 + i], (from + 9_000 + i) as f32 / 48000.0); // the longer slice's end
        assert_eq!(heard[from + 48_000 + 3_000 + i], (from + i) as f32 / 48000.0); // the short one: from the start
    }
}
