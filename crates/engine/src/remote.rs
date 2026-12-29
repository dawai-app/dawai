//! Speaks with a [`Player`](crate::Player) from another thread. Neither ever waits for the other.
use crate::joined::Described;
use crate::levels::{Kept, Levels, keep, taken};
use crate::notes_box::V;
use crate::place::{Place, Start, Timing};
use crate::plan::{CableId, NodeId, Plan};
use crate::player::tries::Try;
use crate::readings::{Number, Reader};
use crate::ready::Ready;
use crate::settings::blocks_ahead;
use crate::spare::Spare;
use crate::times::Times;
use crate::voices::tried::Tried;
use kit::describe::Def;
use kit::{BLOCK, SampleRate};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicI64, AtomicU64, fence};
use time::{Next, Ticks};

/// How many things can be asked for before the player gets to them.
const ASKS: usize = 1024;

/// How many of those stay free when many cables are asked for together, so that a large solo never takes the last from a stop
/// or a plan.
const FREE: usize = 64;

/// How many plans can be on their way at once, from being sent until the one before them comes back.
pub(crate) const WAITING: usize = 8;

/// How many moves of the tempo can be on their way at once.
const MOVES: usize = 64;

/// How many things the player can tell before this end looks.
const TELLS: usize = 4096;

/// What a player is asked while it plays.
pub(crate) enum Ask {
    /// Which of the cables that can be shut, whether to, and by which sample if it isn't at once.
    Shut(CableId, bool, Option<i64>),
    /// On this sample, or as soon as it can.
    Stop(Option<i64>),
    Turn(Knob),
    /// How many beats a sample lasts for what rings while the song stands still.
    Rests(f64),
    Try(Try),
    Change(Box<Swap>),
}

/// The tempo is moved, and this is the song's course from there on.
pub(crate) struct Move {
    /// It was asked for after this plan, and doesn't come before it.
    pub after: u64,
    pub course: time::Course,
}

/// A knob that's turned, in one plan.
pub(crate) struct Knob {
    pub plan: u64,
    /// Which node there, in the order they run, and which of those in it if it's a box.
    pub node: usize,
    pub inside: Option<usize>,
    pub setting: usize,
    pub value: f32,
}

/// A plan on its way to the player, with all the room it needs. Afterwards it takes the one before back the same way.
pub(crate) struct Swap {
    pub ready: Ready,
    pub number: u64,
    /// On which sample since the player began. Nothing for as soon as it can.
    pub at: Option<i64>,
    /// By which map the song goes on, and from where.
    pub timing: Timing,
    /// The tracks that begin afresh.
    pub afresh: Vec<usize>,
    pub places: Vec<Box<[Place]>>,
    pub spare: Spare<1>,
    pub eight: Spare<V>,
}

/// When another plan takes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// As soon as it can: after the plans that were asked for before it, and once the one that plays has taken over
    /// everywhere. A node that runs late gets there later. When nothing is on its way, it's with the next block.
    Now,
    /// On this sample since the player began, by the samples it has been asked for. What's heard is behind that by
    /// [`Player::late`](crate::Player::late). If the sample is past, it's as soon as it can.
    At(i64),
}

/// A node that was switched off because it went wrong. Sound passes round it from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub node: NodeId,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It gave something that isn't a number, or is far too large to be sound.
    NotSound,
    /// Its code stopped with a mistake.
    Stopped,
}

/// A node that failed. A node that's made again has another `serial`. `nth`: which failure of this player it was, from 1.
struct Off {
    serial: u64,
    nth: u64,
    failed: Failed,
}

/// The other end of a player. Keep it on any thread but the audio one.
pub struct Remote {
    asks: Producer<Ask>,
    moves: Producer<Move>,
    failed: Consumer<(u64, Failed)>,
    /// Those that have been read from there.
    off: Vec<Off>,
    /// How many failures have been read from there.
    failures: u64,
    landed: Consumer<(u64, i64)>,
    over: Consumer<u64>,
    back: Consumer<Box<Swap>>,
    rate: u32,
    /// The last plan, with what still rings of those before it.
    described: Described,
    /// Those the player may still have, each with its number, and how many haven't come back yet.
    plans: VecDeque<(u64, Knobs)>,
    /// How loud the tracks are in each of those.
    levels: VecDeque<(u64, Levels)>,
    /// And were in those it has handed back.
    levels_before: Kept,
    /// What the nodes show that somebody asks for.
    readings: Reader,
    /// How long the tracks of the last plan take.
    times: Times,
    away: usize,
    /// How many plans there have been after the first.
    count: u64,
    /// How late the last one makes everything.
    late: usize,
    /// The tempo map of the last one.
    time: time::TimeMap,
    at: Arc<At>,
    start: Start,
}

/// The tick the player has got to, and the running one. They're read as a pair, though the audio thread never waits.
#[derive(Default)]
pub(crate) struct At {
    tick: AtomicI64,
    running: AtomicI64,
    /// Goes up by two each time. While it's odd, they're being written.
    count: AtomicU64,
    /// For how many samples the final mix has been quiet. It's read by itself.
    quiet: AtomicI64,
}

impl At {
    fn new(tick: Ticks) -> At {
        At {
            tick: AtomicI64::new(tick.0),
            ..At::default()
        }
    }

    /// Only the player says this.
    pub fn say(&self, next: Next) {
        let count = self.count.load(Relaxed);
        self.count.store(count + 1, Relaxed);
        fence(Release);
        self.tick.store(next.tick.0, Relaxed);
        self.running.store(next.running.0, Relaxed);
        self.count.store(count + 2, Release);
    }

    /// And this.
    pub fn is_quiet_for(&self, samples: i64) {
        self.quiet.store(samples, Relaxed);
    }

    fn read(&self) -> Next {
        loop {
            let count = self.count.load(Acquire);
            let next = Next {
                tick: Ticks(self.tick.load(Relaxed)),
                running: Ticks(self.running.load(Relaxed)),
            };
            fence(Acquire);
            if count % 2 == 0 && self.count.load(Relaxed) == count {
                return next;
            }
            std::hint::spin_loop();
        }
    }
}

/// Where the nodes of a plan are, for turning their knobs.
type Knobs = HashMap<NodeId, (usize, Option<usize>, &'static Def)>;

/// The player's end.
pub(crate) struct Line {
    pub asks: Consumer<Ask>,
    pub moves: Consumer<Move>,
    /// With the number of the node, or of the box it's in.
    pub failed: Producer<(u64, Failed)>,
    /// Which plan has taken over, and on which sample.
    pub landed: Producer<(u64, i64)>,
    /// What has fallen silent, by its number.
    pub over: Producer<u64>,
    pub back: Producer<Box<Swap>>,
    pub at: Arc<At>,
}

pub(crate) fn connect(ready: &mut Ready, start: Start) -> (Line, Remote) {
    let (ask, asks) = RingBuffer::new(ASKS);
    let (asks_to_move, moves) = RingBuffer::new(MOVES);
    // Each node says so once at most.
    let (fail, failed) = RingBuffer::new(ready.count.max(TELLS));
    let (land, landed) = RingBuffer::new(TELLS);
    let (tell, over) = RingBuffer::new(TELLS);
    let (hand, back) = RingBuffer::new(WAITING);
    let at = Arc::new(At::new(start.at));
    let line = Line {
        asks,
        moves,
        failed: fail,
        landed: land,
        over: tell,
        back: hand,
        at: at.clone(),
    };
    let described = ready.described.take().unwrap_or_default();
    let remote = Remote {
        asks: ask,
        moves: asks_to_move,
        failed,
        off: vec![],
        failures: 0,
        landed,
        over,
        back,
        rate: ready.rate,
        plans: VecDeque::from([(0, knobs(&described))]),
        levels: VecDeque::from([(0, ready.levels.clone())]),
        levels_before: vec![],
        readings: Reader::new(ready.readings.clone()),
        times: ready.times.clone(),
        described,
        away: 0,
        count: 0,
        late: ready.late,
        time: ready.time.clone(),
        at,
        start,
    };
    (line, remote)
}

fn knobs(described: &Described) -> Knobs {
    let nodes = &described.nodes;
    let stays = |i: &usize| !described.each[*i].leaves;
    let knob = |i: usize| {
        let at = described.each[nodes.outermost(i)].at;
        let inside = nodes.boxes[i].map(|_| described.places[i]);
        (nodes.all[i].id, (at, inside, nodes.all[i].is))
    };
    (0..nodes.all.len()).filter(stays).map(knob).collect()
}

/// Where the song goes with a plan. Without a course it goes on from where it is. The rest is as in [`Timing`].
#[derive(Default)]
struct Follows {
    course: Option<time::Course>,
    since: Option<Ticks>,
    begins: bool,
    stands_at: Option<Ticks>,
}

impl Remote {
    /// Shuts a sound cable between two tracks, or opens it again, from the next block on. It fades over 5 ms, but
    /// what's shut before the first block starts shut.
    /// Nothing else changes: whatever comes before it goes on playing.
    pub fn shut(&mut self, cable: CableId, shut: bool) -> Result<(), String> {
        self.shuts(cable, shut, When::Now)
    }

    /// The same for a moment that can be seen coming: with [`When::At`] the fade is over by then, so what starts right on it is
    /// whole or silent. A cable has room for one of those. A second one, or a [`shut`](Self::shut), takes its place.
    pub fn shuts(&mut self, cable: CableId, shut: bool, when: When) -> Result<(), String> {
        let mut lines = self.described.lines.iter();
        if !lines.any(|line| line.id == Some(cable) && line.shuts && !line.old) {
            return Err(format!(
                "cable {} doesn't take sound from one track to another, so it can't be shut",
                cable.0
            ));
        }
        let at = match when {
            When::Now => None,
            When::At(at) => Some(at),
        };
        self.ask(Ask::Shut(cable, shut, at))
    }

    /// Shuts and opens several, all or none. It's for whoever tells every plan which cables are shut, as with
    /// [`change_course_at`](Self::change_course_at): a cable that the last plan hasn't got is left out, because the next plan
    /// says it. If there isn't room to ask for all of them and a few more things, none is asked for, and it says no: then hand
    /// over a plan.
    pub fn shut_each(&mut self, cables: &[(CableId, bool)], when: When) -> bool {
        let lines = &self.described.lines;
        let has = |cable: CableId| {
            let mut lines = lines.iter();
            lines.any(|line| line.id == Some(cable) && line.shuts && !line.old)
        };
        let known: Vec<_> = cables.iter().filter(|(cable, _)| has(*cable)).collect();
        if known.is_empty() {
            return true;
        }
        if self.asks.slots() < known.len() + FREE {
            return false;
        }
        let at = match when {
            When::Now => None,
            When::At(at) => Some(at),
        };
        let mut asked = known
            .iter()
            .map(|(cable, shut)| Ask::Shut(*cable, *shut, at));
        // There's room for each, and nothing else asks from this thread meanwhile.
        asked.all(|ask| self.asks.push(ask).is_ok())
    }

    /// Stops the song a few milliseconds from now, and it stands still there. Every note is let go, and the player goes on
    /// giving what still rings, until [`begin_again`](Self::begin_again).
    pub fn stop(&mut self) -> Result<(), String> {
        self.ask(Ask::Stop(None))
    }

    /// The same on this sample since the player began, counted as for [`When::At`]. What's due on it isn't played any more, and
    /// everything before it is. If it's too late for that, it stops as soon as it can.
    pub fn stop_at(&mut self, sample: i64) -> Result<(), String> {
        self.ask(Ask::Stop(Some(sample)))
    }

    /// Another plan takes over while the song goes on. What's in both goes on as it was, and only what differs changes:
    /// settings slide, cables fade, and a note that sounds keeps sounding until its new end. In `afresh` are the tracks,
    /// by their place in the plan, that begin as if the song had started there. It gives the plan's number, for
    /// [`Remote::landed`]. A plan that's refused changes nothing.
    ///
    /// With another tempo the song goes on from where it is by then, on the same part of a tick. Whoever says when things land,
    /// and so knows where the song has to be, uses [`change_course`](Self::change_course) instead.
    pub fn change(&mut self, plan: Plan, when: When, afresh: &[usize]) -> Result<u64, String> {
        self.swap(plan, when, (afresh, &[]), None, Follows::default())
    }

    /// The same, and from then on the song follows this course, by the plan's map. It's in the player's own samples, and in
    /// running ticks since it began: see [`time::Course::counted_from`]. If the song is there already, nothing jumps. If it's
    /// elsewhere, the song goes there on the course's first sample: its notes are let go, what rings goes on, and what's held
    /// there plays the rest.
    ///
    /// It's for the running tick `from` which the plan has something new. It never takes over before the course begins. If
    /// that's later than `from`, notes that have begun in between begin at once, as with a late plan.
    ///
    /// If the plan is late, the player goes to where the song would be if it had come on time. No tick is played twice, and
    /// notes that are left out begin at once, as with any late plan. Nothing that rings is cut. So a plan that was refused, or
    /// tempos that came in one plan, never leave the player somewhere else for good.
    pub fn change_course(
        &mut self,
        plan: Plan,
        from: Ticks,
        afresh: &[usize],
        course: time::Course,
    ) -> Result<u64, String> {
        let at = When::At(course.sample_of(from, &plan.time));
        let follows = Follows {
            course: Some(course),
            since: Some(from),
            ..Follows::default()
        };
        let number = self.swap(plan, at, (afresh, &[]), None, follows)?;
        self.start.round = course.round();
        Ok(number)
    }

    /// The tempo is moved: from its first sample on the song goes by this course, whose tempo is [its own](time::Course::moves),
    /// or the map's again. It's a small thing and no plan, so it can come many times a second, also while a plan is taking over or a
    /// node runs late. Nothing that sounds is cut: notes, curves and echoes go on by the new tempo.
    ///
    /// The course is as in [`change_course`](Self::change_course), and it's in the same place there as before, going round the
    /// same. If the song goes elsewhere or round something else, that takes a plan. It counts after every plan that was asked for
    /// before it, one sample later at the earliest, and those that come after it bring its tempo along in their own course.
    ///
    /// Have it here some 6 ms before its first sample, and leave 10 ms or more between two. If it's late, the song is where it
    /// would have been. Says no if the player hasn't kept up: then ask again with the newest one.
    pub fn goes_by(&mut self, course: time::Course) -> bool {
        let after = self.count;
        self.moves.push(Move { after, course }).is_ok()
    }

    /// The same for a plan with several moments in it, of which the last has to be right. `at` is the running tick of that one,
    /// and there the plan takes over. What's from before it comes late. `begin` has the tracks that begin afresh, and the nodes that
    /// begin anew: with nothing of what they had in them, as if they had been switched off and on again. If one is in a Notes box,
    /// what sounds there rings out in the box as it was, and new notes play in the new one.
    ///
    /// **`shut` says every cable that's shut, and all the others are open,** whatever was asked for before. A cable that's new
    /// begins like that, with no fade. One that goes on is as open as it is, and is where the plan wants it by the plan's
    /// moment. One that kept its id and goes elsewhere now is a new one. What's asked for after this,
    /// with [`shut`](Self::shut) and the like, counts for this plan too, also while it waits. So nothing has to be asked
    /// after a plan, and a late plan is never half right.
    pub fn change_course_at(
        &mut self,
        plan: Plan,
        (from, at): (Ticks, Ticks),
        begin: (&[usize], &[NodeId]),
        shut: &[CableId],
        course: time::Course,
    ) -> Result<u64, String> {
        let at = When::At(course.sample_of(at.max(from), &plan.time));
        let follows = Follows {
            course: Some(course),
            since: Some(from),
            ..Follows::default()
        };
        let number = self.swap(plan, at, begin, Some(shut), follows)?;
        self.start.round = course.round();
        Ok(number)
    }

    /// After a [`stop`](Self::stop) the song begins again, where this course does and right on its first sample. Every track
    /// begins afresh, what's held there plays the rest, and what still rings rings on over it. The course can begin on a running
    /// tick that was played already.
    ///
    /// If the plan is late, the song is where it would have been, as after a late jump. A stop that's asked for after this takes it
    /// back, if the song hasn't begun by then. `shut` is as in [`change_course_at`](Self::change_course_at).
    pub fn begin_again(
        &mut self,
        plan: Plan,
        course: time::Course,
        shut: &[CableId],
    ) -> Result<u64, String> {
        let all: Vec<usize> = (0..plan.tracks.len()).collect();
        let follows = Follows {
            course: Some(course),
            begins: true,
            ..Follows::default()
        };
        let at = When::At(course.began());
        let number = self.swap(plan, at, (&all, &[]), Some(shut), follows)?;
        self.start.round = course.round();
        Ok(number)
    }

    fn swap(
        &mut self,
        plan: Plan,
        when: When,
        (afresh, anew): (&[usize], &[NodeId]),
        shut: Option<&[CableId]>,
        follows: Follows,
    ) -> Result<u64, String> {
        self.tidy();
        if self.away == WAITING {
            return Err("the player hasn't taken the plans before this one yet".into());
        }
        let (mut ready, described) = Ready::after(plan, self.rate, &mut self.described, anew)?;
        if let Some(shut) = shut {
            ready.says(shut);
        }
        if let Some(track) = (ready.other_clock.iter()).find(|track| !afresh.contains(track)) {
            return Err(format!(
                "track {track} goes over to the other clock, so it has to begin afresh"
            ));
        }
        let ahead = blocks_ahead(SampleRate(self.rate as f32));
        let room = |_: &usize| vec![Place::NOWHERE; ahead].into_boxed_slice();
        let (number, time, late) = (self.count + 1, ready.time.clone(), ready.late);
        let (levels, readings) = (ready.levels.clone(), ready.readings.clone());
        ready.times.wanted = self.times.wanted.clone();
        let times = ready.times.clone();
        let swap = Swap {
            number,
            at: match when {
                When::Now => None,
                When::At(at) => Some(at),
            },
            timing: Timing {
                map: Some(time.clone()),
                tempo: !time.has_the_tempo_of(&self.time),
                course: follows.course,
                since: follows.since,
                begins: follows.begins,
                stands_at: follows.stands_at,
            },
            afresh: afresh.to_vec(),
            places: ready.latenesses.iter().map(room).collect(),
            spare: Spare::new(ready.most),
            eight: Spare::new(ready.most),
            ready,
        };
        self.ask(Ask::Change(Box::new(swap)))?;
        (self.count, self.time, self.late) = (number, time, late);
        self.away += 1;
        self.plans.push_back((number, knobs(&described)));
        self.levels.push_back((number, levels));
        self.readings.comes(number, readings);
        self.times = times;
        self.described = described;
        Ok(number)
    }

    /// Someone turns a knob to this. It counts from the next block on, until a plan sets it again, and it doesn't wait for
    /// a plan that's still to come.
    pub fn turn(&mut self, node: NodeId, setting: &str, value: f32) -> Result<(), String> {
        let mut knobs = self
            .plans
            .iter()
            .rev()
            .filter_map(|(_, knobs)| knobs.get(&node));
        let (_, _, is) = *knobs
            .next()
            .ok_or_else(|| format!("there's no node {}", node.0))?;
        let found = is.settings.iter().position(|s| s.id == setting);
        let found = found.ok_or_else(|| format!("{} has no setting \"{setting}\"", is.name))?;
        is.settings[found].check(value)?;
        if self.asks.slots() < self.plans.len() {
            return Err("the player hasn't kept up with what it was asked".into());
        }
        for (plan, knobs) in &self.plans {
            if let Some((at, inside, same)) = knobs.get(&node)
                && same.id == is.id
            {
                let knob = Knob {
                    plan: *plan,
                    node: *at,
                    inside: *inside,
                    setting: found,
                    value,
                };
                let asked = self.asks.push(Ask::Turn(knob));
                asked.map_err(|_| "the player hasn't kept up with what it was asked")?;
            }
        }
        Ok(())
    }

    /// While the song stands still, what rings goes by this tempo from now on, in quarter notes a minute: an echo that counts in
    /// beats, say. It glides there in 40 ms, and the newest one counts. Nothing else changes: the song has a tempo of its own to
    /// begin again with.
    ///
    /// After a [`stop`](Self::stop) that hasn't come yet it waits for that. When the song begins again it's over, begun or not, so a
    /// song that plays never hears of it. Ask for it only once the song has been told to stop.
    pub fn rings_at(&mut self, tempo: f64) -> Result<(), String> {
        if !tempo.is_finite() || tempo <= 0.0 {
            return Err(format!("{tempo} is no tempo"));
        }
        self.ask(Ask::Rests(tempo / 60.0 / f64::from(self.rate)))
    }

    /// Somebody tries a note: it's heard with the next block, whether the song plays or stands still, through every Notes box of
    /// the track that has this node and through all that comes after them. It's in no plan, and plans leave it alone unless its box
    /// is gone or has another patch. The song's own notes lose nothing to it: no voice, no slide and no choke group.
    ///
    /// It's held until [`let_go_of_note`](Self::let_go_of_note), and for 30 seconds at most. `number` is for that, and each has a
    /// higher one than the one before. `key` and `velocity` are as in a [`Note`](crate::Note). A box plays eight at once, and one
    /// in Mono or Legato. If a plan is on its way that has the node and the one that plays doesn't, the note waits for that. While
    /// the song stands still it waits for the newest plan in any case.
    pub fn try_note(
        &mut self,
        node: NodeId,
        (key, velocity): (u8, u8),
        number: u64,
    ) -> Result<(), String> {
        if key > 127 || !(1..=127).contains(&velocity) {
            return Err(format!("there's no note {key} with velocity {velocity}"));
        }
        // What lets go of it needs room too, and so does a stop.
        if self.asks.slots() <= FREE {
            return Err("the player hasn't kept up with what it was asked".into());
        }
        let note = Tried {
            number,
            key,
            velocity,
        };
        self.ask(Ask::Try(Try::Begins {
            plan: self.count,
            node,
            note,
        }))
    }

    /// Lets go of the note with this number, and it ends as any that's let go of. One that's over already stays so.
    pub fn let_go_of_note(&mut self, number: u64) -> Result<(), String> {
        self.ask(Ask::Try(Try::LetsGo {
            number: Some(number),
            cut: false,
        }))
    }

    /// Ends the note with this number, or every note that's tried: also one that plays to the end of its sound, which else does so
    /// whoever lets go.
    pub fn end_tried(&mut self, number: Option<u64>) -> Result<(), String> {
        self.ask(Ask::Try(Try::LetsGo { number, cut: true }))
    }

    /// While the song stands still, another plan takes over with the next block, and the song stands at `at`: that's another
    /// place if somebody went there meanwhile. So what rings and what's tried goes through the nodes as they are now and there. No note begins or ends by it, and the bars and tempos
    /// stay those of the plan before: the plan that [`begins again`](Self::begin_again) brings the new ones. `shut` is as in
    /// [`change_course_at`](Self::change_course_at). `when`: not before a [`stop_at`](Self::stop_at) that hasn't come yet.
    pub fn change_standing(
        &mut self,
        mut plan: Plan,
        at: Ticks,
        when: When,
        shut: &[CableId],
    ) -> Result<u64, String> {
        plan.time = self.time.clone();
        let all: Vec<usize> = (0..plan.tracks.len()).collect();
        let follows = Follows {
            stands_at: Some(at),
            ..Follows::default()
        };
        self.swap(plan, when, (&all, &[]), Some(shut), follows)
    }

    /// Which kind of node this is in the last plan, by its id. Nothing if it isn't there.
    pub fn kind_of(&self, node: NodeId) -> Option<&'static str> {
        let (_, knobs) = self.plans.back()?;
        knobs.get(&node).map(|(_, _, is)| is.id)
    }

    /// Frees what the player has handed back. Call it now and then, when nothing is more pressing: an echo can have many
    /// megabytes.
    pub fn tidy(&mut self) {
        while let Ok(swap) = self.back.pop() {
            self.away -= 1;
            // The plans before that one can't be asked anything any more.
            self.plans.retain(|(number, _)| *number >= swap.number);
            while let Some((_, gone)) = self.levels.pop_front_if(|(n, _)| *n < swap.number) {
                keep(&mut self.levels_before, &gone);
            }
            self.readings.is_at(swap.number);
        }
        let over: Vec<_> = std::iter::from_fn(|| self.over.pop().ok()).collect();
        if !over.is_empty() {
            self.described.forget(&over);
        }
    }

    /// Whether the player has kept up, so that it can be handed another plan now. If not, ask again a little later.
    pub fn has_room(&mut self) -> bool {
        self.tidy();
        self.away < WAITING && self.asks.slots() > 0
    }

    /// Whether there are plans that haven't been handed back and freed yet.
    pub fn has_some_away(&self) -> bool {
        self.away > 0
    }

    /// For how many samples in a row, up to the last ones that were asked for, the final mix has been under -60 dB on both
    /// sides. That's after everything in the plan, so before anybody's volume. It also counts while the song stands still.
    pub fn quiet(&self) -> i64 {
        self.at.quiet.load(Relaxed)
    }

    /// How many samples later than written everything is heard with the last plan, as [`Player::late`](crate::Player::late).
    pub fn late(&self) -> usize {
        self.late
    }

    /// How many samples before its moment a plan is taken, so that whatever slides or fades is over by then. The plan before
    /// it has to be over everywhere by that time.
    pub fn early(&self) -> usize {
        blocks_ahead(SampleRate(self.rate as f32)) * BLOCK
    }

    /// The next plan that has taken over since this was last asked: its number, and on which sample since the player began.
    pub fn landed(&mut self) -> Option<(u64, i64)> {
        self.landed.pop().ok()
    }

    fn ask(&mut self, ask: Ask) -> Result<(), String> {
        let asked = self.asks.push(ask);
        asked.map_err(|_| "the player hasn't kept up with what it was asked".into())
    }

    /// Where in the song the sound is that the player hands over next, not counting what nodes delay. It's the first
    /// tick that hasn't been heard, so another player that starts there leaves none out and repeats none.
    pub fn place(&self) -> Start {
        Start {
            at: self.next().tick,
            ..self.start
        }
    }

    /// The same tick, with its running one: how many have been heard since the player began.
    pub fn next(&self) -> Next {
        self.at.read()
    }

    /// How far from 0 each track's sound has been at most, left and right, since this was last asked: 1 is as loud as a sound
    /// device can play. It's for the node that each [`Track`](crate::Track) of the last plan names. The player is ahead of what's
    /// heard, by what the device has asked for.
    pub fn levels(&mut self) -> Vec<(NodeId, [f32; 2])> {
        let plans = self.levels.iter().map(|(_, levels)| levels);
        taken(plans, &mut self.levels_before)
    }

    /// From the next block on, [`readings`](Self::readings) has what these nodes show, and no other's. That holds for every plan until
    /// it's asked again, also for a node that only a later one has. One that's new here begins with nothing.
    pub fn watch(&mut self, nodes: &[NodeId]) {
        self.readings.watch(nodes);
    }

    /// The numbers that those nodes show, and where cables have their settings: the least and the most since this was last asked, over all the
    /// voices that sound, in the number's own unit. One that isn't there hasn't run since, or is off or has failed. In a
    /// Notes box where no note sounds, a setting is where a new note would begin.
    pub fn readings(&mut self) -> Vec<(NodeId, Number, [f32; 2])> {
        self.readings.take()
    }

    /// Whether to measure how long each track takes, from the next block on. It costs a little, so not for longer than needed.
    pub fn time_tracks(&self, wanted: bool) {
        self.times.wanted.store(wanted, Relaxed);
    }

    /// How long the nodes of each track of the last plan took since this was last asked, in billionths of a second and only in some
    /// blocks, so they can only be compared with each other. Each is known by its [`loud`](crate::Track::loud) node. What was
    /// measured in a plan before is left out.
    pub fn track_times(&self) -> Vec<(NodeId, u64)> {
        self.times.take()
    }

    /// The next node that failed since this was last asked.
    pub fn failed(&mut self) -> Option<Failed> {
        let (serial, failed) = self.failed.pop().ok()?;
        self.failures += 1;
        self.off.push(Off {
            serial,
            nth: self.failures,
            failed,
        });
        Some(failed)
    }

    /// The nodes that failed and are still switched off because of it. A plan that has been asked for counts already: a node that it
    /// makes again isn't one of them any more, and neither is one that it leaves out.
    pub fn off(&mut self) -> Vec<Failed> {
        self.off_by_number().map(|(failed, _)| failed).collect()
    }

    /// The same, each with which failure of this player it was, from 1. So one that began anew and failed again can be told from
    /// one that has been off all along.
    pub fn off_by_number(&mut self) -> impl Iterator<Item = (Failed, u64)> {
        while self.failed().is_some() {}
        let (nodes, each) = (&self.described.nodes.all, &self.described.each);
        self.off.retain(|off| {
            let mut all = nodes.iter().zip(each);
            all.any(|(n, known)| {
                n.id == off.failed.node && known.serial == off.serial && !known.leaves
            })
        });
        self.off.iter().map(|off| (off.failed, off.nth))
    }
}
