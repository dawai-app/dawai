//! What each setting is in a block: what sets it, and everything that's added to that.
use crate::curve::{marks, value, value_from, value_until};
use crate::out::Out;
use crate::place::{self, Both, Place, Spot};
use crate::plan::{Curve, NodeId, Set};
use kit::describe::Setting;
use kit::engine::{Given, Slide};
use kit::{BLOCK, SampleRate, Which, Wide};
use std::array::from_fn;
use time::{Ticks, TimeMap};

/// A cable that moves a setting.
pub(crate) struct Mover {
    /// Which node, in the order they run.
    pub from: usize,
    /// The same node has the same in the next plan.
    pub source: (u64, NodeId),
    pub wait: usize,
    /// Along the setting's scale.
    pub amount: f32,
    /// It leaves a Delay and leads back to it, and that Delay has failed, so it's shut.
    pub leads_back: bool,
    pub shut: bool,
    /// It gives something for every sample, and the setting takes that.
    pub fast: bool,
}

impl Mover {
    pub fn much(&self) -> f32 {
        if self.shut { 0.0 } else { self.amount }
    }
}

/// A setting that's changed again within this many milliseconds is being moved, as by a hand on a knob. Then it slides from
/// one change to the next, so that it doesn't go up in stairs.
const MOVED_MS: f32 = 40.0;

/// How many samples a slide to a step takes, in whole blocks. A third of a millisecond or more of it goes to starting and
/// ending gently, half of it at each end. Without that, a pan from side to side leaves too much of a tick at 96,000.
fn with_soft_ends(rate: SampleRate) -> usize {
    (Slide::<1>::long(rate) + rate.samples(1.0 / 3.0)).next_multiple_of(BLOCK)
}

/// How many blocks have to be known: the next one, and those that a slide to a step in the last of them goes through.
pub(crate) fn blocks_ahead(rate: SampleRate) -> usize {
    with_soft_ends(rate) / BLOCK + 1
}

/// One setting of one node.
pub(crate) struct Moving {
    pub of: &'static Setting,
    set: Set,
    /// Where someone holds a knob. Until the next plan sets it, that counts instead of `set`.
    held: Option<f32>,
    /// Its node is new in a song that's playing already, so in the next block it begins at its value.
    fresh: bool,
    /// In a plan that's about to take over: it's set as in the one before.
    same: bool,
    /// What another plan sets it to on a moment that's still to come. It slides there before that.
    will: Option<f32>,
    movers: Vec<Mover>,
    /// What changed since the last block, and for how many blocks it still slides because of that.
    changed: Changed,
    settles: usize,
    /// How many samples had been played when it was last set to something else, and how long that was after the time before.
    set_at: i64,
    gap: i64,
    /// How many samples it still slides for.
    slides: usize,
    /// What sets it, and how far the slow cables move it, at the end of the last block.
    was: (f32, f32),
    /// Everything together, as the node gets it.
    slide: Slide<1>,
    /// What a switch is at the end of the last block and of this one. Its fade is in `slide`.
    whole: (f32, f32),
    /// The sample a switch or a choice changes on.
    step: usize,
    every: Option<Box<[Wide<1>; BLOCK]>>,
    /// From what to what a curve steps in the next block and in each after it, as far as a slide is long.
    steps: Box<[Option<(f32, f32)>]>,
    /// How many samples a slide takes, first without and then with its soft ends. And how many there have been since the
    /// last step or the start.
    long: usize,
    all: usize,
    /// The longest a slide can take, for a setting that's moved by hand.
    longest: usize,
    since: usize,
    /// How far it has gone towards the next step, from 0 to 1.
    gone: f32,
    /// What went into this block, for voices that move it further.
    pub went: Went,
}

/// What the next block has to take in, besides time going on.
#[derive(Clone, Copy, Default)]
struct Changed {
    /// Something else sets it: from the moment another plan takes over, or from the start of the block for a knob. With how
    /// many samples have been played before that block.
    set: Option<(By, i64)>,
    /// Other cables move it.
    movers: bool,
    /// It was on its way to a step that it won't get to now. It goes from where it is to what another plan sets it to, and it's
    /// this many samples until that has to be there.
    turns_back: Option<usize>,
    /// The steps ahead have to be found again, because the song gets to them at another time.
    ahead: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    Plan,
    Hand,
}

/// What a setting is made of in one block, before any voice of a Notes box moves it. Each from its start to its end.
pub(crate) struct Went {
    pub set: (f32, f32),
    /// How far slow cables move it.
    pub by: (f32, f32),
    pub coming: Option<Coming>,
    /// It jumped at this sample of the block, because something else sets it or moves it.
    pub turned: Option<usize>,
    /// How many samples it takes to slide from there.
    pub long: usize,
    /// How far all of its cables move it at each sample, if one of them is fast.
    pub every: Option<Box<[f32; BLOCK]>>,
}

/// A step that's on its way, and how far towards it this block begins and ends, from 0 to 1.
#[derive(Clone, Copy)]
pub(crate) struct Coming {
    from: f32,
    to: f32,
    pub was: f32,
    pub part: f32,
}

impl Coming {
    /// How far it is from one to the other as the node gets it, with everything that moves it added to both.
    pub fn far<const V: usize>(&self, of: &Setting, by: Wide<V>) -> Wide<V> {
        let [from, to] = [self.from, self.to].map(|x| of.gets(of.moved(x, by)));
        to - from
    }
}

impl Moving {
    pub fn new(of: &'static Setting, set: Set, movers: Vec<Mover>, rate: SampleRate) -> Self {
        let still = if let Set::Still(x) = set { x } else { 0.0 };
        let fast = movers.iter().any(|m| m.fast);
        let mut slide = Slide::new(of, rate);
        slide.begin(Which::ALL, Wide([still]));
        slide.next(Wide([still]), Wide::ZERO);
        Moving {
            of,
            set,
            held: None,
            fresh: false,
            same: false,
            will: None,
            movers,
            changed: Changed::default(),
            settles: 0,
            set_at: i64::MIN / 2,
            gap: i64::MAX,
            slides: 0,
            was: (still, 0.0),
            slide,
            whole: (still, still),
            step: 0,
            every: fast.then(|| Box::new([Wide::ZERO; BLOCK])),
            steps: vec![None; blocks_ahead(rate)].into(),
            long: Slide::<1>::long(rate),
            all: with_soft_ends(rate),
            longest: rate.samples(MOVED_MS),
            since: 0,
            gone: 0.0,
            went: Went {
                set: (still, still),
                by: (0.0, 0.0),
                coming: None,
                turned: None,
                long: 0,
                every: fast.then(|| Box::new([0.0; BLOCK])),
            },
        }
    }

    /// Whether anything can change it.
    pub fn moves(&self) -> bool {
        let changes = self.changed.set.is_some() || self.changed.movers || self.settles > 0;
        let changes = changes || self.will.is_some();
        changes || !self.movers.is_empty() || matches!(self.set, Set::Curve(_))
    }

    /// Its node comes into a song that's playing already.
    pub fn begin_afresh(&mut self) {
        self.fresh = true;
    }

    /// The Delay that gives this has failed, so nothing may lead from it back to it.
    pub fn shut_round(&mut self, from: usize) {
        for mover in self
            .movers
            .iter_mut()
            .filter(|m| m.leads_back && m.from == from)
        {
            mover.shut = true;
            self.changed.movers = true;
        }
    }

    /// Another plan takes over, in which it's like `next`. From this block on it's moved by the cables there. What sets it
    /// changes later, with [`Moving::turn`]. `next` gets what isn't needed any more.
    pub fn go_on_as(&mut self, next: &mut Moving) {
        self.changed.movers |= !same_movers(&self.movers, &next.movers);
        std::mem::swap(&mut self.movers, &mut next.movers);
        // Room for what it gets at every sample, if a fast cable moves it now.
        std::mem::swap(&mut self.every, &mut next.every);
        std::mem::swap(&mut self.went.every, &mut next.went.every);
    }

    /// Another plan sets it as `next` is, from sample `at` on. That's still to come, so the slide is over by then, as for a step
    /// in a curve. If someone is moving it, it goes on evenly from one change to the next instead, and begins on the moment.
    pub fn sees(&mut self, next: &Moving, at: i64, coming: &place::Coming) {
        let slides = self.of.slides();
        if !(slides || self.of.fades()) || !self.is_set_by(next, coming.skips) {
            return;
        }
        if slides && at - self.set_at <= self.longest as i64 {
            return;
        }
        self.will = Some(next.set_from(coming.tick));
        self.changed.ahead = true;
        if self.gone == 0.0 {
            self.since = 0;
            return;
        }
        // It's on its way to a step already. If that comes first it goes on there, and then to this one. If not, it turns back,
        // also if both are in the same block: then the two are one longer step, and it hasn't gone as far on that.
        let step = self.steps.iter().position(Option::is_some);
        let moment = (at - coming.played) as usize / BLOCK;
        if step.is_none_or(|step| step >= moment) {
            // Other cables need all the time a slide takes.
            self.changed.turns_back = (!self.changed.movers).then_some(moment * BLOCK);
            self.changed.movers = true;
        }
    }

    /// Whether anything about what sets it is another once `next` takes over.
    fn is_set_by(&self, next: &Moving, skips: bool) -> bool {
        let stepped = skips && matches!(next.set, Set::Curve(_));
        !next.same || self.held != next.held || stepped
    }

    /// From the moment on that the next block holds, it's set as `next` is. So many samples have been `played` before it.
    /// `skips`: the song leaves something out there. A curve can have a step in that, so then it slides to where it is.
    pub fn turn(&mut self, next: &mut Moving, played: i64, skips: bool) {
        self.will = None;
        if !self.is_set_by(next, skips) {
            return;
        }
        std::mem::swap(&mut self.set, &mut next.set);
        self.held = next.held;
        self.changed.set = Some((By::Plan, played));
    }

    /// What sets it is the same as in the plan before.
    pub fn stays(&mut self) {
        self.same = true;
    }

    /// What moves it, from elsewhere in the box, changes by a jump in the next block.
    pub fn jumps(&mut self) {
        self.changed.movers = true;
    }

    /// Someone turns the knob to this, from the next block on. So many samples have been `played` before it.
    pub fn hold(&mut self, x: f32, played: i64) {
        self.held = Some(x);
        self.will = None;
        self.changed.set = Some((By::Hand, played));
    }

    /// The song gets to what's ahead at another time than before.
    pub fn look_again(&mut self) {
        self.changed.ahead = true;
    }

    /// The curve that sets it now, if one does.
    fn curve(&self) -> Option<&Curve> {
        match (&self.set, self.held) {
            (Set::Curve(curve), None) => Some(curve),
            _ => None,
        }
    }

    /// What it's set to from this tick on.
    fn set_from(&self, tick: Spot) -> f32 {
        match (&self.set, self.held) {
            (_, Some(x)) => x,
            (Set::Still(x), None) => *x,
            (Set::Curve(curve), None) => value_from(self.of, curve, tick),
            (Set::Sample(_), None) => 0.0,
        }
    }

    /// What it's set to at the end of the block, in its own unit.
    pub fn end(&self) -> f32 {
        if self.of.fades() {
            self.whole.1
        } else {
            self.slide.to().0[0]
        }
    }

    /// The same at its start, for a number that slides.
    pub fn start(&self) -> f32 {
        self.slide.from().0[0]
    }

    /// The most it can ever be.
    pub fn most(&self) -> f32 {
        most(self.of, &self.set, !self.movers.is_empty())
    }

    /// Works it out for the next block. `places` has that block, and then those after it, as far as a slide is long.
    pub fn next(&mut self, places: &[Place], time: Both<&TimeMap>, rate: f64, outs: &[Out]) {
        self.went.turned = None;
        if !self.moves() {
            // It has its value already. When it's changed later, it slides.
            self.fresh = false;
            return; // it never moves
        }
        let Some(place) = places.first() else {
            return;
        };
        self.settles = self.settles.saturating_sub(1);
        let slow = self.movers.iter().filter(|m| !m.fast);
        let by = slow.map(|m| m.much() * outs[m.from].end(m.wait).0[0]).sum();
        let changed = std::mem::take(&mut self.changed);
        let whole = self.was.0;
        let fresh = std::mem::take(&mut self.fresh).then(|| first_tick(place));
        let start = |song| Spot {
            song,
            running: place.running,
        };
        let starts = place.starts.map(start).or(fresh);
        if let Some(start) = starts {
            // It begins at its value, and doesn't slide there.
            self.was = (self.set_from(start), by);
            self.whole.1 = self.was.0;
            self.slide.begin(Which::ALL, self.moved(self.was.0, by));
            self.slides = 0;
        } else if changed.set.is_some() || changed.movers {
            self.jump(&changed, place, by, outs);
        }
        self.slides = self.slides.saturating_sub(BLOCK);
        // Without a jump, a switch has what it had. With one, it changes on that sample.
        let turns = self.went.turned.filter(|_| changed.set.is_some());
        let from = if turns.is_some() { whole } else { self.was.0 };
        if !self.of.slides() {
            self.change(place, time, rate, turns);
        }
        let coming = if self.of.slides() || self.of.fades() {
            self.look_ahead(places, &changed, starts.map(|at| at.song))
        } else {
            None
        };
        let was = self.was;
        let set = match (self.curve(), place.stretches().last()) {
            (Some(curve), Some(s)) => value(self.of, curve, s.spot(s.ticks.1), s.last),
            _ => was.0,
        };
        self.was = (set, by);
        self.whole = (from, set);
        (self.went.set, self.went.by, self.went.coming) = ((was.0, set), (was.1, by), coming);
        let Some(every) = &mut self.every else {
            let coming = coming.map_or(Wide::ZERO, |c| c.far(self.of, Wide([by])) * c.part);
            self.slide.next(self.moved(set, by), coming);
            return;
        };
        let mut moved = Wide::<BLOCK>(from_fn(|i| part_way(was.1, by, i)));
        for m in self.movers.iter().filter(|m| m.fast) {
            moved += Wide(outs[m.from].every(m.wait).map(|x| x.0[0])) * m.much();
        }
        if let Some(every) = &mut self.went.every {
            **every = moved.0;
        }
        let set = Wide::<BLOCK>(from_fn(|i| part_way(was.0, set, i)));
        **every = self.of.moved(set, moved).0.map(|x| Wide([x]));
        // What moves it changes how far the step is, so that's worked out at every sample too.
        let far = coming.map(|c| (c.far(self.of, moved), c.was, c.part));
        self.slide.next_every(every, |i| match &far {
            Some((far, was, part)) => Wide([far.0[i] * part_way(*was, *part, i)]),
            None => Wide::ZERO,
        });
    }

    /// Something else sets it or moves it than in the last block.
    fn jump(&mut self, changed: &Changed, place: &Place, by: f32, outs: &[Out]) {
        let (sample, tick) = match (changed.set, place.turns) {
            (Some((By::Plan, _)), Some(turns)) => (turns.sample, turns.tick),
            _ => (0, first_tick(place)),
        };
        // What slides already takes the time it had left, unless it's set to something else.
        let mut long = self.long.max(self.slides.saturating_sub(sample));
        if let Some((_, played)) = changed.set {
            let set = self.set_from(tick);
            if set != self.was.0 {
                long = self.takes(played + sample as i64);
            }
            self.was.0 = set;
        }
        if self.curve().is_some() {
            // It has to be on time at the curve's next point, whatever it slid to before.
            long = self.long;
        }
        if let Some(room) = changed.turns_back.filter(|_| changed.set.is_none()) {
            // What's left of the way to the old step is gone just as the new one is there. So it never goes past that.
            long = room;
        }
        if changed.movers {
            self.was.1 = by;
        }
        // The node gets what fast cables add as well, so that has to be in here too.
        let fast = self.movers.iter().filter(|m| m.fast);
        let fast: f32 = fast
            .map(|m| m.much() * outs[m.from].at(m.wait, 0).0[0])
            .sum();
        let to = self.moved(self.was.0, self.was.1 + fast);
        self.slide.turn(Which::ALL, sample, to, long);
        (self.went.turned, self.went.long) = (Some(sample), long);
        self.slides = sample + long;
        // And one block more, so that it ends where it began.
        self.settles = long.div_ceil(BLOCK) + 2;
    }

    /// How many samples a slide takes to what it's set to once `at` samples have been played. If it's being moved, that's as
    /// long as from one change to the next: the longer of the last two times, because a sound device asks for much at once, so
    /// moves that were made evenly don't come evenly.
    fn takes(&mut self, at: i64) -> usize {
        let before = std::mem::replace(&mut self.gap, at - self.set_at);
        self.set_at = at;
        let longest = self.longest as i64;
        // A switch's fade is always as short.
        if self.gap > longest || self.of.fades() {
            return self.long;
        }
        let gap = if before > longest {
            self.gap
        } else {
            self.gap.max(before)
        };
        (gap.max(0) as usize).max(self.long)
    }

    fn moved(&self, set: f32, by: f32) -> Wide<1> {
        self.of.moved(set, Wide([by]))
    }

    /// How far it goes in this block towards the next step in the curve, so as to be there by the block that falls in.
    /// `starts`: it begins with this block, at this tick.
    fn look_ahead(
        &mut self,
        places: &[Place],
        changed: &Changed,
        starts: Option<Ticks>,
    ) -> Option<Coming> {
        let jumped = starts.is_some() || self.went.turned.is_some();
        if jumped {
            (self.since, self.gone) = (0, 0.0);
        }
        let curve = match (&self.set, self.held) {
            (Set::Curve(curve), None) => Some(curve),
            _ if self.will.is_some() => None,
            _ => return None,
        };
        let sets = Sets {
            curve,
            still: self.was.0,
            will: self.will,
        };
        if jumped || changed.ahead {
            for (i, (step, place)) in self.steps.iter_mut().zip(places).enumerate() {
                let starts = if i == 0 { starts } else { place.starts };
                *step = step_in(self.of, &sets, place, starts, changed.set.is_some());
            }
        } else if let (Some(last), Some(place)) = (self.steps.last_mut(), places.last()) {
            // The rest were found in the blocks before.
            *last = step_in(self.of, &sets, place, place.starts, false);
        }
        if let Some(Some((from, to))) = self.steps.first() {
            // A line can still be on its way to where the loop goes round.
            self.was.0 = if self.was.0 == *from {
                *to
            } else {
                self.was.0 + to - from
            };
            (self.since, self.gone) = (0, 0.0);
        }
        let was = self.gone;
        let mut coming = None;
        let steps = self.steps.iter().enumerate().skip(1);
        if let Some((blocks, (from, to))) = steps.filter_map(|(i, s)| Some((i, (*s)?))).next() {
            // It takes 5 ms and its soft ends, or what there is since the step before.
            let room = self.since + blocks * BLOCK;
            let (long, all) = (self.long.min(room), self.all.min(room));
            let left = match (blocks - 1) * BLOCK {
                0 => 0.0,
                left => left as f32 - (all - long) as f32 / 2.0,
            };
            let part = (1.0 - left / long as f32).max(0.0);
            coming = Some(Coming {
                from,
                to,
                was,
                part,
            });
        }
        self.gone = coming.as_ref().map_or(0.0, |coming| coming.part);
        self.since += BLOCK;
        self.steps.rotate_left(1);
        coming
    }

    /// For a switch or a choice: where in the block it changes. `turned` is the sample from which something else sets it.
    fn change(&mut self, place: &Place, time: Both<&TimeMap>, rate: f64, turned: Option<usize>) {
        let mut now = self.whole.1;
        self.step = 0;
        let mut change = |to, step| {
            if to != now {
                (now, self.step) = (to, step);
            }
        };
        if let Some(sample) = turned {
            change(self.was.0, sample);
        }
        let curve = match (&self.set, self.held) {
            (Set::Curve(curve), None) => curve,
            _ => return,
        };
        for s in place.stretches() {
            // What set it before is gone already, and at most a sample or so of it is missed.
            if turned.is_some_and(|sample| s.first < sample) {
                continue;
            }
            let (mut start, end) = s.ticks;
            if s.jumped_from.is_some() {
                change(value_from(self.of, curve, s.spot(start)), s.first);
                start.0 += 1;
            }
            marks(curve, (start, end), s.running, |at| {
                change(
                    value_from(self.of, curve, s.spot(at)),
                    s.sample_of(at, time.of(s), rate),
                );
            });
        }
    }

    pub fn given(&self) -> Given<'_, 1> {
        let slid = (self.slide.from(), self.slide.to());
        let fades = self.of.fades();
        let (from, to) = if fades {
            (Wide([self.whole.0]), Wide([self.whole.1]))
        } else {
            slid
        };
        Given {
            step: self.step,
            fade: fades.then_some(slid),
            every: self.every.as_deref(),
            sample: match &self.set {
                Set::Sample(sample) => sample.as_deref(),
                _ => None,
            },
            ..Given::moving(from, to)
        }
    }
}

/// What sets something in the blocks ahead: a curve, or `still`. And from the moment on that another plan takes over, `will`.
struct Sets<'a> {
    curve: Option<&'a Curve>,
    still: f32,
    will: Option<f32>,
}

/// From what to what it steps in a block, if it does. If it steps more than once, it's all of them together.
/// `starts`: it begins at this tick of the block, with what it is there. `turned`: the curve counts only from where another
/// plan takes over, if that's in this block.
fn step_in(
    of: &Setting,
    sets: &Sets,
    place: &Place,
    starts: Option<Ticks>,
    turned: bool,
) -> Option<(f32, f32)> {
    let mut all: Option<(f32, f32)> = None;
    let mut add = |from: f32, to: f32| {
        if from != to {
            all = Some((all.map_or(from, |all| all.0), to));
        }
    };
    let mut turns = place.turns.filter(|_| turned);
    for s in place.stretches() {
        if turns.is_some() && !s.new {
            continue;
        }
        if sets.will.is_some() && s.new {
            // From here on it's the next plan's.
            break;
        }
        let Some(curve) = sets.curve else {
            continue;
        };
        let (mut start, end) = s.ticks;
        if turns.take().is_some() {
            // It's there already right at the moment.
            start.0 += 1;
        } else if let Some(went_back_from) = s.jumped_from {
            // The running clock goes on over it. So what goes by that only steps here if it does so anyway.
            let before = Spot {
                song: went_back_from,
                running: start.0 + s.running - went_back_from.0,
            };
            let from = value_until(of, curve, before);
            add(from, value_from(of, curve, s.spot(start)));
            start.0 += 1;
        } else if let Some(starts) = starts {
            // It began with what it is right at the start, so that isn't a step.
            start = start.max(Ticks(starts.0 + 1));
        }
        // Where a line arrives at a point, it's the same just before as from there on.
        marks(curve, (start, end), s.running, |at| {
            let at = s.spot(at);
            add(value_until(of, curve, at), value_from(of, curve, at));
        });
    }
    if let (Some(to), Some(turns)) = (sets.will, place.turns) {
        let until = |curve| value_until(of, curve, turns.until);
        add(sets.curve.map_or(sets.still, until), to);
    }
    all
}

/// The most a setting can ever be when this sets it. `moved`: a cable moves it too.
pub(crate) fn most(of: &Setting, set: &Set, moved: bool) -> f32 {
    match set {
        _ if moved => of.highest,
        Set::Still(x) => *x,
        Set::Curve(curve) => {
            let patterns = curve.patterns.iter().flat_map(|round| round.points.iter());
            let all = curve.points.iter().chain(patterns);
            all.fold(of.lowest, |most, p| most.max(p.value))
        }
        Set::Sample(_) => 0.0,
    }
}

/// Two lists of cables that move a setting alike. How long they wait counts, because what comes then is another moment.
fn same_movers(was: &[Mover], now: &[Mover]) -> bool {
    let key = |m: &Mover| (m.source, m.wait, m.amount, m.fast);
    was.len() == now.len() && was.iter().zip(now).all(|(a, b)| key(a) == key(b))
}

/// Where the song is as the block begins, also while it stands still.
fn first_tick(place: &Place) -> Spot {
    let stands = || Spot {
        song: Ticks((place.beat * time::TICKS_PER_QUARTER as f64).round() as i64),
        running: place.running,
    };
    (place.stretches().first()).map_or_else(stands, |s| s.spot(s.ticks.0))
}

/// From one block's end to the next. What doesn't move stays exact.
fn part_way(from: f32, to: f32, i: usize) -> f32 {
    from + (to - from) * ((i + 1) as f32 / BLOCK as f32)
}
