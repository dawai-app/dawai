use kit::*;

node! {
    id: "delay", name: "Delay",
    about: "Gives the sound a moment later, for flangers, combs, tape wobble and tuned ringing. Only the later sound comes out: to hear both, let the plain sound go past it on a second cable.",
    takes: [sound],
    gives: Sound,
    late_on_purpose: true,
    settings: {
        // Its lowest stays 1 ms in every later version. What comes round by cables comes a block late and belongs 32 samples
        // back, and reading that takes 6 more: 38, where 1 ms is 44 at the lowest rate.
        time:     Ms(1.0..500.0) fast  = 3.82226, "How much later the sound comes.";
        follow:   Switch               = false,   "In a Notes box, the time follows the note: it's for C4, and halves with each octave up. At 3.82226 ms what rings is in tune with the note. It never gets longer than 500 ms.";
        feedback: Percent(-120.0..120.0) = 50.0,  "How much goes round again. At 100 % sounds in tune with it keep adding up, and over 100 % it howls. Below 0 % it's hollow, and an octave lower.";
        tone:     Hz(200.0..20000.0)   = 20000.0, "Takes the highs off each time it goes round. At the top it does nothing.";
    }
}

const LONGEST_MS: f32 = 500.0;
/// The nearest, in samples. `finely` reads 6 back at the nearest, and it's read before the newest goes in.
const NEAREST: f32 = 7.0;
/// How far the distance moves in one sample. So the pitch bends down an octave or up a fifth at most, and never clicks.
const MOVES: f32 = 0.5;
/// What's below this many Hz is taken off each time round. Without it a loop could stick at one value, which is silence.
const LOW_CUT: f32 = 5.0;
/// Going round, it's a hair quieter each time, so that at 100 % nothing swells by itself.
const ROUND: f32 = 0.9999;
/// Over the last of `tone`'s range its filter is faded out.
const TOP: f32 = 20_000.0;
const FADES_FROM: f32 = 16_000.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    line: Line<V>,
    /// How many samples back it reads. 0 for a voice that's new.
    distance: Wide<V>,
    /// How far each filter has followed what goes round, for either side.
    lows: [Wide<V>; 2],
    toned: [Wide<V>; 2],
    /// The same for what comes round by cables.
    came: [Wide<V>; 2],
    /// At the end of the last block: how much of the way `toned` goes in a sample, and what keeps `follow` in tune.
    share: Wide<V>,
    shift: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            line: Line::new(rate.samples(LONGEST_MS)),
            distance: Wide::ZERO,
            lows: [Wide::ZERO; 2],
            toned: [Wide::ZERO; 2],
            came: [Wide::ZERO; 2],
            share: Wide::ZERO,
            shift: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let new = self.distance.below(1.0);
        let cut = share(self.rate, Wide::all(LOW_CUT));
        let ms = self.rate.0 / 1000.0;
        let longest = LONGEST_MS * ms;

        // What comes round by cables is cut and bent as `feedback` is, and then put where it would have been in time.
        let mut nearest = NEAREST;
        if let Some(came) = io.came {
            nearest = came.nearest;
            for (j, x) in came.sound[..came.count].iter().enumerate() {
                let x = x.each(|side, x| {
                    let x = number(x);
                    let low = self.came[side] + (x - self.came[side]) * cut;
                    self.came[side] = unless_tiny(low, 1e-20);
                    unless_tiny(limit(x - low), 1e-9)
                });
                self.line.add(came.back - 1 - j, x);
            }
        }
        // Once nothing comes round any more, what the low cut took dies away instead of stopping.
        let mut dies = [[Wide::ZERO; 2]; BLOCK];
        if io.came.is_none() && self.came.iter().any(|low| low.0.iter().any(|x| *x != 0.0)) {
            for took in &mut dies {
                for (took, low) in took.iter_mut().zip(&mut self.came) {
                    *low = unless_tiny(*low - *low * cut, 1e-9);
                    *took = *low;
                }
            }
        }

        // Every note has a velocity, and outside a Notes box there's none: `follow` changes nothing there.
        // If this node ever took notes, it would hear them outside a box too, and old songs would change.
        let plays = io.note.velocity.above(0.0);
        let pitch = io.note.pitch;
        // How far back it should read, before it's put in tune.
        let wanted = |i: usize| {
            let samples = set.time.at(i) * ms;
            let times = if set.follow.at(i) {
                plays.pick(((60.0 - pitch.at(i)) / 12.0).pow2(), 1.0)
            } else {
                Wide::ONE
            };
            (samples * times).max(NEAREST).min(longest)
        };

        // The filter's own slow maths is done once a block, and slides from there to here.
        let tone = set.tone.end();
        let shut = ((TOP - tone) / (TOP - FADES_FROM)).max(0.0).min(1.0);
        // Exactly 1 at the top, where nothing is taken.
        let to_share = 1.0 - (1.0 - share(self.rate, tone)) * shut;
        let to_shift = if set.follow.end() {
            let hollow = set.feedback.end().below(0.0);
            plays.pick(
                in_tune(self.rate, wanted(BLOCK - 1), hollow, to_share, cut),
                0.0,
            )
        } else {
            Wide::ZERO
        };
        let from_share = new.pick(to_share, self.share);
        let from_shift = new.pick(to_shift, self.shift);
        (self.share, self.shift) = (to_share, to_shift);

        for i in 0..BLOCK {
            let gone = (i + 1) as f32 / BLOCK as f32;
            let share = from_share + (to_share - from_share) * gone;
            let shift = from_shift + (to_shift - from_shift) * gone;

            let to = (wanted(i) + shift).max(nearest).min(longest);
            let now = self.distance.below(1.0).pick(to, self.distance);
            let left = to - now;
            // Once it's that near it's exactly there, or a whole number of samples would never be whole.
            let near = left.abs().below(MOVES);
            self.distance = near.pick(to, now + left.max(-MOVES).min(MOVES));

            // The newest in the line is still the sample before this one.
            let late = self.line.finely(self.distance - 1.0);
            let feedback = set.feedback.at(i) * (ROUND / 100.0);
            let round = late.each(|side, x| {
                let x = number(x);
                let low = self.lows[side] + (x - self.lows[side]) * cut;
                self.lows[side] = unless_tiny(low, 1e-20);
                let toned = (x - low) * share + self.toned[side] * (1.0 - share);
                self.toned[side] = unless_tiny(toned, 1e-20);
                unless_tiny(limit(toned * feedback), 1e-9)
            });
            self.line
                .push((io.sound[i] + round).each(|side, x| number(x) - dies[i][side]));
            io.sound[i] = late;
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.line.clear(which);
        self.distance.clear(which);
        for side in self
            .lows
            .iter_mut()
            .chain(&mut self.toned)
            .chain(&mut self.came)
        {
            side.clear(which);
        }
    }
}

/// How much of the way a filter at this many Hz goes in one sample.
fn share<const V: usize>(rate: SampleRate, hz: Wide<V>) -> Wide<V> {
    rate.glide((1000.0 / TAU) / hz)
}

/// What isn't a number, or is endless, is 0. Otherwise it would go round for good.
fn number<const V: usize>(x: Wide<V>) -> Wide<V> {
    x.map(|x| if x.is_finite() { x } else { 0.0 })
}

/// Exactly 0 once it's this small. Fading for ever would take a processor many times as long.
fn unless_tiny<const V: usize>(x: Wide<V>, tiny: f32) -> Wide<V> {
    x.abs().below(tiny).pick(0.0, x)
}

/// Up to 4 (+12 dB) it's as it was. Above that it bends, and never gets past 8 (+18 dB), however long it howls.
fn limit<const V: usize>(x: Wide<V>) -> Wide<V> {
    let size = x.abs().max(4.0);
    size.above(4.0).pick(x / size * (8.0 - 16.0 / size), x)
}

/// How many samples to add to the distance, so that what rings is in tune. The filters move what goes round a little in time:
/// `tone` makes it later, and the low cut earlier. By how much depends on the pitch that rings, and that comes from the
/// distance, not from the note.
fn in_tune<const V: usize>(
    rate: SampleRate,
    distance: Wide<V>,
    hollow: Which<V>,
    tone: Wide<V>,
    cut: Wide<V>,
) -> Wide<V> {
    // How much of a circle it turns in one sample. Below 0 % it's an octave lower. Below 20 Hz nobody hears a pitch.
    let turn = (hollow.pick(0.5, 1.0) * TAU / distance).max(20.0 * TAU / rate.0);
    let (sin, cos) = (turn.sin(), turn.map(f32::cos));
    let lag = |kept: Wide<V>| (kept * sin / (1.0 - kept * cos)).map(f32::atan);
    ((PI - turn) / 2.0 - lag(1.0 - cut) - lag(1.0 - tone)) / turn
}

/// Samples in a second, where a test says nothing else.
#[cfg(test)]
const RATE: f64 = 48_000.0;

/// One sample of full level, this many samples in.
#[cfg(test)]
fn click(at: usize, rate: f64) -> impl Fn(f64) -> f32 + Send + Sync + 'static {
    move |t| ((t * rate).round() == at as f64) as u8 as f32
}

/// Something like noise, from -1 to 1, and the same every time.
#[cfg(test)]
fn hiss(t: f64) -> f32 {
    let x = (t * RATE).round() as u32;
    let x = (x ^ (x >> 7)).wrapping_mul(0x9E37_79B9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// What comes out in this many seconds. One voice, because eight take longer and the shared rules try those.
#[cfg(test)]
fn hear(delay: &Try, seconds: f64) -> Vec<f32> {
    delay.alone().play(seconds * 2.0).sound
}

#[cfg(test)]
fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| x.abs().max(most))
}

/// Where the loudest sample is.
#[cfg(test)]
fn peak(sound: &[f32]) -> usize {
    let most = loudest(sound);
    sound.iter().position(|x| x.abs() == most).unwrap()
}

#[test]
fn a_click_comes_out_at_its_time_and_goes_round_half_as_loud() {
    for rate in [48_000.0, 96_000.0] {
        let delay = Try::node("delay").rate(rate).set("time", 10.0);
        let sound = hear(&delay.wave(click(100, rate)), 0.1);
        let time = (rate / 100.0) as usize;
        let mut level = 1.0;
        for (i, x) in sound.iter().enumerate() {
            if i > 100 && (i - 100).is_multiple_of(time) {
                // The low cut takes a little each time round, and leaves a trace after each.
                let off = x / level - 1.0;
                assert!(off.abs() < 0.01, "{x} at {i}, not {level}");
                level = x / 2.0;
            } else {
                assert!(x.abs() < 1e-3, "{x} at {i}");
            }
        }
        assert!(level < 0.01, "it only went round until {level}");
    }
}

#[test]
fn without_feedback_what_came_in_goes_out_exactly() {
    for loud in [1.0, 1e3, 1e-5] {
        let delay = Try::node("delay").set("feedback", 0.0).set("time", 10.0);
        let sound = hear(&delay.wave(move |t| hiss(t) * loud), 0.1);
        assert!(sound[..480].iter().all(|x| *x == 0.0));
        for (i, x) in sound.iter().enumerate().skip(480) {
            let came = hiss((i - 480) as f64 / RATE) * loud;
            assert_eq!(*x, came, "at {i}, {loud} times full level");
        }
    }
}

/// How far what rings is from this key, in hundredths of a semitone, up to 20 either way. It's where a sine and a cosine
/// find the most of it, over one second.
#[cfg(test)]
fn out_of_tune(delay: &Try, plays: f32, rings: f64) -> i32 {
    let sound = hear(&delay.note(plays, 8.0).wave(click(0, RATE)), 1.0);
    let found = |cents: i32| {
        let hz = 440.0 * ((rings - 69.0 + cents as f64 / 100.0) / 12.0).exp2();
        let (s, c) = (hz / RATE * 360.0).to_radians().sin_cos();
        // It turns by as much at each sample.
        let (mut x, mut y) = (1.0, 0.0);
        let (mut across, mut up) = (0.0, 0.0);
        for sample in &sound {
            across += *sample as f64 * x;
            up += *sample as f64 * y;
            (x, y) = (x * c - y * s, x * s + y * c);
        }
        across * across + up * up
    };
    (-20..=20)
        .max_by(|a, b| found(*a).total_cmp(&found(*b)))
        .unwrap()
}

#[test]
fn with_follow_on_what_rings_is_in_tune_with_the_note() {
    let delay = Try::node("delay").set("follow", true);
    let string = delay.set("feedback", 99.9).set("tone", 8_000.0);
    let near = |delay: &Try, plays: f32, rings: f64, what: &str| {
        let cents = out_of_tune(delay, plays, rings);
        assert!(cents.abs() <= 2, "key {plays} is {cents} out, {what}");
    };
    // A1 to A5, C7 and C8.
    for key in [33.0, 45.0, 57.0, 69.0, 81.0, 96.0, 108.0] {
        near(&string, key, key as f64, "as it starts");
    }
    for key in [45.0, 69.0] {
        let lower = key as f64 - 12.0;
        near(&string.set("tone", 1_000.0), key, key as f64, "dull");
        near(&string.set("time", 7.64452), key, lower, "twice as long");
        near(&string.set("feedback", -99.9), key, lower, "hollow");
    }
}

#[test]
fn follow_changes_nothing_outside_a_notes_box() {
    let delay = Try::node("delay").wave(hiss).set("feedback", 90.0);
    assert!(hear(&delay, 0.2) == hear(&delay.set("follow", true), 0.2));
}

#[test]
fn turning_its_time_never_clicks() {
    let tone = |t: f64| (t * 100.0 * TAU as f64).sin() as f32;
    let delay = Try::node("delay").set("feedback", 0.0).wave(tone);
    let there_and_back = delay
        .set("time", 10.0)
        .then(0.2, "time", 500.0)
        .then(2.8, "time", 10.0);
    // Its middle, on the scale it's moved along. From there a wave takes it to both ends.
    let shaken = delay
        .set("time", 22.36)
        .moves("time", 22.36, |t| (t * 3.0 * TAU as f64).sin() as f32);
    let own = 100.0 * TAU / RATE as f32;
    for (what, delay) in [("set", there_and_back), ("moved", shaken)] {
        let sound = hear(&delay, 2.6);
        let steps = sound.windows(2).map(|two| (two[1] - two[0]).abs());
        let most = steps.fold(0.0, f32::max) / own;
        assert!(most < 1.6, "{what}, a step is {most} times the tone's own");
        // It does move: read more quickly, the tone's steps are larger.
        assert!(most > 1.3, "{what}, the largest step is {most}");
        if what == "set" {
            // At the end it's 10 ms again.
            let heard = &sound[120_000..];
            for (i, x) in heard.iter().enumerate() {
                let came = tone((120_000 + i - 480) as f64 / RATE);
                assert!((x - came).abs() < 1e-6, "{x}, not {came}");
            }
        }
    }
}

/// Feedback at 120 for so many seconds, noise going in for the first. Then it's turned down, and once it's quiet a click
/// comes, which has to sound as it does in a new one.
#[cfg(test)]
fn howls_and_comes_back(time: f32, howls: usize, quiet_after: usize) {
    let clicks = (howls + quiet_after) * RATE as usize;
    let delay = Try::node("delay").set("time", time);
    let howl = delay
        .set("feedback", 120.0)
        .then(howls as f64 * 2.0, "feedback", 50.0)
        .wave(move |t| {
            let noise = if t < 1.0 { hiss(t) } else { 0.0 };
            noise + click(clicks, RATE)(t)
        });
    let sound = hear(&howl, (howls + quiet_after + 1) as f64);
    let second = RATE as usize;
    for (n, part) in sound[..howls * second].chunks(second).enumerate() {
        let most = loudest(part);
        assert!(most < 9.0, "{time} ms: {most} in second {n}");
        assert!(n == 0 || most > 0.5, "{time} ms: {most} in second {n}");
    }
    let left = loudest(&sound[clicks - second / 2..clicks]);
    assert!(left < 1e-3, "{time} ms: {left} is left of the howl");
    let new = hear(&delay.wave(click(0, RATE)), 1.0);
    for (i, (a, b)) in sound[clicks..].iter().zip(&new).enumerate() {
        assert!((a - b).abs() < 1e-3, "{time} ms: {a}, not {b}, at {i}");
    }
}

#[test]
fn it_howls_within_limits_and_comes_back() {
    howls_and_comes_back(1.0, 3, 1);
    howls_and_comes_back(20.0, 3, 1);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn it_howls_within_limits_and_comes_back_in_full() {
    howls_and_comes_back(1.0, 10, 5);
    howls_and_comes_back(20.0, 10, 5);
    howls_and_comes_back(500.0, 10, 30);
}

#[test]
fn it_never_sticks_at_one_value() {
    let delay = Try::node("delay")
        .set("feedback", 120.0)
        .then(4.0, "feedback", 90.0)
        .wave(|t| if t < 1.0 { 1.0 } else { 0.0 });
    let sound = hear(&delay, 4.5);
    let second = RATE as usize;
    // While it howls it goes as far down as up, so it can be heard.
    let howl = &sound[second * 3 / 2..second * 2];
    let middle = howl.iter().sum::<f32>() / howl.len() as f32;
    let most = loudest(howl);
    assert!(middle.abs() < 0.1 * most, "it's {most}, around {middle}");
    let left = loudest(&sound[4 * second..]);
    assert!(left < 1e-3, "it stays at {left}");
}

#[test]
fn its_time_stops_at_500_ms_and_at_7_samples() {
    let delay = Try::node("delay").set("follow", true).wave(click(50, RATE));
    // C1 would be at 4 seconds, and G9 at one sample.
    let longest = hear(&delay.set("time", 500.0).note(24.0, 8.0), 0.9);
    assert_eq!(peak(&longest), 50 + 24_000);
    let shortest = hear(&delay.set("time", 1.0).note(127.0, 8.0), 0.1);
    assert_eq!(peak(&shortest), 50 + 7);
}

/// Going by the 10 Hz that really ring, it would be about 107 ms.
#[test]
fn it_is_put_in_tune_for_20_hz_at_the_lowest() {
    let delay = Try::node("delay").set("follow", true).set("time", 200.0);
    let sound = hear(&delay.note(72.0, 8.0).wave(click(0, RATE)), 0.18);
    let ms = peak(&sound) as f32 / 48.0;
    assert!((ms - 102.0).abs() < 0.5, "it comes after {ms} ms");
}

#[test]
fn a_note_begins_empty_and_at_its_own_distance() {
    let string = Try::node("delay").set("follow", true).set("feedback", 99.0);
    let string = string.set("tone", 6_000.0).note(64.0, 8.0).wave(hiss);
    let (new, used) = (hear(&string, 0.3), hear(&string.reused(1.0), 0.3));
    assert!(new.iter().any(|x| *x != 0.0));
    assert!(new == used, "it remembers the note before");
}

/// Even something endless, which another node could send, is gone once it has come out.
#[test]
fn what_is_not_a_number_does_not_go_round() {
    let wave = |bad: f32| {
        move |t: f64| {
            let at = (t * RATE).round();
            if at == 40.0 {
                bad
            } else {
                click(9_600, RATE)(t)
            }
        }
    };
    let delay = Try::node("delay");
    let new = hear(&delay.wave(wave(0.0)), 0.4);
    for bad in [f32::NAN, f32::INFINITY] {
        assert!(hear(&delay.wave(wave(bad)), 0.4) == new);
    }
}
