//! Shuts and opens a sound cable while it plays: when someone asks for it, and when another plan brings or takes it.
use crate::plan::CableId;
use crate::shift::Shift;
use kit::{BLOCK, SampleRate, Sound, Stereo};

/// How long it takes to shut or open, so that it doesn't click.
const FADE_MS: f32 = 5.0;

/// How open a cable is: 1 lets everything through, 0 nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gate {
    /// At the end of the last block and of this one. It goes in a line between them.
    from: f32,
    to: f32,
    goal: f32,
    /// How far it goes in one block.
    each: f32,
    /// By the block that has this sample in it, it has gone there instead.
    waits: Option<(i64, f32)>,
    /// How many samples late whatever it leads to runs. What's asked for on a sample is heard there that much later.
    late: usize,
    /// Its cable has the id of one that went elsewhere in the plan before. So it's another cable, and begins as a new one.
    another: bool,
}

impl Gate {
    pub fn open(rate: SampleRate) -> Self {
        // Whole blocks, and never longer than it says.
        let blocks = (rate.samples(FADE_MS) / BLOCK).max(1);
        Gate {
            from: 1.0,
            to: 1.0,
            goal: 1.0,
            each: 1.0 / blocks as f32,
            waits: None,
            late: 0,
            another: false,
        }
    }

    /// The same for a cable that has the id of one that went elsewhere before.
    pub fn of_another(self, another: bool) -> Self {
        Gate { another, ..self }
    }

    pub fn is_another(&self) -> bool {
        self.another
    }

    /// The same before something that runs this many samples late.
    pub fn before(self, late: usize) -> Self {
        Gate { late, ..self }
    }

    /// Shut, and on its way to open.
    pub fn opens(rate: SampleRate) -> Self {
        Gate {
            from: 0.0,
            to: 0.0,
            ..Gate::open(rate)
        }
    }

    /// Shut, and it opens from one block to the next.
    pub fn opens_at_once(rate: SampleRate) -> Self {
        Gate {
            each: f32::INFINITY,
            ..Gate::opens(rate)
        }
    }

    /// Open, and on its way to shut.
    pub fn shuts(rate: SampleRate) -> Self {
        Gate {
            goal: 0.0,
            ..Gate::open(rate)
        }
    }

    /// It takes the place of another one, and goes on from where that has got to. Says whether that was going there too.
    pub fn go_on_from(&mut self, was: &Gate) -> bool {
        (self.from, self.to) = (was.from, was.to);
        let same = self.ends() == was.ends();
        if same {
            (self.goal, self.waits) = (was.goal, was.waits);
        }
        same
    }

    /// Where it's going in the end.
    fn ends(&self) -> f32 {
        self.waits.map_or(self.goal, |(_, goal)| goal)
    }

    /// It's the same cable in another plan, where what it leads to can run at another time.
    pub fn is_now(&mut self, was: &Gate) {
        *self = was.before(self.late).of_another(false);
    }

    /// The same in a plan that says whether it's shut: that's where this one was going when it came. It's as open as it was, and
    /// if the plan wants it elsewhere than it was going, it's there by the block that has `sample` in it, the plan's moment.
    ///
    /// What was asked of the old one after the plan was made was asked of this one too, so both are going the same way then,
    /// and how it was getting there stays.
    pub fn goes_on_from(&mut self, was: &Gate, sample: i64, played: i64) {
        let (goal, waits) = (self.goal, self.waits);
        let ends = self.ends();
        self.is_now(was);
        if was.ends() == ends {
            return;
        }
        match waits {
            None => self.goes_by(goal, sample, played),
            // Something was asked for a later moment as well. There's room for one, so the plan's begins now.
            Some(_) => (self.goal, self.waits) = (goal, waits),
        }
    }

    /// Whether to shut it, before it plays or takes over: see [`begin`](Self::begin) and [`goes_on_from`](Self::goes_on_from).
    pub fn says(&mut self, shut: bool) {
        self.goal = if shut { 0.0 } else { 1.0 };
    }

    /// It has got to where it was going, and stays there.
    pub fn is_there(&self) -> bool {
        self.to == self.goal && self.waits.is_none()
    }

    /// From the next block on. Whatever it was to do later doesn't count any more.
    pub fn shut(&mut self, shut: bool) {
        self.goal = if shut { 0.0 } else { 1.0 };
        self.waits = None;
    }

    /// The same so that it's there by the block that has this sample in it. If that's too soon, it begins now. So many samples
    /// have been `played`.
    pub fn shut_by(&mut self, shut: bool, sample: i64, played: i64) {
        self.goes_by(if shut { 0.0 } else { 1.0 }, sample, played);
    }

    /// Where it's going already, it's by the block that has this sample in it.
    pub fn is_there_by(&mut self, sample: i64, played: i64) {
        let goal = self.ends();
        self.goal = self.to;
        self.goes_by(goal, sample, played);
    }

    fn goes_by(&mut self, goal: f32, sample: i64, played: i64) {
        if self.begins(sample) > played {
            self.waits = Some((sample, goal));
        } else {
            (self.goal, self.waits) = (goal, None);
        }
    }

    /// How many samples have been played when it has to begin, to be there by the block that has this one in it.
    fn begins(&self, sample: i64) -> i64 {
        let heard = sample + self.late as i64;
        let blocks = (1.0 / self.each).round() as i64;
        (heard.div_euclid(BLOCK as i64) - blocks) * BLOCK as i64
    }

    /// As it's asked to be, with no fade: for before anything has played, and for a cable that's new.
    pub fn begin(&mut self) {
        self.to = self.goal;
        self.another = false;
    }

    /// Once before every block, with how many samples have been played before it.
    pub fn next(&mut self, played: i64) {
        if let Some((sample, goal)) = self.waits
            && self.begins(sample) <= played
        {
            (self.goal, self.waits) = (goal, None);
        }
        self.from = self.to;
        let left = self.goal - self.to;
        // A little more than one step counts as one, or rounding would leave a sliver for another block.
        self.to = if left.abs() < self.each * 1.01 {
            self.goal
        } else {
            self.to + self.each.copysign(left)
        };
        if self.each.is_infinite() {
            self.from = self.to;
        }
    }

    /// Nothing gets through, or everything does, just as it is.
    pub fn is_shut(&self) -> bool {
        self.from == 0.0 && self.to == 0.0
    }

    pub fn is_open(&self) -> bool {
        self.from == 1.0 && self.to == 1.0
    }

    pub fn fade(&self, sound: &mut Sound<1>) {
        let each = (self.to - self.from) / BLOCK as f32;
        for (i, sample) in sound.iter_mut().enumerate() {
            *sample = *sample * (self.from + each * (i + 1) as f32);
        }
    }
}

/// A cable that another plan has brought or taken. It fades in or out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fade {
    /// No two fades of a player have the same.
    pub serial: u64,
    pub gate: Gate,
    /// What came by it last, where nothing gives it any more. It fades from that.
    pub tail: Option<Stereo<1>>,
    /// The other thread knows that it's over.
    pub told: bool,
}

/// Everything that changes what comes by a cable in this block.
#[derive(Clone, Copy)]
pub(crate) struct Gates<'a> {
    /// The cables between two tracks, as in [`Ready::gates`](crate::ready::Ready).
    pub cables: &'a [(CableId, Gate)],
    pub fades: &'a [Fade],
    pub shifts: &'a [Shift],
}
