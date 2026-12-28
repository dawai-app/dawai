//! Makes a plan ready to play. Everything is reserved, worked out and checked here, so that playing does none of it.
use crate::behind::{self, Behind};
use crate::curve;
use crate::gate::{Fade, Gate};
use crate::joined::{Described, Joined, Known, Turned};
use crate::levels::{Level, Levels};
use crate::newest::Newest;
use crate::notes_box::chokes::{Chokes, groups, range};
use crate::notes_box::{Inside, NotesBox, Own, Parts, Shared, TICKS};
use crate::out::Out;
use crate::plan::{
    Cable, CableId, CurvePattern, Entry, EntryValue, Goes, Node, NodeId, Note, Plan, Point, Set,
};
use crate::readings::{Reading, Readings};
use crate::round::Round;
use crate::score::Score;
use crate::settings::{Mover, Moving};
use crate::shift::Shift;
use crate::times::Times;
use crate::voices::room_for;
use crate::wiring::{Comes, Nodes, Wire, Wiring};
use kit::describe::{Gives, Input, Runs, Setting, Unit};
use kit::engine::{Runner, mix};
use kit::{BLOCK, SampleRate, Stereo};
use std::collections::hash_map::Entry::Vacant;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use time::{Ticks, TimeMap};

/// A plan that can be played at once. Make it away from the audio thread: this is where all the work is.
pub struct Ready {
    pub(crate) time: TimeMap,
    pub(crate) rate: u32,
    /// In the order they run.
    pub(crate) nodes: Vec<Playing>,
    /// What each of them gives.
    pub(crate) outs: Vec<Out>,
    /// How many samples late nodes run, each once. A node's `place` is one of these.
    pub(crate) latenesses: Vec<usize>,
    /// The notes of every track, and after them none, for what leaves without a track.
    pub(crate) scores: Vec<Score>,
    /// Which track of the plan before each track is, if it was there.
    pub(crate) played: Vec<Option<usize>>,
    /// The tracks whose notes went by the other clock in that. What sounds of one can't be found in the new notes, so it has to
    /// begin afresh.
    pub(crate) other_clock: Vec<usize>,
    /// What goes to the speakers, and how late its sound is.
    pub(crate) heard: Vec<Comes>,
    pub(crate) late: usize,
    /// How loud each track is.
    pub(crate) levels: Levels,
    /// What nodes show, for those that somebody asks for.
    pub(crate) readings: Readings,
    /// How long each track takes.
    pub(crate) times: Times,
    /// The cables that can be shut while it plays, in the order of their ids. After the first `asked` of them come those of
    /// cables that are gone, or go elsewhere now, each with its own for as long as it still fades where it was. Nobody can ask
    /// those anything.
    pub(crate) gates: Vec<(CableId, Gate)>,
    pub(crate) asked: usize,
    /// For each of them, which one of the plan before it goes on from. None for a cable that's new where it goes.
    pub(crate) had: Vec<Option<usize>>,
    /// Whoever handed it over said which cables are shut. If not, they all go on as they are, and a new one is open.
    pub(crate) says_shut: bool,
    /// The cables that this plan brings to one that's playing, or takes from it.
    pub(crate) fades: Vec<Fade>,
    /// The cables that wait longer or shorter than they did, and are on their way there.
    pub(crate) shifts: Vec<Shift>,
    /// The fades whose cable was cut: from which node that was playing, and how long its sound waited.
    pub(crate) tails: Vec<(usize, usize, usize)>,
    /// The most settings any node has, and the most values and entries in any list.
    pub(crate) most: [usize; 3],
    /// How many nodes there are, those in boxes too.
    pub(crate) count: usize,
    /// Every Notes box with choke groups.
    pub(crate) chokes: Vec<Chokes>,
    /// What the next plan is compared with. The player's [`Remote`](crate::Remote) keeps it.
    pub(crate) described: Option<Described>,
}

/// A node that's ready to play.
pub(crate) struct Playing {
    pub does: Does,
    /// Which of the nodes that are playing it is, if it goes on from there.
    pub was: Option<usize>,
    /// It isn't in the plan any more, and only rings.
    pub leaves: bool,
    /// The number that says it has fallen silent.
    pub serial: u64,
    pub track: usize,
    pub id: NodeId,
    pub on: bool,
    /// What it does while it's off, or once it has failed.
    pub round: Round<1>,
    pub place: usize,
    /// Where what it gives goes. Controls that leave a box come right after what the box gives.
    pub out: usize,
    /// How many samples later than written that is.
    pub late: usize,
    pub sounds: Vec<Comes>,
    /// What comes round from after it, or did until now. Only a Delay has any.
    pub back: Vec<Comes>,
    pub behind: Option<Box<Behind>>,
    /// Which of its settings says how long a Delay is. Only a Delay has it.
    pub time: Option<usize>,
    pub triggers: Vec<Comes>,
    pub settings: Vec<Moving>,
    pub list: Vec<Entry>,
    /// Where the numbers it shows go, and those that cables move, if it has any.
    pub reads: Option<usize>,
    /// The note it hears, if it takes notes.
    pub newest: Option<Newest>,
    /// Where its random numbers come from.
    pub seed: u32,
    /// Its next block is its first.
    pub first: bool,
    /// The other thread knows that it has fallen silent.
    pub told: bool,
}

pub(crate) enum Does {
    Runs(Box<dyn Runner<1>>),
    Holds(Box<NotesBox>),
    /// It's playing already, and has all it needs. For a box, where everything in it is from now on.
    GoesOn(Option<Box<Parts>>),
}

impl Playing {
    /// One of its settings, or of a node in it.
    pub fn setting(&mut self, inside: Option<usize>, setting: usize) -> Option<&mut Moving> {
        match (inside, &mut self.does) {
            (None, _) => self.settings.get_mut(setting),
            (Some(node), Does::Holds(holds)) => holds.setting(node, setting),
            (Some(node), Does::GoesOn(Some(parts))) => {
                let shared = parts.inside.get_mut(node)?.settings.get_mut(setting)?;
                Some(&mut shared.moving)
            }
            _ => None,
        }
    }
}

impl Ready {
    /// `rate` is samples a second, from 8,000 to 384,000. A mistake in the plan is refused, and says which node it is.
    pub fn new(plan: Plan, rate: u32) -> Result<Ready, String> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(format!(
                "It can't play {rate} samples a second. It takes 8,000 to 384,000."
            ));
        }
        let (mut ready, described) = Ready::after(plan, rate, &mut Described::default(), &[])?;
        ready.described = Some(described);
        Ok(ready)
    }

    /// The same for a plan that takes over from `before`. What's in both goes on, so it isn't made again. What's only in the
    /// one before is in here too, until it has rung out. Those in `anew` are made again as well, and
    /// so is the box that one of them is in.
    pub(crate) fn after(
        plan: Plan,
        rate: u32,
        before: &mut Described,
        anew: &[NodeId],
    ) -> Result<(Ready, Described), String> {
        let samples = SampleRate(rate as f32);
        let Plan {
            time,
            tracks,
            cables,
            heard,
        } = plan;
        let cables = without_off(&tracks, cables, heard);
        let (mut nodes, mut scores, mut loud) = (vec![], vec![], vec![]);
        let times = Times::new(&tracks.iter().map(|track| track.loud).collect::<Vec<_>>());
        for track in tracks {
            loud.extend(track.loud);
            nodes.push(track.nodes);
            scores.push(Score::new(track.plays)?.over_before(track.over));
        }
        scores.push(Score::default());
        {
            // Before anything else, because the rest takes for granted that no id is there twice.
            let all = nodes.iter().flatten();
            let ids = all.flat_map(|node| [node].into_iter().chain(&node.holds));
            by_id(ids)?;
        }
        let mut joined = before.join(nodes, &cables, anew);
        let nodes = &joined.nodes;
        let place = by_id(&nodes.all[..joined.leaving])?;
        check_boxes(nodes)?;
        let ends = cables.iter().map(|cable| check(cable, nodes, &place));
        let ends: Vec<(usize, usize)> = ends.collect::<Result<_, _>>()?;
        let heard = *(place.get(&heard)).ok_or(format!("there's no node {} to hear", heard.0))?;
        can_be_heard(nodes, heard)?;
        let loud = loud.into_iter().map(|id| {
            let at = *(place.get(&id)).ok_or(format!("there's no node {} to hear", id.0))?;
            can_be_heard(nodes, at)?;
            Ok((id, at))
        });
        let loud: Vec<(NodeId, usize)> = loud.collect::<Result<_, String>>()?;

        let mut wiring = Wiring::new(&mut joined, &cables, &ends, heard, before, samples)?;
        let nodes = &joined.nodes;
        let mut latenesses = wiring.late.clone();
        latenesses.sort_unstable();
        latenesses.dedup();
        let late = wiring.late[heard] + wiring.delays[heard];
        let (gates, order) = (std::mem::take(&mut wiring.gates), wiring.order.clone());
        let (asked, had) = (wiring.asked, std::mem::take(&mut wiring.had));
        let count = nodes.all.len();
        // Where each node that goes on is among those that play now.
        let was = |at: usize| Some(before.each[joined.was[at]?].at);
        let was = (0..count).map(was).collect();
        let (mut fades, mut tails) = (vec![], vec![]);
        for (i, (fade, late, cut)) in std::mem::take(&mut wiring.fades).into_iter().enumerate() {
            let way = match (fade.opens, fade.at_once) {
                (true, true) => Gate::opens_at_once,
                (true, false) => Gate::opens,
                (false, _) => Gate::shuts,
            };
            fades.push(Fade {
                serial: fade.serial,
                gate: way(samples).before(late),
                tail: cut.map(|_| Stereo::SILENCE),
                told: false,
            });
            if let Some((from, wait)) = cut
                && let Some(from) = joined.was[from]
            {
                tails.push((i, before.each[from].at, wait));
            }
        }
        let shifts = std::mem::take(&mut wiring.shifts).into_iter();
        let shifts = shifts.map(|(of, goal)| Shift::new(of.serial, of.from, goal, samples));
        let shifts = shifts.collect();
        // What set each of them in the plan before.
        let sets = (0..count).map(|at| {
            let was = joined.was[at]?;
            Some(before.nodes.all[was].set.clone())
        });
        let sets = sets.collect();
        let Joined {
            nodes,
            mut each,
            played,
            ..
        } = joined;
        let mut make = Make {
            nodes: nodes.all.iter().cloned().map(Some).collect(),
            tracks: nodes.tracks.clone(),
            was,
            known: each.clone(),
            latenesses,
            wiring,
            sets,
            rate: samples,
            outs: Vec::with_capacity(count),
            readings: vec![],
            most: [0; 3],
            chokes: vec![],
        };
        make.chokes = make.chokes()?;
        let made: Vec<_> = (order.iter().map(|&at| make.playing(at))).collect::<Result<_, _>>()?;
        for (i, &at) in order.iter().enumerate() {
            each[at].at = i;
            each[at].room = make.known[at].room;
        }
        let mut places = vec![0; count];
        for inside in &make.wiring.inside {
            for (place, &node) in inside.iter().enumerate() {
                places[node] = place;
            }
        }
        let counts: Vec<_> = scores.iter().map(Score::counts).collect();
        let other_clock = |track: &usize| {
            let was = played[*track].and_then(|was| before.counts[was]);
            was.is_some_and(|was| counts[*track].is_some_and(|now| now != was))
        };
        let other_clock = (0..played.len()).filter(other_clock).collect();
        let described = Described {
            counts,
            places,
            nodes,
            each,
            late: std::mem::take(&mut make.wiring.late),
            reach: std::mem::take(&mut make.wiring.reach),
            lines: std::mem::take(&mut make.wiring.lines),
            serial: before.serial,
        };
        let level = |(id, at): (NodeId, usize)| Level::new(id, made[described.each[at].at].out);
        let ready = Ready {
            levels: loud.into_iter().map(level).collect(),
            readings: make.readings.into(),
            times,
            time,
            rate,
            late,
            scores,
            played,
            other_clock,
            heard: std::mem::take(&mut make.wiring.heard),
            nodes: made,
            outs: make.outs,
            latenesses: make.latenesses,
            gates,
            asked,
            had,
            says_shut: false,
            fades,
            shifts,
            tails,
            most: make.most,
            count,
            chokes: make.chokes,
            described: None,
        };
        Ok((ready, described))
    }

    /// How many samples later than written everything is heard, because of nodes that delay the sound.
    pub fn late(&self) -> usize {
        self.late
    }

    /// The same with these cables shut, and every other one open: all of them that take no sound from one track to another.
    /// A player that's made of it begins like that, with no fade. One that isn't such a cable of this plan is left out: no
    /// sound comes by it anyway.
    pub fn with_shut(mut self, shut: &[CableId]) -> Ready {
        self.says(shut);
        self
    }

    pub(crate) fn says(&mut self, shut: &[CableId]) {
        self.says_shut = true;
        for (id, gate) in &mut self.gates[..self.asked] {
            gate.says(shut.contains(id));
        }
    }

    /// The gate of a cable that can be asked to shut.
    pub(crate) fn gate(&mut self, cable: CableId) -> Option<&mut Gate> {
        let asked = &mut self.gates[..self.asked];
        let at = asked.binary_search_by_key(&cable, |(id, _)| *id).ok()?;
        Some(&mut asked[at].1)
    }

    /// The notes that sound on a track from one tick to before another, in the order they begin. The first track is 0. One
    /// that began before that is there from the first tick on, and one that goes on after it is as long as it is.
    pub fn notes(&self, track: usize, from: Ticks, to: Ticks) -> Vec<Note> {
        let scores = self.scores.get(track);
        scores.map_or(vec![], |score| score.notes(from, to))
    }

    /// Which of `outs` this node gives, and how many samples late.
    pub(crate) fn gives(&self, node: NodeId) -> Result<(usize, usize), String> {
        let described = self.described.as_ref().ok_or("it's playing already")?;
        let nodes = &described.nodes;
        let at = nodes.all.iter().position(|n| n.id == node);
        let at = at.ok_or_else(|| format!("there's no node {} to hear", node.0))?;
        can_be_heard(nodes, at)?;
        let node = &self.nodes[described.each[at].at];
        Ok((node.out, node.late))
    }
}

fn can_be_heard(nodes: &Nodes, at: usize) -> Result<(), String> {
    let node = &nodes.all[at];
    if nodes.boxes[at].is_some() {
        let name = name(node);
        return Err(format!("{name} is in a Notes box, so hear the box instead"));
    }
    if node.is.gives != Gives::Sound {
        return Err(format!("{} gives no sound to hear", name(node)));
    }
    Ok(())
}

/// Makes the nodes, one after another.
struct Make {
    /// Those that haven't been made yet.
    nodes: Vec<Option<Node>>,
    tracks: Vec<usize>,
    /// Which of those that play now each goes on from.
    was: Vec<Option<usize>>,
    known: Vec<Known>,
    /// What set each of those.
    sets: Vec<Option<Vec<(&'static str, Set)>>>,
    latenesses: Vec<usize>,
    wiring: Wiring,
    rate: SampleRate,
    outs: Vec<Out>,
    readings: Vec<Reading>,
    most: [usize; 3],
    chokes: Vec<Chokes>,
}

impl Make {
    /// The boxes with choke groups. One that's off plays nothing, so it chokes nothing.
    fn chokes(&self) -> Result<Vec<Chokes>, String> {
        let mut all = vec![];
        for (at, node) in self.nodes.iter().enumerate() {
            // One that leaves plays no new notes either.
            let plays = |n: &&Node| n.is.holds_nodes && n.on && !self.known[at].leaves;
            let Some(node) = node.as_ref().filter(plays) else {
                continue;
            };
            let groups = groups(node)?;
            if groups == [0; 128] {
                continue;
            }
            let settings = settings(node, &self.wiring.wires[at], self.rate)?.into_iter();
            let settings = settings.map(|(moving, _)| moving).collect();
            if let Some((lowest, highest)) = range(&Own::new(node.is)?, settings) {
                all.push(Chokes {
                    of: self.wiring.order.iter().position(|&i| i == at).unwrap_or(0),
                    track: self.tracks[at],
                    groups,
                    lowest,
                    highest,
                    place: self.place(at),
                });
            }
        }
        Ok(all)
    }

    /// The nodes in a box that make sound and take none in, and whose sound leaves it.
    fn sources(&self, at: usize) -> Vec<bool> {
        let inside = &self.wiring.inside[at];
        let from = |to: usize, inside: bool| {
            let wires = self.wiring.wires[to].iter();
            wires.filter(move |w| w.inside == inside && w.into == Goes::Sound)
        };
        let mut leaves = vec![false; inside.len()];
        // A box's cable counts what's in it in the order it runs. So from the last to the first, each knows by then.
        from(at, true).for_each(|w| leaves[w.comes.from] = true);
        for (i, &node) in inside.iter().enumerate().rev() {
            if leaves[i] {
                from(node, true).for_each(|w| leaves[w.comes.from] = true);
            }
        }
        for (i, &node) in inside.iter().enumerate() {
            let takes = |node: &Node| node.is.takes(Input::Sound);
            leaves[i] &= !self.nodes[node].as_ref().is_some_and(takes);
        }
        leaves
    }

    fn take(&mut self, at: usize) -> Result<Node, String> {
        let node = self.nodes[at].take().ok_or("a node is in order twice")?;
        let values = node.list.iter().map(|entry| entry.values.len()).sum();
        let sizes = [node.is.settings.len(), values, node.list.len()];
        for (most, size) in self.most.iter_mut().zip(sizes) {
            *most = size.max(*most);
        }
        Ok(node)
    }

    /// Which of the latenesses it runs at.
    fn place(&self, at: usize) -> usize {
        let late = self.wiring.late[at];
        self.latenesses.partition_point(|&l| l < late)
    }

    /// Room for what a node gives to the player.
    fn out(&mut self, node: &Node, at: usize) {
        let wait = self.wiring.longest_wait[at];
        self.outs.push(Out::new(node.is.gives, wait));
    }

    /// A place for the numbers it shows, and for the settings that a cable moves. What only rings has none: its id can be another
    /// one's by now.
    fn reads(&mut self, node: &Node, at: usize, moved: &[usize]) -> Option<usize> {
        if node.is.shows.is_empty() && moved.is_empty() || self.known[at].leaves {
            return None;
        }
        self.readings.push(Reading::new(node.id, node.is, moved));
        Some(self.readings.len() - 1)
    }

    /// One node, or a box with everything in it.
    fn playing(&mut self, at: usize) -> Result<Playing, String> {
        let node = self.take(at)?;
        let out = self.outs.len();
        self.out(&node, at);
        let wires = &self.wiring.wires[at];
        let mut settings = settings(&node, wires, self.rate)?;
        compare(&mut settings, &node, &self.sets[at]);
        let settings: Vec<_> = settings.into_iter().map(|(moving, _)| moving).collect();
        let [sounds, triggers] = [Goes::Sound, Goes::Trigger].map(|into| comes(wires, into, false));
        let (sounds, back) = split(sounds);
        let behind = behind(&back, self.wiring.reach[at], self.rate);
        let (place, seed) = (self.place(at), seed(node.id));
        let was = self.was[at];
        let mut newest = None;
        let does = if node.is.holds_nodes {
            let most = settings[Own::new(node.is)?.voices].most();
            let keys = groups(&node)?;
            let on_track = |i: &usize| self.chokes[*i].track == self.tracks[at];
            // Nothing can choke its voices when none of its own keys has a group.
            let any = keys.iter().any(|group| *group > 0);
            let beside: Vec<_> = (0..self.chokes.len())
                .filter(|i| any && on_track(i))
                .collect();
            let parts = Parts {
                is: node.is,
                seed,
                place,
                inside: vec![],
                exits: comes(wires, Goes::Sound, true),
                late: self.wiring.delays[at] / BLOCK,
                leaves: vec![],
                most: most.round() as usize,
                keys,
                ticks: Vec::with_capacity(if beside.is_empty() { 0 } else { TICKS }),
                beside,
                rings: self.known[at].leaves,
            };
            // As many as there's room for: a box is made in groups of voices.
            self.known[at].room = self.known[at].room.max(room_for(parts.most) as f32);
            let parts = self.holds(at, parts)?;
            match was {
                Some(_) => Does::GoesOn(Some(Box::new(parts))),
                None => Does::Holds(Box::new(NotesBox::new(parts, self.rate)?)),
            }
        } else if was.is_some() {
            Does::GoesOn(None)
        } else {
            newest = node.is.takes(Input::Notes).then(Newest::default);
            Does::Runs((node.is.one)(self.rate))
        };
        let moved = settings.iter().enumerate();
        let moved = moved.filter_map(|(i, moving)| moving.has_movers().then_some(i));
        let reads = self.reads(&node, at, &moved.collect::<Vec<_>>());
        Ok(Playing {
            does,
            was,
            leaves: self.known[at].leaves,
            serial: self.known[at].serial,
            track: self.tracks[at],
            id: node.id,
            on: node.on,
            round: Round::new(node.is, self.rate),
            place,
            out,
            late: self.wiring.late[at] + self.wiring.delays[at],
            sounds,
            back,
            behind,
            time: (node.is.settings.iter()).position(|s| node.is.late_on_purpose && s.id == "time"),
            triggers,
            settings,
            list: node.list,
            reads,
            newest,
            seed,
            first: true,
            told: false,
        })
    }

    /// Adds the nodes in a box to what it's made from.
    fn holds(&mut self, at: usize, mut parts: Parts) -> Result<Parts, String> {
        let sources = self.sources(at);
        for (i, inside) in self.wiring.inside[at].clone().into_iter().enumerate() {
            let node = self.take(inside)?;
            if self.wiring.leaves[inside] {
                parts.leaves.push(i);
                self.out(&node, inside);
            }
            let wires = &self.wiring.wires[inside];
            let mut shared = settings(&node, wires, self.rate)?;
            compare(&mut shared, &node, &self.sets[inside]);
            let moved = shared.iter().enumerate().filter_map(|(i, (moving, by))| {
                (moving.has_movers() || !by.is_empty()).then_some(i)
            });
            let moved: Vec<_> = moved.collect();
            let reads = self.reads(&node, inside, &moved);
            let wires = &self.wiring.wires[inside];
            let shared = shared.into_iter();
            let (own, back) = split(comes(wires, Goes::Sound, true));
            parts.inside.push(Inside {
                is: node.is,
                id: node.id,
                on: node.on,
                seed: seed(node.id),
                place: self.place(inside),
                late: (self.wiring.late[inside] - self.wiring.late[at]) / BLOCK,
                source: sources[i],
                sounds: [comes(wires, Goes::Sound, false), own],
                back,
                reach: self.wiring.reach[inside],
                triggers: [false, true].map(|inside| comes(wires, Goes::Trigger, inside)),
                settings: shared.map(|(moving, by)| Shared::new(moving, by)).collect(),
                list: node.list,
                reads,
                longest_wait: self.wiring.longest_inside[inside],
            });
        }
        Ok(parts)
    }
}

/// Where a node's random numbers come from.
fn seed(id: NodeId) -> u32 {
    mix(id.0 as u32, (id.0 >> 32) as u32)
}

/// What comes in, from outside its box or from within.
fn comes(wires: &[Wire], into: Goes, inside: bool) -> Vec<Comes> {
    let these = (wires.iter()).filter(|w| w.into == into && w.inside == inside);
    these.map(|w| w.comes).collect()
}

/// Those that are read now, and those that come round and are read a block late.
fn split(sounds: Vec<Comes>) -> (Vec<Comes>, Vec<Comes>) {
    let round = |comes: &Comes| comes.back || comes.turned == Turned::Opens;
    let (back, now) = sounds.into_iter().partition(round);
    (now, back)
}

/// What keeps what comes by these in time, if there are any.
pub(crate) fn behind<const V: usize>(
    back: &[Comes],
    reach: usize,
    rate: SampleRate,
) -> Option<Box<Behind<V>>> {
    let ways = back.iter().map(|comes| behind::Way {
        serial: comes.round,
        goal: comes.behind,
        opens: comes.turned == Turned::Opens,
    });
    (!back.is_empty()).then(|| Box::new(Behind::new(ways, reach, rate.0)))
}

/// How a message calls a node.
pub(crate) fn name(node: &Node) -> String {
    format!("{} (node {})", node.is.name, node.id.0)
}

fn by_id<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> Result<HashMap<NodeId, usize>, String> {
    let mut place = HashMap::new();
    for (i, node) in nodes.into_iter().enumerate() {
        if place.insert(node.id, i).is_some() {
            return Err(format!("two nodes have the id {}", node.id.0));
        }
    }
    Ok(place)
}

/// Where a cable comes from and goes, if it can.
fn check(
    cable: &Cable,
    nodes: &Nodes,
    place: &HashMap<NodeId, usize>,
) -> Result<(usize, usize), String> {
    let find = |id: NodeId| {
        let found = place.get(&id).copied();
        found.ok_or(format!(
            "cable {} is on node {}, which isn't there",
            cable.id.0, id.0
        ))
    };
    let (from, to) = (find(cable.from)?, find(cable.to)?);
    let (gives, takes) = (&nodes.all[from], &nodes.all[to]);
    let sound = gives.is.gives == Gives::Sound;
    if sound && nodes.exits((from, to), cable.into) {
        return Ok((from, to));
    }
    if sound && nodes.boxes[from].is_some() && nodes.boxes[from] != nodes.boxes[to] {
        return Err(format!(
            "{} is in a Notes box, so its sound can only leave through that box",
            name(gives)
        ));
    }
    let into = |input: Input| {
        if !takes.is.takes(input) {
            return Err(format!("{} takes no {input:?}", name(takes)));
        }
        if !sound {
            let (gives, takes) = (name(gives), name(takes));
            return Err(format!(
                "{gives} gives no sound, so it can't go into {takes} as {input:?}"
            ));
        }
        Ok((from, to))
    };
    match cable.into {
        Goes::Sound => into(Input::Sound),
        Goes::Trigger => into(Input::Trigger),
        Goes::Setting(id, amount) => {
            let setting = setting(takes, id)?;
            if !setting.amount(amount).is_some_and(f32::is_finite) {
                return Err(format!("{}: {id} can't be moved by {amount}", name(takes)));
            }
            if sound && !setting.fast {
                return Err(format!("{}: a sound can't move {id}", name(takes)));
            }
            Ok((from, to))
        }
    }
}

fn setting(node: &Node, id: &str) -> Result<&'static Setting, String> {
    (node.is.setting(id)).ok_or_else(|| format!("{} has no setting \"{id}\"", name(node)))
}

/// What each setting is, with the cables that move it from outside its box, and then those from within.
fn settings(
    node: &Node,
    wires: &[Wire],
    rate: SampleRate,
) -> Result<Vec<(Moving, Vec<Mover>)>, String> {
    let mut set: Vec<Set> = (node.is.settings.iter())
        .map(|s| match s.unit {
            Unit::Sample => Set::Sample(None),
            _ => Set::Still(s.start),
        })
        .collect();
    for (id, by) in &node.set {
        let setting = setting(node, id)?;
        check_set(setting, by).map_err(|wrong| format!("{}: {wrong}", name(node)))?;
        if let Some(at) = node.is.settings.iter().position(|s| s.id == *id) {
            set[at] = by.clone();
        }
    }
    check_list(node)?;
    let movers = |setting: &Setting, inside: bool| -> Vec<Mover> {
        let mover = |wire: &Wire| {
            let Goes::Setting(id, amount) = wire.into else {
                return None;
            };
            (id == setting.id && wire.inside == inside).then_some(Mover {
                from: wire.comes.from,
                source: wire.source,
                wait: wire.comes.wait,
                amount: setting.amount(amount)?,
                leads_back: wire.comes.leads_back,
                fast: setting.fast && wire.every,
            })
        };
        wires.iter().filter_map(mover).collect()
    };
    let settings = (node.is.settings.iter().zip(set)).map(|(setting, set)| {
        let moving = Moving::new(setting, set, movers(setting, false), rate);
        (moving, movers(setting, true))
    });
    Ok(settings.collect())
}

/// Notes which settings are set as they were in the plan before. `was` is what set them there.
fn compare(
    settings: &mut [(Moving, Vec<Mover>)],
    node: &Node,
    was: &Option<Vec<(&'static str, Set)>>,
) {
    let Some(was) = was else {
        return;
    };
    for (moving, _) in settings {
        let start = Set::Still(moving.of.start);
        let find = |all: &[(&str, Set)]| {
            let set = all.iter().rfind(|(id, _)| *id == moving.of.id);
            set.map_or(start.clone(), |(_, set)| set.clone())
        };
        if same_set(&find(was), &find(&node.set)) {
            moving.stays();
        }
    }
}

fn same_set(was: &Set, now: &Set) -> bool {
    match (was, now) {
        (Set::Still(was), Set::Still(now)) => was == now,
        (Set::Curve(was), Set::Curve(now)) => {
            let place = |p: &CurvePattern| (p.counts, p.from, p.to, p.round, p.into);
            let same = |a: &Arc<[Point]>, b: &Arc<[Point]>| Arc::ptr_eq(a, b) || a == b;
            let mut patterns = was.patterns.iter().zip(&now.patterns);
            same(&was.points, &now.points)
                && was.patterns.len() == now.patterns.len()
                && patterns.all(|(a, b)| place(a) == place(b) && same(&a.points, &b.points))
        }
        (Set::Sample(Some(was)), Set::Sample(Some(now))) => Arc::ptr_eq(was, now),
        (Set::Sample(None), Set::Sample(None)) => true,
        _ => false,
    }
}

/// Only a Notes box holds nodes, and only nodes that can run once for each note.
fn check_boxes(nodes: &Nodes) -> Result<(), String> {
    for (node, is_in) in nodes.all.iter().zip(&nodes.boxes) {
        let Some(is_in) = is_in.map(|i| &nodes.all[i]) else {
            continue;
        };
        if !is_in.is.holds_nodes {
            return Err(format!("{} can't hold other nodes", name(is_in)));
        }
        if node.is.runs == Runs::Once || !node.holds.is_empty() {
            return Err(format!("{} can't go inside a Notes box", name(node)));
        }
    }
    Ok(())
}

fn check_set(setting: &Setting, by: &Set) -> Result<(), String> {
    let id = setting.id;
    match by {
        Set::Sample(_) if setting.unit == Unit::Sample => Ok(()),
        Set::Sample(_) => Err(format!("{id} isn't a sample")),
        Set::Still(x) => setting.check(*x),
        Set::Curve(curve) => curve::check(setting, curve),
    }
}

fn check_list(node: &Node) -> Result<(), String> {
    let each = node.is.list.as_ref().map_or(&[][..], |list| list.each);
    for entry in &node.list {
        let wrong = |what: String| Err(format!("{}, entry {}: {what}", name(node), entry.id));
        if entry.values.len() != each.len() || each.is_empty() {
            return wrong(format!(
                "it has {} values, not {}",
                entry.values.len(),
                each.len()
            ));
        }
        for (setting, value) in each.iter().zip(&entry.values) {
            let right = match (setting.unit, value) {
                (Unit::Sample, EntryValue::Sample(_)) | (Unit::Text, EntryValue::Text(_)) => Ok(()),
                (_, EntryValue::Number(x)) => setting.check(*x),
                _ => Err(format!("{} is another kind of value", setting.id)),
            };
            if let Err(what) = right {
                return wrong(what);
            }
        }
    }
    Ok(())
}

/// A Delay that's off holds nothing up, so nothing may go round through it. The way back is opened where everything else is
/// still heard: every source that led to the speakers still does, and whatever got sound still gets some.
fn without_off(tracks: &[crate::plan::Track], mut cables: Vec<Cable>, heard: NodeId) -> Vec<Cable> {
    let all = tracks.iter().flat_map(|track| &track.nodes);
    let all = all.flat_map(|node| [node].into_iter().chain(&node.holds));
    let off = all.clone().filter(|n| !n.on && n.is.late_on_purpose);
    let mut off: Vec<_> = off.map(|n| n.id).collect();
    if off.is_empty() {
        return cables;
    }
    // By their numbers, so it doesn't hang on the order in which the plan has them.
    off.sort();
    let sources = all.filter(|n| n.is.gives == Gives::Sound && !n.is.takes(Input::Sound));
    let sources: Vec<_> = sources.map(|n| n.id).collect();
    let mut ways = Ways::new(&cables);
    for off in off {
        while let Some(mut round) = ways.round(off) {
            let (far, fed) = (ways.reached(&[heard], false), ways.reached(&sources, true));
            let led = |far: &HashMap<NodeId, usize>| {
                let led = sources.iter().filter(|source| far.contains_key(source));
                led.count()
            };
            // The nearest to the speakers first.
            let from = |i: usize| far.get(&cables[i].from).copied().unwrap_or(usize::MAX);
            round.sort_by_key(|&i| (from(i), cables[i].id));
            let does = round.iter().copied().find(|&i| {
                ways.gone[i] = true;
                let does = led(&ways.reached(&[heard], false)) == led(&far)
                    && ways.reached(&sources, true).len() == fed.len();
                ways.gone[i] = false;
                does
            });
            // The nearest is on nobody's shortest way there, so without it every source is heard at least.
            ways.gone[does.unwrap_or(round[0])] = true;
        }
    }
    let mut gone = ways.gone.into_iter();
    cables.retain(|_| !gone.next().unwrap_or(false));
    cables
}

/// Where the sound can go by a plan's cables.
struct Ways<'a> {
    cables: &'a [Cable],
    leaving: HashMap<NodeId, Vec<usize>>,
    into: HashMap<NodeId, Vec<usize>>,
    /// These are taken out.
    gone: Vec<bool>,
}

impl<'a> Ways<'a> {
    fn new(cables: &'a [Cable]) -> Self {
        let mut order: Vec<usize> = (0..cables.len()).collect();
        order.sort_by_key(|&i| cables[i].id);
        let (mut leaving, mut into) = (HashMap::new(), HashMap::new());
        for i in order {
            let Cable { from, to, .. } = cables[i];
            leaving.entry(from).or_insert_with(Vec::new).push(i);
            into.entry(to).or_insert_with(Vec::new).push(i);
        }
        Ways {
            cables,
            leaving,
            into,
            gone: vec![false; cables.len()],
        }
    }

    /// The shortest way from this node back to itself, through settings and triggers too.
    fn round(&self, node: NodeId) -> Option<Vec<usize>> {
        let mut came: HashMap<NodeId, usize> = HashMap::new();
        let mut left = VecDeque::from([node]);
        while let Some(at) = left.pop_front() {
            let next = self.leaving.get(&at).into_iter().flatten();
            for &i in next.filter(|&&i| !self.gone[i]) {
                let to = self.cables[i].to;
                if let Vacant(new) = came.entry(to) {
                    new.insert(i);
                    left.push_back(to);
                }
            }
            if let Some(&last) = came.get(&node) {
                let mut way = vec![last];
                let mut at = self.cables[last].from;
                while at != node {
                    way.push(came[&at]);
                    at = self.cables[came[&at]].from;
                }
                return Some(way);
            }
        }
        None
    }

    /// What sound gets to from these, or with `on` false where it comes from to get there, and by how many cables.
    fn reached(&self, from: &[NodeId], on: bool) -> HashMap<NodeId, usize> {
        let mut far: HashMap<_, _> = from.iter().map(|id| (*id, 0)).collect();
        let mut left: VecDeque<_> = from.iter().copied().collect();
        while let Some(at) = left.pop_front() {
            let next = far[&at] + 1;
            let ways = if on { &self.leaving } else { &self.into };
            for &i in ways.get(&at).into_iter().flatten() {
                let cable = &self.cables[i];
                let to = if on { cable.to } else { cable.from };
                if self.gone[i] || cable.into != Goes::Sound {
                    continue;
                }
                if let Vacant(new) = far.entry(to) {
                    new.insert(next);
                    left.push_back(to);
                }
            }
        }
        far
    }
}
