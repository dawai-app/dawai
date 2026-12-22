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
    line: Line<V>,
    /// While held: how many samples a slice is, and how many have gone by.
    held: Option<(usize, usize)>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { line: Line::new(rate.samples(LONGEST)), held: None }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            if !set.hold.at(i) {
                self.held = None;
                self.line.push(io.sound[i]);
                continue;
            }
            let slice_now = (set.slice.end().0[0] as f64 / io.song.each).round() as usize;
            let (slice, done) = self.held.unwrap_or((slice_now, 0));
            // The first time round is the sound as it comes. After that, the same slice again and again.
            let round = done / slice;
            if round == 0 {
                self.line.push(io.sound[i]);
            } else {
                let quieter = (1.0 - set.fade.at(i) / 100.0).map(|x| x.powi(round as i32));
                io.sound[i] = self.line.ago(slice - 1 - done % slice) * quieter;
            }
            self.held = Some((slice, done + 1));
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
