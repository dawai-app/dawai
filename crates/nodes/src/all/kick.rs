use kit::*;

node! {
    id: "kick", name: "Kick",
    about: "A drum made from one falling tone: kicks, toms and rims. In its Notes box, set until to The end, or a short note cuts it off.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Hz(20.0..2000.0) fast   = 50.0,  "The pitch it falls to.";
        punch: Semitones(0.0..60.0)    = 30.0,  "How far above that it starts. Further falls harder.";
        tail:  Ms(10.0..4000.0)        = 500.0, "How long it rings, its release. 2 to 3 s is a long, subby kick. Then give it a Notes box of its own with play at Mono, so hits don't pile up.";
        level: Level(-60.0..6.0) fast  = -6.0,  "How loud it is.";
    }
}

/// How long the fall takes to get about two thirds of the way down. After three times as long it has all but arrived.
const FALL_MS: f32 = 15.0;
/// The highest it starts, however `tune` and `punch` are set, so that it never turns into a wrong note.
const HIGHEST: f32 = 18_000.0;
/// How quickly what was left of the last hit goes, when a new one cuts it off. Only outside a Notes box, where one voice
/// plays every hit.
const CUT_MS: f32 = 1.0;
/// `done` for a voice that has had no note yet.
const NEVER: f64 = 2.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// What's left of the fall one sample on, as a share of what was left.
    falls: f32,
    /// The same for what was left of the last hit.
    cuts: f32,
    /// How far through its cycle the tone is.
    turn: Wide<V>,
    /// How much of the fall is still to come: 1 as it's hit.
    fall: Wide<V>,
    /// How far through its tail it is: 1 when it has ended. It's counted on by each sample's share of the tail, so
    /// turning `tail` while it rings changes how fast it goes from here, and never how loud it is now.
    done: [f64; V],
    /// The tone as it last went out, before `level`.
    last: Wide<V>,
    /// What was left of the last hit when this one came. It dies away instead of stopping dead, which would click.
    left: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            falls: 1.0 - rate.glide(Wide::<1>::all(FALL_MS)).0[0],
            cuts: 1.0 - rate.glide(Wide::<1>::all(CUT_MS)).0[0],
            turn: Wide::ZERO,
            fall: Wide::ZERO,
            done: [NEVER; V],
            last: Wide::ZERO,
            left: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Every hit begins the same: the tone at 0, at the top of its fall, unless the song comes into the middle of a note.
        // Then it's as far down its fall and as far through its tail as if it had played from the start. The note's pitch, length and
        // strength aren't looked at, so a kick is the same on every row of a kit.
        self.turn.clear(io.started);
        self.left = io.started.pick(self.last, self.left);
        for v in 0..V {
            if io.started.0[v] {
                let since_ms = io.note.since[v] * 1000.0;
                self.done[v] = (since_ms / f64::from(set.tail.at(0).0[v])).min(1.0);
                self.fall.0[v] = (-since_ms / f64::from(FALL_MS)).exp() as f32;
            }
        }
        let a_second = f64::from(self.rate.0);
        for i in 0..BLOCK {
            let (tune, tail) = (set.tune.at(i), set.tail.at(i));
            let above = set.punch.at(i) * self.fall;
            let hz = (tune * (above / 12.0).pow2()).min(HIGHEST);
            // It dies away quickly at first and then ever more gently, and gets to nothing exactly at the end.
            let mut ring = Wide::ZERO;
            for v in 0..V {
                if self.done[v] < 1.0 {
                    let to_go = (1.0 - self.done[v]) as f32;
                    ring.0[v] = to_go * to_go;
                    self.done[v] += 1000.0 / (f64::from(tail.0[v]) * a_second);
                    // A hair short of the end is the end, or rounding would leave one more sample.
                    if self.done[v] > 1.0 - 1e-9 {
                        self.done[v] = 1.0;
                    }
                }
            }
            self.last = (self.turn * TAU).sin() * ring + self.left;
            io.sound[i] = Stereo::both(self.last * set.level.at(i));
            self.turn = (self.turn + hz / self.rate.0).fract();
            // Put to 0 once there's nothing to hear of them, before they get so small that they're slow to work with.
            self.fall = self.fall.above(1e-6).pick(self.fall * self.falls, 0.0);
            self.left = self.left.abs().above(1e-6).pick(self.left * self.cuts, 0.0);
        }
        for v in 0..V {
            io.finished.0[v] = self.done[v] == 1.0;
        }
        // Every hit ends by itself, so a Notes box that plays to the end of the sound plays all of it, however short the
        // note is.
        io.will_finish = Which::ALL;
    }

    fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                self.done[v] = NEVER;
            }
        }
        self.fall.clear(which);
        self.turn.clear(which);
        self.last.clear(which);
        self.left.clear(which);
    }
}

#[test]
fn after_the_start_its_pitch_is_tune_at_either_rate() {
    for rate in [48_000.0, 96_000.0] {
        for tune in [40.0, 50.0, 180.0] {
            let kick = Try::node("kick").rate(rate).set("tail", 4000.0);
            let heard = kick.set("tune", tune).set("punch", 48.0).play(2.0);
            // From a tenth of a second to a whole one.
            let hz = heard.hz(0.2, 2.0);
            assert!((hz / tune - 1.0).abs() < 0.002, "{hz} Hz, not {tune}");
        }
    }
}

#[test]
fn punch_starts_it_higher_and_it_falls_quickly() {
    for rate in [48_000.0, 96_000.0] {
        // How long the first half of the first cycle lasts, in ms: up from 0 and back to it.
        let first = |punch: f32| {
            let heard = Try::node("kick").rate(rate).set("punch", punch).play(0.2);
            let down = heard.sound[1..].iter().position(|x| *x <= 0.0).unwrap();
            (down + 1) as f64 * 1000.0 / rate
        };
        let (none, some, more) = (first(0.0), first(30.0), first(48.0));
        assert!(
            (none - 10.0).abs() < 0.1,
            "half a cycle of 50 Hz, not {none}"
        );
        // 30 semitones up is 283 Hz, and it's on its way down already.
        assert!((1.9..2.1).contains(&some), "{some} ms");
        assert!((0.6..0.9).contains(&more), "{more} ms");
        // By 45 to 100 ms it has all but arrived.
        let late = Try::node("kick").rate(rate).set("punch", 30.0).play(0.4);
        let hz = late.hz(0.09, 0.4);
        assert!((50.0..53.0).contains(&hz), "{hz} Hz");
    }
}

/// The whole hit is worked out here, with `tune` where it should be at each sample. Taken once for each block, it would be
/// about 16 samples late, and up to 0.3 off.
#[test]
fn a_sound_moves_tune_at_every_sample() {
    let tau = f64::from(TAU);
    for rate in [48_000.0, 96_000.0] {
        let sway = move |t: f64| (t * 90.0 * tau).sin();
        let kick = Try::node("kick").rate(rate).set("tail", 1000.0);
        let kick = kick.set("level", 0.0).set("tune", 200.0);
        let heard = kick.moves("tune", 12.0, move |t| sway(t) as f32).play(0.5);
        let mut turn = 0.0;
        for (i, x) in heard.sound.iter().enumerate() {
            let t = i as f64 / rate;
            let ring = (1.0 - t).powi(2);
            let wanted = (turn * tau).sin() * ring;
            let off = (f64::from(*x) - wanted).abs();
            assert!(off < 0.01, "at {t} s, {rate} a second: {x}, not {wanted}");
            let above = 30.0 * (-t * 1000.0 / f64::from(FALL_MS)).exp();
            turn += 200.0 * (sway(t) + above / 12.0).exp2() / rate;
        }
    }
}

#[test]
fn it_is_silent_when_tail_says_without_a_click() {
    for rate in [48_000.0, 96_000.0] {
        for tail in [25.0, 200.0, 1500.0] {
            let kick = Try::node("kick").rate(rate).set("tune", 400.0);
            let heard = kick.set("tail", tail).set("level", 0.0).play(4.0);
            let end = (f64::from(tail) * rate / 1000.0) as usize;
            let (before, after) = heard.sound.split_at(end);
            assert!(
                after.iter().all(|x| *x == 0.0),
                "not silent after {tail} ms"
            );
            // It was still going just before, and had all but gone: the last twentieth is under a 400th of full.
            let last = &before[end - end / 20..];
            assert!(last.iter().any(|x| *x != 0.0), "silent before {tail} ms");
            assert!(last.iter().all(|x| x.abs() <= 0.0026), "it stops dead");
            let finished = heard.finished.expect("it never said it had finished");
            assert!(
                (end - BLOCK..=end).contains(&finished),
                "{finished}, not {end}"
            );
            assert!(heard.will_finish, "it didn't say it would finish");
        }
    }
}

#[test]
fn every_hit_is_the_same_whatever_note_plays_it() {
    let kick = Try::node("kick").note(36.0, 4.0);
    let hit = kick.play(2.0).sound;
    assert!(hit.iter().any(|x| x.abs() > 0.3), "there's no hit");
    assert_eq!(kick.play(2.0).sound, hit, "the same hit again");
    assert_eq!(kick.reused(0.5).play(2.0).sound, hit, "on a used voice");
    for (key, beats) in [(96.0, 4.0), (12.0, 4.0), (36.0, 0.1)] {
        assert_eq!(
            kick.note(key, beats).play(2.0).sound,
            hit,
            "key {key}, {beats} beats"
        );
    }
}

#[test]
fn outside_a_notes_box_it_waits_for_its_note() {
    let kick = Try::node("kick");
    let at_once = kick.note_begins(0.0).play(2.0).sound;
    let later = kick.note_begins(0.5).play(2.5).sound;
    assert!(later[..12_000].iter().all(|x| *x == 0.0));
    assert!(later[12_000..] == at_once[..], "the same hit, later");
}

#[test]
fn coming_into_a_note_it_plays_the_rest_of_the_hit() {
    let kick = Try::node("kick");
    // A tenth of a second into a tail of half a second.
    let rest = kick.partway(0.2).play(2.0);
    let (ringing, after) = rest.sound.split_at(24_000 - 4_800);
    assert!(after.iter().all(|x| *x == 0.0), "it rings past its tail");
    assert!(ringing[18_000..].iter().any(|x| *x != 0.0), "it ends early");
    // As loud as it would be by then: a fifth of the way through, so 0.64 of -6 dB, and less as it goes.
    let first = ringing[..480]
        .iter()
        .fold(0f32, |most, x| most.max(x.abs()));
    assert!((0.29..0.33).contains(&first), "{first}");
    // And as far down: the fall is over.
    let hz = rest.hz(0.0, 0.6);
    assert!((49.8..50.3).contains(&hz), "{hz} Hz");
    // Further in than it rings, there's nothing left, and it says so at once.
    let gone = kick.partway(2.0).play(1.0);
    assert!(gone.sound.iter().all(|x| *x == 0.0));
    assert_eq!(gone.finished, Some(0));
}

/// Outside a Notes box one voice plays every hit, and a new one can come while the last still rings. `Try` only plays one
/// note, so this runs the node as the engine would.
#[test]
fn a_hit_on_top_of_another_does_not_click() {
    use kit::engine::Given;
    let def = kit::describe::find("kick").unwrap();
    let mut kick = (def.one)(SampleRate(48_000.0));
    let given: Vec<Given<1>> = def
        .settings
        .iter()
        .map(|s| Given::still(s.gets(Wide::all(s.start))))
        .collect();
    let mut all = vec![];
    for block in 0..200 {
        let mut io = Io::quiet();
        // The second comes where the first is nearly at the top of its wave.
        io.started = Which([block == 0 || block == 90]);
        kick.play(&given, &[], &mut io);
        all.extend(io.sound.iter().map(|x| x.left.0[0]));
    }
    let jump = |from: usize, to: usize| {
        all[from..to]
            .windows(2)
            .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()))
    };
    let at = 90 * BLOCK;
    assert!(all[at - 1].abs() > 0.05, "the first had already gone");
    // What was left goes over about 48 samples, so it adds little to the steepest the new hit goes by itself. Stopped
    // dead, it would add all of it in one.
    assert!(jump(at - 2, at + 480) <= jump(0, 480) + all[at - 1].abs() / 40.0);
}
