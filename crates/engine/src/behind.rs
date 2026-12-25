//! Sound that comes round to a Delay from after it. By each cable it gets there a block late, and as much later as the nodes
//! on its way are. So it belongs to a place that far back in the Delay's line. When that changes, it slides or fades there,
//! and each place gets all of it once.
use kit::engine::smooth;
use kit::{BLOCK, Came, Sound, Stereo, Which, Wide};
use std::array::from_fn;

/// Where the Delay's `time` is at least this many milliseconds, it slides. While it does, what goes round takes a little too
/// long. A shorter one has a pitch, and would be heard out of tune for seconds, so that fades.
const SLIDES_FROM_MS: f32 = 50.0;

/// As in `shift.rs`: how far it slides in a block, the furthest it slides at all, and how long a fade takes.
const EACH: f64 = 1.2 / 1_000.0 * BLOCK as f64;
const FURTHEST_MS: f64 = 4.8;
const FADE_MS: f32 = 20.0;
/// How many samples of the block before are kept, for the places between two.
const HAD: usize = 4;
/// The Delay reads this near to what has come at the nearest.
const READS: usize = 6;

/// What comes round by one cable. Places are counted from when the Delay began to hear what comes round.
struct Keeps<const V: usize> {
    /// The cable, which has the same number in the next plan.
    serial: u64,
    /// How many samples back it belongs, now and in the end.
    now: f64,
    goal: usize,
    /// The next place that it hasn't given anything.
    due: i64,
    turns: Option<Turns>,
    slides: bool,
    /// It isn't on a way round any more, and once it's a block behind it's read at once again.
    opens: bool,
    handed: bool,
    last: [Stereo<V>; HAD + BLOCK],
}

/// It fades to another distance, or in.
#[derive(Clone, Copy)]
struct Turns {
    /// How many samples back it goes to. The next plan may want another, but a fade that has begun isn't broken off.
    to: usize,
    /// Blocks until it begins. Meanwhile the Delay gets as long as it has to be.
    wait: usize,
    /// The first place of the fade, once it has begun, and the next that hasn't got anything from the new distance.
    begun: Option<(i64, i64)>,
    fades_in: bool,
}

impl Turns {
    /// `from` is how far back the Delay hears already.
    fn new(to: usize, from: usize, fades_in: bool) -> Self {
        Turns {
            to,
            wait: longer(to.saturating_sub(from)),
            begun: None,
            fades_in,
        }
    }
}

pub(crate) struct Behind<const V: usize = 1> {
    ways: Vec<Keeps<V>>,
    /// The first sample of this block.
    at: i64,
    /// Up to here the Delay has everything.
    done: i64,
    /// What the places after that have got so far.
    waiting: Box<[Stereo<V>]>,
    /// How many samples a fade takes, and the furthest it slides.
    fade: i64,
    furthest: f64,
    came: Came<V>,
}

/// One cable that comes round in a new plan.
pub(crate) struct Way {
    pub serial: u64,
    pub goal: usize,
    pub opens: bool,
}

impl<const V: usize> Behind<V> {
    /// `reach` is the furthest back that anything can still be on its way to.
    pub fn new(cables: impl Iterator<Item = Way>, reach: usize, rate: f32) -> Self {
        let way = |comes: Way| Keeps {
            serial: comes.serial,
            now: comes.goal as f64,
            goal: comes.goal,
            due: -(comes.goal as i64),
            turns: None,
            slides: false,
            opens: comes.opens,
            handed: comes.opens,
            last: [Stereo::SILENCE; HAD + BLOCK],
        };
        let ways: Vec<_> = cables.map(way).collect();
        let done = ways.iter().map(|way| way.due).min().unwrap_or(0);
        Behind {
            ways,
            at: 0,
            done,
            waiting: vec![Stereo::SILENCE; (reach + 4 * BLOCK).next_power_of_two()].into(),
            fade: ((FADE_MS / 1_000.0 * rate) as i64).max(1),
            furthest: FURTHEST_MS / 1_000.0 * f64::from(rate),
            came: Came {
                sound: [Stereo::SILENCE; 2 * BLOCK],
                count: 0,
                back: 0,
                nearest: 0.0,
            },
        }
    }

    /// The same Delay in the plan before. `ms` is how long it is now, and `closes` says which cables were read at once there.
    pub fn go_on_from(
        &mut self,
        was: Option<&mut Behind<V>>,
        ms: f32,
        closes: impl Fn(usize) -> bool,
    ) {
        let slides = ms >= SLIDES_FROM_MS;
        let nearest = was.as_ref().map_or(BLOCK, |was| was.furthest_goal());
        (self.at, self.done) = was.as_ref().map_or((0, 0), |was| (was.at, was.done));
        for (i, way) in self.ways.iter_mut().enumerate() {
            let old = was.as_ref().and_then(|was| {
                let mut ways = was.ways.iter();
                ways.find(|old| old.serial == way.serial)
            });
            way.slides = slides;
            match old {
                Some(old) if !(closes(i) && old.handed) => {
                    (way.now, way.due, way.turns) = (old.now, old.due, old.turns);
                    (way.last, way.handed) = (old.last, old.handed);
                    if let Some(turns) = way.turns.filter(|turns| turns.begun.is_none()) {
                        // Without this it's looked at again with the next block.
                        way.turns = turns.fades_in.then(|| Turns::new(way.goal, nearest, true));
                        if turns.fades_in {
                            way.now = way.goal as f64;
                        }
                    }
                }
                // What it gave last has been heard already, at once.
                _ if closes(i) => (way.now, way.due) = (BLOCK as f64, self.at),
                _ if way.opens => way.handed = true,
                _ => {
                    way.due = (self.at - way.goal as i64).max(self.done);
                    if way.goal > nearest {
                        way.turns = Some(Turns::new(way.goal, nearest, true));
                    }
                }
            }
        }
        if let Some(was) = was {
            if was.waiting.len() == self.waiting.len() {
                std::mem::swap(&mut was.waiting, &mut self.waiting);
            } else {
                for place in self.done..self.at {
                    let (to, from) = (room(&self.waiting, place), room(&was.waiting, place));
                    self.waiting[to] = was.waiting[from];
                }
            }
        }
    }

    /// These voices begin in this block, so nothing of what was there before is theirs.
    pub fn begin(&mut self, new: Which<V>) {
        let last = self.ways.iter_mut().flat_map(|way| &mut way.last);
        for x in self.waiting.iter_mut().chain(last) {
            *x = x.each(|_, side| new.pick(0.0, side));
        }
    }

    fn furthest_goal(&self) -> usize {
        let ways = self.ways.iter().filter(|way| !way.handed);
        let far = ways.map(|way| {
            let to = way.turns.map_or(0, |turns| turns.to);
            way.goal.max(way.now.ceil() as usize).max(to)
        });
        far.max().unwrap_or(BLOCK).max(BLOCK)
    }

    /// Whether a cable is read a block late in this block, and whether it's read at once.
    pub fn reads(&self, i: usize) -> (bool, bool) {
        let way = &self.ways[i];
        let there = way.turns.is_none() && way.now == BLOCK as f64 && way.goal == BLOCK;
        (!way.handed, way.handed || (way.opens && there))
    }

    /// What came by one of them, a block late.
    pub fn hear(&mut self, i: usize, sound: &Sound<V>) {
        let (at, done, fade) = (self.at, self.done, self.fade);
        let hands_over = self.reads(i).1;
        let way = &mut self.ways[i];
        way.last.copy_within(BLOCK.., 0);
        way.last[HAD..].copy_from_slice(sound);
        let far = way.goal as f64 - way.now;
        if way.turns.is_none() && far != 0.0 && !(way.slides && far.abs() <= self.furthest) {
            way.turns = Some(Turns::new(way.goal, way.now as usize, false));
        }
        let mut add = |place: i64, x: Stereo<V>| {
            let room = room(&self.waiting, place);
            self.waiting[room] = self.waiting[room] + x;
        };
        let Some(turns) = &mut way.turns else {
            let from = way.now;
            way.now += far.clamp(-EACH, EACH);
            let each = (way.now - from) / BLOCK as f64;
            while way.due < at {
                let place = ((way.due - at) as f64 + from + each) / (1.0 - each);
                let Some(x) = between(&way.last, place) else {
                    break;
                };
                add(way.due, x);
                way.due += 1;
            }
            way.handed |= hands_over;
            return;
        };
        if turns.begun.is_none() && turns.wait == 0 {
            let first = at - turns.to as i64;
            let first = if turns.fades_in {
                first.max(done)
            } else {
                first.max(way.due)
            };
            turns.begun = Some((first, first));
        }
        turns.wait = turns.wait.saturating_sub(1);
        let gone = |place: i64| turns.begun.map_or(0, |(first, _)| place - first).max(0) as f32;
        let much = |place: i64| (gone(place) / fade as f32).min(1.0);
        if turns.fades_in {
            // Until it begins it holds nothing up.
            way.due = at;
        } else {
            while way.due < at {
                let Some(x) = between(&way.last, (way.due - at) as f64 + way.now) else {
                    break;
                };
                let much = 1.0 - much(way.due);
                if much > 0.0 {
                    add(way.due, x * much);
                }
                way.due += 1;
            }
        }
        let Some((first, mut due)) = turns.begun else {
            return;
        };
        while due < at {
            let Some(x) = between(&way.last, (due - at) as f64 + turns.to as f64) else {
                break;
            };
            add(due, x * much(due));
            due += 1;
        }
        turns.begun = Some((first, due));
        if way.due.min(due) >= first + fade {
            // From here on all of it comes from there. What the nearer one had given beyond that was nothing.
            (way.now, way.due, way.turns) = (turns.to as f64, due, None);
        }
    }

    /// What has all it gets by now.
    pub fn next(&mut self) -> &Came<V> {
        let due = |way: &Keeps<V>| match way.turns {
            Some(Turns {
                begun: Some((_, due)),
                ..
            }) => way.due.min(due),
            _ => way.due,
        };
        let ways = self.ways.iter().filter(|way| !way.handed);
        let until = ways.map(due).min().unwrap_or(self.at).min(self.at);
        let far = self.furthest_goal();
        let came = &mut self.came;
        came.back = (self.at - self.done) as usize;
        came.count = (until - self.done).clamp(0, came.sound.len() as i64) as usize;
        for sound in &mut came.sound[..came.count] {
            let room = room(&self.waiting, self.done);
            *sound = std::mem::replace(&mut self.waiting[room], Stereo::SILENCE);
            self.done += 1;
        }
        // While it slides, it's a sample behind at most.
        let far = far.max((self.at - self.done) as usize + BLOCK);
        let there = |way: &Keeps<V>| way.turns.is_none() && way.now == way.goal as f64;
        let slides = if self.ways.iter().all(there) { 0 } else { 3 };
        came.nearest = (far + READS + slides) as f32;
        self.at += BLOCK as i64;
        came
    }
}

/// How many blocks a Delay needs to get this much longer: it does half a sample in each.
fn longer(by: usize) -> usize {
    if by == 0 {
        0
    } else {
        (2 * by).div_ceil(BLOCK) + 1
    }
}

fn room<const V: usize>(waiting: &[Stereo<V>], place: i64) -> usize {
    (place & (waiting.len() as i64 - 1)) as usize
}

/// A place in this block, or between two of its samples. Nothing if it hasn't come yet.
fn between<const V: usize>(last: &[Stereo<V>; HAD + BLOCK], place: f64) -> Option<Stereo<V>> {
    let at = (place + HAD as f64).max(1.0);
    let (whole, part) = (at.floor() as usize, at.fract() as f32);
    if part < 1e-6 {
        return last.get(whole).copied();
    }
    let near = last.get(whole - 1..whole + 3)?;
    let side = |of: fn(&Stereo<V>) -> Wide<V>| {
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| of(&near[i]).0);
        Wide(from_fn(|v| smooth([a[v], b[v], c[v], d[v]], part)))
    };
    Some(Stereo {
        left: side(|x| x.left),
        right: side(|x| x.right),
    })
}
