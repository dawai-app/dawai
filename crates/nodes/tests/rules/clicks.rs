//! Whether anything clicks when a setting is turned or the tempo moves. A click is a moment with a lot in it that's very
//! high, so a low, smooth tone goes in, and what comes out above 5,000 Hz is measured.
//!
//! Every figure, for every node and setting:
//! `cargo test -p nodes --lib -- turning_makes_no_click --include-ignored --nocapture`.
use super::play;
use kit::describe::{Def, Gives, Input, Moves, Setting};
use kit::*;

/// The usual rate, and in full also one where a fade seldom ends just where a block does.
const RATE: usize = 48_000;
const OTHER_RATE: usize = 44_100;
/// It goes round no whole number of times in any usual part of a beat, at 120, 90 or 150 beats a minute. An echo that jumps
/// by whole cycles of the tone can't be heard to jump.
const TONE: f64 = 113.3;
const LOUD: f64 = 0.5;

/// What's above this pitch counts.
const HIGH: f64 = 5_000.0;
/// How much more of it there may be than with nothing moving, in dB.
const MORE: f32 = 6.0;
/// Or this far under the tone that goes in, if that's more: nobody hears it there. A good echo gives -77 when its time is
/// turned.
const UNDER: f32 = -60.0;
/// Less than this and it's silent, beside the tone.
const SILENT: f32 = -80.0;

/// When it's turned, in beats: in the middle of a block, at either rate. The engine tells a node of a tempo that steps there
/// in two parts. A drum still sounds then. What a sound goes through is turned later, so that an echo has something to
/// repeat.
const WHEN: f64 = 0.6007;
const WHEN_THROUGH: f64 = 2.2007;
/// It's measured from this many beats before that, so not while the sound begins.
const BEFORE: f64 = 0.2;
/// How many beats it goes on after it.
const AFTER: f64 = 0.8;
const AFTER_IN_FULL: f64 = 1.6;

/// When a knob that's dragged gets a new value, in beats from the first: 3 and 8 ms apart in turn. After 3 the setting is
/// still sliding to the last one, and after 8 it has just got there, but a longer fade of the node's own hasn't.
const DRAGGED: [f64; 5] = [0.0, 0.006, 0.022, 0.028, 0.044];

pub fn turning_makes_no_click(def: &Def) {
    try_all(def, false);
}

/// Each way, further, dragged, with a tempo that glides, and at another rate too.
pub fn turning_makes_no_click_in_full(def: &Def) {
    try_all(def, true);
}

fn try_all(def: &Def, in_full: bool) {
    if def.gives != Gives::Sound {
        return;
    }
    let mut wrong = vec![];
    for rate in [RATE, OTHER_RATE] {
        if rate == RATE || in_full {
            wrong.extend(Clicks::new(def, rate, in_full).try_all());
        }
    }
    if let Some(first) = wrong.first() {
        panic!(
            "it clicks when {first}. Use a number setting at every sample, with `.at(i)`. For how long ago something was in \
             beats, ask `Passed`, and never work it out from the tempo of the moment"
        );
    }
}

struct Clicks<'d> {
    def: &'d Def,
    base: Try,
    rate: usize,
    when: f64,
    in_full: bool,
}

/// What came out, from a little before it's turned. All but `at` are the strength on the side that has more.
#[derive(Clone, Copy)]
struct Figures {
    /// The most there was in a moment of what's very high, and the sample that moment begins on.
    high: f32,
    at: usize,
    /// All of it together.
    whole: f32,
    /// And just as it's turned.
    then: f32,
}

impl<'d> Clicks<'d> {
    fn new(def: &'d Def, rate: usize, in_full: bool) -> Self {
        let mut base = Try::node(def.id).alone().rate(rate as f64);
        let mut when = WHEN;
        if def.takes(Input::Sound) {
            // It rises gently, or its own beginning would click in every echo.
            base = base.wave(|t| {
                let part = (t / 0.05).clamp(0.0, 1.0);
                let risen = part * part * (3.0 - 2.0 * part);
                ((t * TONE * std::f64::consts::TAU).sin() * LOUD * risen) as f32
            });
            when = WHEN_THROUGH;
        }
        if def.takes(Input::Notes) {
            base = base.note(57.0, 1e6);
        }
        Clicks {
            def,
            base,
            rate,
            when,
            in_full,
        }
    }

    /// Everything that clicks.
    fn try_all(&self) -> Vec<String> {
        let still = self.figures(&self.base);
        assert!(
            db(still.then) > SILENT,
            "it's silent {:.1} s after it begins, so nobody would hear a click when it's turned there. Make it last longer in \
             `test_with`",
            self.when / 2.0
        );
        let mut wrong = vec![];
        let settings = self.def.settings.iter();
        for s in settings.filter(|s| s.unit.moves() != Moves::Never) {
            self.setting(s, &mut wrong);
        }
        for bpm in [90.0, 150.0] {
            let still = [still, self.figures(&self.base.bpm(bpm))];
            let steps = self.base.bpm_to(self.when, bpm, self.when);
            let what = format!("the tempo steps from 120 to {bpm}");
            wrong.extend(self.click(&steps, still, what));
            if self.in_full {
                let glides = self.base.bpm_to(self.when, bpm, self.when + 1.0);
                let what = format!("the tempo glides from 120 to {bpm}");
                wrong.extend(self.click(&glides, still, what));
            }
        }
        wrong
    }

    fn setting(&self, s: &Setting, wrong: &mut Vec<String>) {
        // How far through its range it goes from and to, and whether it's dragged there.
        let quick = [(0.25, 0.75, false)];
        let long = [
            (0.25, 0.75, false),
            (0.75, 0.25, false),
            (0.05, 0.95, false),
            (0.95, 0.05, false),
            (0.25, 0.75, true),
            (0.75, 0.25, true),
        ];
        let mut played: Vec<(f32, Figures)> = vec![];
        for (from, to, dragged) in if self.in_full { &long[..] } else { &quick } {
            let still = [*from, *to].map(|place| {
                if let Some(there) = played.iter().find(|there| there.0 == place) {
                    return there.1;
                }
                let figures = self.figures(&self.base.set(s.id, s.at_place(place)));
                played.push((place, figures));
                figures
            });
            let mut turned = self.base.set(s.id, s.at_place(*from));
            let steps = if *dragged { &DRAGGED[..] } else { &[0.0] };
            for (n, later) in (1..).zip(steps) {
                let place = from + (to - from) * n as f32 / steps.len() as f32;
                turned = turned.then(self.when + later, s.id, s.at_place(place));
            }
            let [was, is] = [*from, *to].map(|place| s.written(s.at_place(place)));
            let goes = if *dragged { "is dragged" } else { "goes" };
            let what = format!("{} {goes} from {was} to {is}", s.id);
            wrong.extend(self.click(&turned, still, what));
        }
    }

    /// What's wrong, if it clicks. `still` are the same with nothing moving: as it is before and as it is after. It writes
    /// every figure down too, which is only shown when that's asked for.
    fn click(&self, moving: &Try, still: [Figures; 2], what: String) -> Option<String> {
        let moved = self.figures(moving);
        let most = still[0].high.max(still[1].high);
        let allowed = db(most * power(MORE)).max(UNDER);
        let over = db(moved.high) - allowed;
        let comes_out = db(still[0].whole.max(still[1].whole));
        let silent = match db(moved.then) > SILENT {
            true => "",
            false => ", but it's silent then",
        };
        println!(
            "{:>7.1} dB {} the limit: {}, {what}, at {} a second. {:.0} dB, still {:.0}, and as a whole it's {comes_out:.0}{silent}",
            over.abs(),
            if over > 0.0 { "OVER" } else { "under" },
            self.def.id,
            self.rate,
            db(moved.high),
            db(most),
        );
        (over > 0.0).then(|| {
            format!(
                "{what}: at {:.3} s there's {:.0} dB above {HIGH} Hz beside the tone, and with nothing moving {:.0} dB at most, \
                 at {} samples a second",
                moved.at as f32 / self.rate as f32,
                db(moved.high),
                db(most),
                self.rate,
            )
        })
    }

    fn figures(&self, of: &Try) -> Figures {
        let after = if self.in_full { AFTER_IN_FULL } else { AFTER };
        let heard = play(of, self.when + after);
        // It's 120 beats a minute until it's turned.
        let sample = |beat: f64| (beat * self.rate as f64 / 2.0) as usize;
        let (from, when) = (sample(self.when - BEFORE), sample(self.when));
        // 2 ms, and 5 to each side of when it's turned.
        let (moment, near) = (self.rate / 500, self.rate / 200);
        let sides = [&heard.sound, &heard.right].map(|side| {
            let side: Vec<_> = side.iter().map(|x| f64::from(*x)).collect();
            let high = above(&above(&side, self.rate), self.rate);
            let moments = high[from..].chunks_exact(moment).map(strength).enumerate();
            let (at, high) = moments.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            Figures {
                high,
                at: from + at * moment,
                whole: strength(&side[from..]),
                then: strength(&side[when - near..when + near]),
            }
        });
        let [left, right] = sides;
        let more = if left.high >= right.high { left } else { right };
        Figures {
            whole: left.whole.max(right.whole),
            then: left.then.max(right.then),
            ..more
        }
    }
}

fn strength(part: &[f64]) -> f32 {
    (part.iter().map(|x| x * x).sum::<f64>() / part.len() as f64) as f32
}

/// A strength in dB beside the tone that goes in.
fn db(strength: f32) -> f32 {
    let tone = (LOUD * LOUD / 2.0) as f32;
    10.0 * (strength / tone).max(1e-20).log10()
}

fn power(db: f32) -> f32 {
    10f32.powf(db / 10.0)
}

/// The usual high-pass filter, 12 dB an octave. Twice, the tone itself is more than 120 dB down.
fn above(sound: &[f64], rate: usize) -> Vec<f64> {
    let g = (std::f64::consts::PI * HIGH / rate as f64).tan();
    let root = std::f64::consts::SQRT_2;
    let all = 1.0 + root * g + g * g;
    let back = [2.0 * (1.0 - g * g) / all, (1.0 - root * g + g * g) / all];
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    let next = |x: &f64| {
        let y = (x - 2.0 * x1 + x2) / all + back[0] * y1 - back[1] * y2;
        (x2, x1, y2, y1) = (x1, *x, y1, y);
        y
    };
    sound.iter().map(next).collect()
}
