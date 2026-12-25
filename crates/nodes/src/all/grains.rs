use kit::*;

node! {
    id: "grains", name: "Grains",
    about: "Plays tiny overlapping pieces of a recording, around one place in it. That's granular synthesis.",
    takes: [notes],
    gives: Sound,
    settings: {
        sample:  Sample = (), "The recording.";
        place:   Percent(0.0..100.0) = 20.0, "Where in the recording the pieces come from.";
        scatter: Percent(0.0..100.0) = 10.0, "How far from there they may be, to either side.";
        size:    Ms(5.0..500.0) = 80.0, "How long each piece is.";
        level:   Level(-60.0..6.0) = -6.0, "How loud it is.";
        density: Count(2.0..8.0) = 2.0, "How many pieces sound at once. More is thicker.";
        width:   Percent(0.0..100.0) = 0.0, "How far left and right the pieces may be.";
    }
    shows: {
        came_from: Percent(0.0..100.0), "Where in the recording the newest piece came from.";
    }
}

/// The most pieces at once.
const MOST: usize = 8;
/// How long the old pieces take to make way for the new ones when `density` changes.
const CHANGE_MS: f32 = 20.0;

/// One piece of the recording.
#[derive(Clone, Copy)]
struct Piece {
    /// How far through it is, from 0 to 1.
    through: f32,
    /// Where in the recording it is now, in the recording's own samples. Nothing until it has been chosen.
    at: Option<f64>,
    /// How much of the left and of the right is heard, by where this piece was put.
    side: [f32; 2],
}

/// The pieces one voice plays at a time, evenly spaced. None until the first sample of a note.
#[derive(Clone, Copy)]
struct Cloud {
    pieces: [Piece; MOST],
    many: usize,
    /// What the pieces together are multiplied by, so that any number of them is as strong as two.
    share: f32,
}

const NONE: Cloud = Cloud {
    pieces: [Piece {
        through: 0.0,
        at: None,
        side: [1.0; 2],
    }; MOST],
    many: 0,
    share: 0.0,
};

/// What one voice's pieces are played with at one sample.
struct With<'a> {
    audio: &'a Audio,
    reader: &'a Reader,
    v: usize,
    speed: f32,
    place: f32,
    scatter: f32,
    width: f32,
}

impl Cloud {
    /// `many` pieces, evenly spaced from where the first one is. The others begin partway through, and choose where they
    /// come from at once.
    fn spaced(first: Piece, many: usize) -> Cloud {
        let mut cloud = NONE;
        (cloud.many, cloud.share) = (many, (2.0 / many as f32).sqrt());
        cloud.pieces[0] = first;
        for k in 1..many {
            cloud.pieces[k].through = (first.through + k as f32 / many as f32).fract();
        }
        cloud
    }

    /// Plays one sample, and moves every piece on by `each`, or faster if one has to hurry.
    fn play<const V: usize>(
        &mut self,
        with: &With,
        io: &mut Io<V>,
        mut each: f32,
        newest: &mut f32,
    ) -> [f32; 2] {
        let &With {
            audio, v, speed, ..
        } = with;
        let long = audio.sound.len().max(1) as f64;
        let mut sum = [0.0; 2];
        let pieces = &mut self.pieces[..self.many];
        for piece in pieces.iter_mut() {
            if piece.through >= 1.0 {
                piece.through = piece.through.fract();
                piece.at = None;
            }
            let at = *piece.at.get_or_insert_with(|| {
                // This voice's own random numbers, so other notes never change these.
                let near = with.place + io.random_for(v) * with.scatter;
                // Only drawn when it's used: every number drawn moves the ones after it.
                let aside = if with.width > 0.0 {
                    io.random_for(v) * with.width / 100.0
                } else {
                    0.0
                };
                // Only the far side is turned down, as `level` does it, so no side is ever louder than in the middle.
                let far = (aside.abs() * TAU / 4.0).cos();
                piece.side = if aside > 0.0 {
                    [far, 1.0]
                } else if aside < 0.0 {
                    [1.0, far]
                } else {
                    [1.0; 2]
                };
                // All of it inside the recording, or it would end in silence.
                let last = (long - (speed / each) as f64).max(0.0);
                let at = (long * near as f64 / 100.0).clamp(0.0, last);
                *newest = (at / long * 100.0) as f32;
                at
            });
            // Up for the first half and down for the second. The squares of two that are half a piece apart always add up
            // to 1, because two different sounds are together as strong as the sum of their squares.
            let up = 1.0 - (piece.through * 2.0 - 1.0).abs();
            let loud = up * (3.0 - 2.0 * up).sqrt();
            let [left, right] = with.reader.read(audio, at, speed);
            sum = [
                sum[0] + left * loud * piece.side[0],
                sum[1] + right * loud * piece.side[1],
            ];
            piece.at = Some(at + speed as f64);
            // One that's longer than the recording doesn't fit before the end, nor may this one once `size` or the pitch
            // goes up. Then they all hurry.
            let left = (long - at).max(1.0) as f32;
            each = each.max(speed * (1.0 - piece.through) / left);
        }
        for piece in pieces {
            piece.through += each;
        }
        [sum[0] * self.share, sum[1] * self.share]
    }
}

/// `density` pieces at a time for each voice, evenly spaced. Some fade in while others fade out, and together they stay
/// as strong.
pub struct State<const V: usize> {
    rate: SampleRate,
    reader: Reader,
    now: [Cloud; V],
    /// What played before `density` changed, and how much of it is still heard, from 1 to 0.
    was: [Cloud; V],
    left: [f32; V],
    newest: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            reader: Reader::new(),
            now: [NONE; V],
            was: [NONE; V],
            left: [0.0; V],
            newest: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let Some(audio) = set.sample else { return };
        let step = 1.0 / self.rate.samples(CHANGE_MS) as f32;
        for i in 0..BLOCK {
            let up = io.note.pitch.at(i) - audio.root;
            let speed = (up / 12.0).pow2() * (audio.rate / self.rate.0);
            let each = 1000.0 / (set.size.at(i) * self.rate.0);
            let (place, scatter, level) = (set.place.at(i), set.scatter.at(i), set.level.at(i));
            let (density, width) = (set.density.at(i), set.width.at(i));
            for v in 0..V {
                let with = With {
                    audio,
                    reader: &self.reader,
                    v,
                    speed: speed.0[v],
                    place: place.0[v],
                    scatter: scatter.0[v],
                    width: width.0[v],
                };
                let many = (density.0[v] as usize).clamp(2, MOST);
                // A change during a change waits for it to end.
                if many != self.now[v].many && self.left[v] == 0.0 {
                    if self.now[v].many == 0 {
                        // As a note begins: the first is at its loudest, so the note is there at once.
                        let mut first = NONE.pieces[0];
                        first.through = 0.5;
                        self.now[v] = Cloud::spaced(first, many);
                    } else {
                        self.was[v] = self.now[v];
                        self.now[v] = Cloud::spaced(self.was[v].pieces[0], many);
                        self.left[v] = 1.0;
                    }
                }
                let newest = &mut self.newest.0[v];
                let mut sum = self.now[v].play(&with, io, each.0[v], newest);
                if self.left[v] > 0.0 {
                    let old = self.was[v].play(&with, io, each.0[v], newest);
                    let left = self.left[v];
                    sum = [
                        sum[0] + (old[0] - sum[0]) * left,
                        sum[1] + (old[1] - sum[1]) * left,
                    ];
                    self.left[v] = (left - step).max(0.0);
                }
                io.sound[i].left.0[v] = sum[0] * level.0[v];
                io.sound[i].right.0[v] = sum[1] * level.0[v];
            }
        }
        io.show(Shows::came_from, self.newest);
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            (self.now[v], self.left[v]) = (NONE, 0.0);
        }
        self.newest.clear(which);
    }
}

#[test]
fn is_silent_without_a_recording_and_plays_with_one() {
    let grains = Try::node("grains");
    assert!(grains.play(2.0).loud(0.0, 2.0) > 0.1);
    let without = grains.no_sample("sample").play(2.0);
    assert!(without.sound.iter().all(|x| *x == 0.0));
}

/// A recording where each sample on the left says how far in it is, and the right is always 1.
#[cfg(test)]
fn ramp() -> Audio {
    Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000).map(|i| [i as f32 / 48_000.0, 1.0]).collect(),
    }
}

/// How far into the ramp it is at every moment: between its two pieces, nearer to the louder one.
#[cfg(test)]
fn places(heard: &Heard) -> Vec<f32> {
    let both = heard.sound.iter().zip(&heard.right);
    both.map(|(left, right)| left / right).collect()
}

#[test]
fn comes_from_its_place_right_from_the_start() {
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let grains = grains.set("size", 5.0);
    // 5 ms is half a percent.
    for place in [0.0, 25.0, 90.0] {
        let heard = grains.set("place", place).set("scatter", 0.0).play(1.0);
        assert!(
            places(&heard)
                .iter()
                .all(|x| (x - place / 100.0).abs() < 0.006),
            "at {place} %"
        );
    }
    let heard = places(&grains.set("place", 50.0).set("scatter", 20.0).play(8.0));
    let [low, high] = [f32::min, f32::max].map(|f| heard.iter().copied().fold(0.5, f));
    assert!(
        (0.29..0.35).contains(&low) && (0.65..0.71).contains(&high),
        "{low} to {high}"
    );
    // And everywhere in between: a fifth of the way at a time, at the moments when one piece is alone.
    let mut fifths = [0; 5];
    for place in heard.iter().step_by(120) {
        fifths[((place - 0.3) / 0.08).clamp(0.0, 4.0) as usize] += 1;
    }
    assert!(fifths.iter().all(|n| *n > 200), "{fifths:?} of 1,600");
}

#[test]
fn plays_at_the_pitch_of_the_note() {
    // Each sample on the left goes on by as much as the speed, also between two samples of the recording. This one is a C4,
    // and it plays up to where the first piece ends.
    let mut other = ramp();
    other.root = 60.0;
    let slow = Try::node("grains").recording(other).set("scatter", 0.0);
    let slow = slow.set("size", 500.0).note(43.7, 4.0).play(0.5);
    let places = places(&slow);
    // By now the second piece is alone, from the same place, a quarter of a second in.
    let went = (places[11_999] - places[0]) * 48_000.0 / 11_999.0;
    assert_near(went, 2f32.powf((43.7 - 60.0) / 12.0));
    let uneven = places.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
    let uneven = uneven.fold(0.0, f32::max) * 48_000.0;
    assert!(
        uneven < 0.1,
        "a step differs from the one before by {uneven} samples"
    );
    // One long piece after another from the same place, so between two places it's one tone.
    let grains = Try::node("grains").set("scatter", 0.0).set("size", 500.0);
    for (key, hz) in [(57.0, 220.0), (69.0, 440.0)] {
        assert_near(grains.note(key, 4.0).play(0.4).hz(0.0, 0.4) / hz, 1.0);
    }
}

#[test]
fn what_is_too_high_to_play_is_taken_out() {
    // An octave up, 15,000 Hz would be 30,000, and would come back as a wrong note.
    let high = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000)
            .map(|i| [(i as f32 * 0.3125 * TAU).sin(); 2])
            .collect(),
    };
    let grains = Try::node("grains").recording(high).set("level", 0.0);
    let loud = |key| grains.note(key, 4.0).play(1.0).loud(0.0, 1.0);
    assert!(loud(57.0) > 0.4, "{}", loud(57.0));
    assert!(loud(69.0) < 0.05, "{}", loud(69.0));
}

#[test]
fn never_runs_off_the_recording() {
    // The same all through, and something else on the right.
    let steady = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: vec![[0.5, -0.25]; 48_000].into(),
    };
    let short = Audio {
        sound: steady.sound[..4_800].into(),
        ..steady.clone()
    };
    let grains = Try::node("grains").recording(steady).set("level", 0.0);
    // Pieces that become longer, by their size or by a glide, and a recording that's shorter than a piece.
    let end = grains.set("place", 100.0);
    let grows = end.set("size", 5.0).then(1.0, "size", 500.0);
    let short = end.recording(short).set("size", 500.0);
    for grains in [
        grows.set("scatter", 0.0),
        end.set("size", 300.0).glides_from(33.0),
        short.note(57.0, 4.0),
        short.note(81.0, 4.0),
    ] {
        // The first few samples still reach back to the silence before the recording.
        let heard = &grains.play(4.0).sound[12..];
        let least = heard.iter().copied().fold(1.0, f32::min);
        assert!(least > 0.45, "{least}");
        let step = |w: &[f32]| (w[1] - w[0]).abs();
        assert!(heard.windows(2).map(step).fold(0.0, f32::max) < 0.05);
    }
    for (place, scatter) in [(0.0, 50.0), (100.0, 0.0), (100.0, 50.0)] {
        let grains = grains.set("place", place).set("scatter", scatter);
        for key in [57.0, 64.0] {
            let heard = grains.note(key, 4.0).play(4.0);
            for (left, right) in heard.sound.iter().zip(&heard.right) {
                // Two that are the same add up to more, by the root of 2 at most. At the very ends of a recording it's a
                // little out, because beyond them there's silence.
                assert!(
                    (0.45..0.76).contains(left) && (left + 2.0 * right).abs() < 1e-3,
                    "at {place} %, scattered by {scatter}: {left} and {right}"
                );
            }
        }
    }
}

#[test]
fn size_is_how_long_each_piece_is() {
    // The right of this recording is always 1, so it says how much there is of the two pieces together.
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let heard = grains.set("size", 100.0).play(4.0).right;
    // A piece is 4,800 samples, and another is alone at its loudest every 2,400. Halfway between they're equally loud.
    for n in 1..19 {
        assert_near(heard[n * 2_400], 1.0);
        assert_near(heard[n * 2_400 + 1_200], 2f32.sqrt());
    }
}

#[test]
fn is_as_strong_between_two_pieces_as_in_one() {
    // Noise, so two pieces are never alike.
    let noise = |i: u32| kit::engine::mix(5, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
    let noise = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..96_000).map(|i| [noise(i); 2]).collect(),
    };
    let grains = Try::node("grains").recording(noise).set("scatter", 30.0);
    let heard = grains.set("place", 50.0).note(57.0, 40.0).play(40.0).sound;
    // A piece is 3,840 samples, and another is at its loudest every 1,920.
    let mut strong = [0f32; 8];
    for half in heard.chunks_exact(1_920) {
        for (strong, part) in strong.iter_mut().zip(half.chunks_exact(240)) {
            *strong += part.iter().map(|x| x * x).sum::<f32>();
        }
    }
    let [least, most] = [f32::min, f32::max].map(|f| strong.into_iter().reduce(f).unwrap());
    assert!(most / least < 1.12, "{strong:?}"); // half a dB; it was 3 when the shares themselves added up to 1
}

/// Left and right, different all the way through.
#[cfg(test)]
fn hiss() -> Audio {
    let noise = |i: u32| kit::engine::mix(5, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
    Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..96_000).map(|i| [noise(i); 2]).collect(),
    }
}

/// The mean of the squares.
#[cfg(test)]
fn strength(sound: &[f32]) -> f32 {
    sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32
}

/// Taken from the node as it was before it had `density` and `width`, so songs made then sound the same.
#[test]
fn two_pieces_in_the_middle_are_what_they_always_were() {
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let grains = grains
        .set("place", 50.0)
        .set("scatter", 40.0)
        .set("size", 30.0);
    let heard = grains.note(64.0, 8.0).play(4.0);
    let at = [0, 700, 5_000, 23_456, 61_111, 95_999];
    let left = at.map(|i| heard.sound[i]);
    let right = at.map(|i| heard.right[i]);
    for (now, was) in left.into_iter().chain(right).zip(WAS) {
        assert!((now - was).abs() < 1e-5, "{left:?} {right:?}");
    }
}

#[cfg(test)]
const WAS: [f32; 12] = [
    0.25871807,
    0.035192564,
    0.18565875,
    0.16270031,
    0.13914394,
    0.42487848,
    1.0000001,
    1.0465066,
    1.0898545,
    1.4044979,
    1.1828481,
    1.3697531,
];

#[test]
fn density_is_how_many_pieces_sound() {
    // From a recording that's always the same, every piece adds its whole window. So the more there are, the higher it
    // is on average, by the root of how many once each has its share. And it repeats as each next one comes.
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let heard = |n: f32| grains.set("size", 100.0).set("density", n).play(4.0).right;
    let mean = |sound: &[f32]| sound[..48_000].iter().sum::<f32>() / 48_000.0;
    let two = mean(&heard(2.0));
    for n in 3..=8 {
        let sound = heard(n as f32);
        assert_near(mean(&sound) / two, (n as f32 / 2.0).sqrt());
        let apart = 4_800.0 / n as f32;
        // Where that's a whole number of samples.
        if apart.fract() == 0.0 {
            let apart = apart as usize;
            let same = (0..20_000).all(|i| (sound[i] - sound[i + apart]).abs() < 0.01);
            assert!(same, "{n} pieces");
        }
    }
}

#[test]
fn is_about_as_loud_at_any_density() {
    let grains = Try::node("grains").recording(hiss()).set("level", 0.0);
    let grains = grains.set("scatter", 30.0).set("place", 50.0);
    let strong = |n: f32| strength(&grains.set("density", n).note(57.0, 40.0).play(40.0).sound);
    let two = strong(2.0);
    for n in 3..=8 {
        let than_two = strong(n as f32) / two;
        assert!((0.9..1.1).contains(&than_two), "{n}: {than_two}"); // under half a dB
    }
}

#[test]
fn changing_the_density_does_not_click() {
    // A steady recording, so any step is the node's own.
    let steady = Audio {
        sound: vec![[0.5; 2]; 48_000].into(),
        ..ramp()
    };
    let grains = Try::node("grains").recording(steady).set("level", 0.0);
    let grains = grains.set("size", 100.0);
    // Twice within 20 ms, too.
    let changed = grains
        .then(1.01, "density", 7.0)
        .then(1.02, "density", 3.0)
        .then(2.3, "density", 8.0)
        .then(3.0, "density", 2.0);
    let heard = changed.play(4.0).sound;
    let step = heard[12..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.01, "{step}");
    // And it did change.
    assert!(heard[60_000] > heard[20_000] * 1.3);
}

#[test]
fn width_puts_the_pieces_left_and_right() {
    let grains = Try::node("grains").recording(hiss()).set("level", 0.0);
    let apart = |width: f32| {
        let heard = grains.set("width", width).play(16.0);
        let apart = heard.sound.iter().zip(&heard.right).map(|(l, r)| l - r);
        strength(&apart.collect::<Vec<_>>()) / strength(&heard.sound)
    };
    assert_eq!(apart(0.0), 0.0);
    let (some, all) = (apart(30.0), apart(100.0));
    assert!(some > 0.001 && all > some * 10.0, "{some} {all}");
    // Neither side is ever louder than with the piece in the middle.
    let middle = grains.play(16.0);
    let above = grains.recording(ramp()).set("scatter", 0.0);
    let wide = above.set("width", 100.0).play(16.0);
    let straight = above.play(16.0);
    assert!(middle.sound == middle.right);
    for (side, one) in [
        (&wide.sound, &straight.sound),
        (&wide.right, &straight.right),
    ] {
        assert!(side.iter().zip(one).all(|(w, s)| w.abs() <= s.abs() + 1e-6));
    }
}

#[test]
fn says_where_the_newest_piece_came_from() {
    let grains = Try::node("grains").set("scatter", 0.0);
    assert_near(grains.set("place", 37.0).play(1.0).shown[0], 37.0);
}
