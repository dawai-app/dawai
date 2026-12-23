use kit::*;

choices!(Kind: White, Pink, Crackle);

node! {
    id: "noise", name: "Noise",
    about: "Hiss for claps, snares, hats and wind, or the crackle of an old record. For a hit, set level to off and let an Envelope lift it.",
    takes: [],
    gives: Sound,
    settings: {
        kind:  Choice(Kind)           = Kind::White, "White is bright, pink is softer, crackle is scattered clicks.";
        level: Level(-60.0..6.0) fast = -12.0,       "How loud it is.";
    }
}

/// Pink noise is white noise through these, each a gentle step down in turn, between the first pitch of its pair and the
/// second, in Hz. Together they fall 3 dB an octave, within 0.3 dB from 25 Hz to 16 kHz at 48,000 and 96,000 samples a
/// second.
const STEPS: [(f32, f32); 4] = [
    (11.4, 35.4),
    (94.0, 235.6),
    (531.0, 1156.0),
    (3036.0, 10_555.0),
];
/// How loud the lowest of pink is beside what went in, so that pink as a whole is as strong as white. The steps alone come
/// out a little different at each rate, so what it's turned by is worked out from the rate.
const PINK_LOWEST: f32 = 0.3504;
/// How many clicks a second crackle has on each side, on average.
const CLICKS: f32 = 10.0;
/// How quickly a click dies: after this long about a third of it is left.
const CLICK_MS: f32 = 0.08;
/// The smallest a click is, where the largest is 1. Most are small.
const FAINTEST: f32 = 0.1;

pub struct State<const V: usize> {
    /// For each step: how much of what came out stays in it, and how much of what went in.
    steps: [(f32, f32); 4],
    /// What pink is turned by after them.
    pink: f32,
    /// What each step carries to the next sample, for each side.
    carried: [[Wide<V>; 4]; 2],
    /// What's left of the last click, for each side.
    click: [Wide<V>; 2],
    /// What's left of a click one sample on, as a share.
    dies: f32,
    /// How likely a click is to begin at any one sample.
    chance: f32,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let stays = |hz: f32| (-TAU * hz / rate.0).exp();
        // A step turns the lowest of all up by (1 - stays(to)) / (1 - stays(from)), which should be to / from.
        let pink = STEPS.iter().fold(PINK_LOWEST, |so_far, (from, to)| {
            so_far * (to / from) * (1.0 - stays(*from)) / (1.0 - stays(*to))
        });
        State {
            steps: STEPS.map(|(from, to)| (stays(from), stays(to))),
            pink,
            carried: [[Wide::ZERO; 4]; 2],
            click: [Wide::ZERO; 2],
            dies: 1.0 - rate.glide(Wide::<1>::all(CLICK_MS)).0[0],
            chance: CLICKS / rate.0,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            let (kind, level) = (set.kind.at(i), set.level.at(i));
            // Each side asks for its own, so the two are never the same.
            let mut sides = [Wide::ZERO; 2];
            for (side, out) in sides.iter_mut().enumerate() {
                *out = match kind {
                    Kind::White => io.noise(),
                    Kind::Pink => self.pink(side, io.noise()),
                    Kind::Crackle => self.crackle(side, io),
                };
            }
            let [left, right] = sides;
            io.sound[i] = Stereo { left, right } * level;
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for carried in self.carried.iter_mut().flatten() {
            carried.clear(which);
        }
        for click in &mut self.click {
            click.clear(which);
        }
    }
}

impl<const V: usize> State<V> {
    fn pink(&mut self, side: usize, white: Wide<V>) -> Wide<V> {
        let mut x = white;
        for (carried, (before, after)) in self.carried[side].iter_mut().zip(self.steps) {
            let out = x + *carried;
            *carried = out * before - x * after;
            x = out;
        }
        x * self.pink
    }

    fn crackle(&mut self, side: usize, io: &mut Io<V>) -> Wide<V> {
        let draw = io.random();
        let click = &mut self.click[side];
        *click = click.abs().above(1e-6).pick(*click * self.dies, 0.0);
        for v in 0..V {
            if draw.0[v].abs() < self.chance {
                // Which way it goes and how big it is. Squared, so that big ones are rare.
                let big = io.random_for(v);
                click.0[v] = (FAINTEST + (1.0 - FAINTEST) * big * big).copysign(big);
            }
        }
        *click
    }
}

/// How strong a sound is in each of the eight octaves around 63 Hz to 8 kHz: for every Hz of it, so that white noise is
/// the same in all of them. It's measured at eight pitches in each, a tenth of a second at a time.
#[cfg(test)]
fn octaves(sound: &[f32], rate: f64, which: &[i32]) -> Vec<f64> {
    let piece = (rate / 10.0) as usize;
    let at = |hz: f64| {
        let turn = 2.0 * (hz / rate * f64::from(TAU)).cos();
        let strength = |piece: &[f32]| {
            let (mut one, mut two) = (0.0, 0.0);
            for x in piece {
                (one, two) = (f64::from(*x) + turn * one - two, one);
            }
            one * one + two * two - turn * one * two
        };
        let pieces = sound.chunks_exact(piece);
        let many = pieces.len() as f64;
        pieces.map(strength).sum::<f64>() / many / (rate * rate)
    };
    let octave = |octave: &i32| {
        let middle = 62.5 * f64::powi(2.0, *octave);
        (0..8)
            .map(|k| at(middle * f64::powf(2.0, (f64::from(k) - 3.5) / 8.0)))
            .sum()
    };
    which.iter().map(octave).collect()
}

/// Plays white and pink for so many seconds at both rates, and measures these octaves of each, numbered from 63 Hz. From
/// each to the next it falls by 3 dB an octave for pink and not at all for white, within `off` dB. And each is as strong
/// at one rate as at the other, within `apart`.
#[cfg(test)]
fn slopes_for(seconds: f64, which: &[i32], off: f64, apart: f64) {
    let mut all = vec![];
    for rate in [48_000.0, 96_000.0] {
        let noise = Try::node("noise").rate(rate).set("level", 0.0);
        for (kind, falls) in [(Kind::White, 0.0), (Kind::Pink, 3.01)] {
            let heard = noise.set("kind", kind).play(seconds * 2.0);
            for side in [&heard.sound, &heard.right] {
                let each = octaves(side, rate, which);
                let pairs = which.windows(2).zip(each.windows(2));
                let ends = (
                    [which[0], which[which.len() - 1]],
                    [each[0], each[each.len() - 1]],
                );
                for (octave, strength) in pairs.chain([(&ends.0[..], &ends.1[..])]) {
                    let fell = 10.0 * (strength[0] / strength[1]).log10();
                    let want = falls * f64::from(octave[1] - octave[0]);
                    assert!(
                        (fell - want).abs() < off,
                        "{fell} dB, not {want}, from octave {} to {} at {rate}",
                        octave[0],
                        octave[1]
                    );
                }
                all.push(each.iter().sum::<f64>());
            }
        }
    }
    // At each rate: white's two sides, then pink's.
    let (usual, twice) = all.split_at(4);
    for (kind, (usual, twice)) in ["white", "pink"]
        .iter()
        .zip(usual.chunks(2).zip(twice.chunks(2)))
    {
        let by = 10.0 * ((twice[0] + twice[1]) / (usual[0] + usual[1])).log10();
        assert!(by.abs() < apart, "{kind} is {by} dB louder at 96,000");
    }
}

#[test]
fn pink_falls_3_db_an_octave_and_white_is_level() {
    // Three places far apart: 250 Hz, 1 kHz and 4 kHz.
    slopes_for(1.5, &[2, 4, 6], 1.5, 1.0);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn pink_falls_3_db_an_octave_and_white_is_level_in_full() {
    slopes_for(20.0, &[0, 1, 2, 3, 4, 5, 6, 7], 0.8, 0.5);
}

#[test]
fn pink_is_as_loud_as_white() {
    let noise = Try::node("noise").set("level", 0.0);
    let white = noise.play(6.0).loud(0.0, 6.0);
    let pink = noise.set("kind", Kind::Pink).play(6.0).loud(0.0, 6.0);
    assert!((pink / white - 1.0).abs() < 0.15, "{pink} beside {white}");
}

/// Plays crackle for so many seconds at both rates, and counts the clicks. They come by luck, so their number is only
/// near `CLICKS` a second: within `off` of it, which for these lengths is over three times what luck usually does. A
/// count of samples in place of a time would be twice or half as many.
#[cfg(test)]
fn crackle_clicks_for(seconds: f64, off: f64) {
    for rate in [48_000.0, 96_000.0] {
        let crackle = Try::node("noise").rate(rate).set("kind", Kind::Crackle);
        let heard = crackle.set("level", 0.0).play(seconds * 2.0);
        for side in [&heard.sound, &heard.right] {
            // A click is where it gets further from silence: between clicks it only dies away.
            let clicks = side.windows(2).filter(|w| w[1].abs() > w[0].abs()).count();
            let a_second = clicks as f64 / seconds;
            assert!(
                (a_second - f64::from(CLICKS)).abs() < off,
                "{a_second} a second at {rate}"
            );
            let most = side.iter().fold(0f32, |most, x| most.max(x.abs()));
            assert!((0.8..=1.0).contains(&most), "{most}");
        }
    }
}

#[test]
fn crackle_has_as_many_clicks_a_second_at_both_rates() {
    crackle_clicks_for(4.0, 4.9);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn crackle_has_as_many_clicks_a_second_at_both_rates_in_full() {
    crackle_clicks_for(60.0, 1.5);
}

#[test]
fn the_two_sides_are_their_own_and_every_render_is_the_same() {
    for kind in [Kind::White, Kind::Pink, Kind::Crackle] {
        let noise = Try::node("noise").set("kind", kind);
        let heard = noise.play(2.0);
        let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let alike = sum(&heard.sound, &heard.right)
            / (sum(&heard.sound, &heard.sound) * sum(&heard.right, &heard.right)).sqrt();
        assert!(alike.abs() < 0.1, "the sides are {alike} alike");
        let again = noise.play(2.0);
        assert!(again.sound == heard.sound && again.right == heard.right);
        assert!(noise.random(1).play(2.0).sound != heard.sound);
    }
}

/// The shared rule about a used voice only ever plays white, which remembers nothing.
#[test]
fn a_used_voice_forgets_pink_and_crackle() {
    for kind in [Kind::Pink, Kind::Crackle] {
        let note = Try::node("noise").set("kind", kind).note(60.0, 1.0);
        let new = note.play(1.0).sound;
        // The note before is cut off just after its first click, which falls where this one's does: a click lasts longer
        // than the rest of its block, so there's some left. A beat is 24,000 samples.
        let first = new.iter().position(|x| x.abs() > 0.01).unwrap();
        let used = note.reused((first + 1) as f64 / 24_000.0).play(1.0).sound;
        assert!(used == new, "it remembers the note before");
    }
}
