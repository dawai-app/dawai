//! Makes a plan ready to play. Everything is reserved, worked out and checked here, so that playing does none of it.
use crate::curve;
use crate::gate::{Fade, Gate};
use crate::newest::Newest;
use crate::notes_box::chokes::{Chokes, groups, range};
use crate::notes_box::{Inside, NotesBox, Own, Parts, Shared};
use crate::out::Out;
use crate::plan::{Cable, CableId, Entry, EntryValue, Goes, Node, NodeId, Plan, Set};
use crate::round::Round;
use crate::score::Score;
use crate::settings::{Mover, Moving};
use crate::wiring::{Comes, Nodes, Wire, Wiring};
use kit::describe::{Gives, Input, Runs, Setting, Unit};
use kit::engine::{Runner, mix};
use kit::{BLOCK, SampleRate};
use std::collections::HashMap;
use std::sync::Arc;
use time::TimeMap;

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
    /// Which of `outs` goes to the speakers, and how late its sound is.
    pub(crate) heard: usize,
    pub(crate) late: usize,
    /// The cables that can be shut while it plays, in the order of their ids.
    pub(crate) gates: Vec<(CableId, Gate)>,
    /// The cables that this plan brings to one that's playing, or takes from it.
    pub(crate) fades: Vec<Fade>,
    /// The most settings any node has, and the most values and entries in any list.
    pub(crate) most: [usize; 3],
    /// How many nodes there are, those in boxes too.
    pub(crate) count: usize,
    /// Every Notes box with choke groups.
    pub(crate) chokes: Vec<Chokes>,
}

/// A node that's ready to play.
pub(crate) struct Playing {
    pub does: Does,
    pub id: NodeId,
    pub on: bool,
    /// What it does while it's off, or once it has failed.
    pub round: Round<1>,
    pub place: usize,
    /// Where what it gives goes. Controls that leave a box come right after what the box gives.
    pub out: usize,
    pub sounds: Vec<Comes>,
    pub triggers: Vec<Comes>,
    pub settings: Vec<Moving>,
    pub list: Vec<Entry>,
    /// The note it hears, if it takes notes.
    pub newest: Option<Newest>,
    /// Where its random numbers come from.
    pub seed: u32,
}

pub(crate) enum Does {
    Runs(Box<dyn Runner<1>>),
    Holds(Box<NotesBox>),
}

impl Ready {
    /// `rate` is samples a second, from 8,000 to 384,000. A mistake in the plan is refused, and says which node it is.
    pub fn new(plan: Plan, rate: u32) -> Result<Ready, String> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(format!(
                "It can't play {rate} samples a second. It takes 8,000 to 384,000."
            ));
        }
        let samples = SampleRate(rate as f32);
        let Plan {
            time,
            tracks,
            cables,
            heard,
        } = plan;
        let (mut nodes, mut scores) = (vec![], vec![]);
        for track in tracks {
            nodes.push(track.nodes);
            scores.push(Arc::new(Score::new(track.plays)?));
        }
        let nodes = Nodes::new(nodes);
        let place = by_id(&nodes.all)?;
        check_boxes(&nodes)?;
        let ends = cables.iter().map(|cable| check(cable, &nodes, &place));
        let ends: Vec<(usize, usize)> = ends.collect::<Result<_, _>>()?;
        let heard = *(place.get(&heard)).ok_or(format!("there's no node {} to hear", heard.0))?;
        let node = &nodes.all[heard];
        if nodes.boxes[heard].is_some() {
            let name = name(node);
            return Err(format!("{name} is in a Notes box, so hear the box instead"));
        }
        if node.is.gives != Gives::Sound {
            return Err(format!("{} gives no sound to hear", name(node)));
        }

        let mut wiring = Wiring::new(&nodes, &cables, &ends, samples)?;
        let mut latenesses = wiring.late.clone();
        latenesses.sort_unstable();
        latenesses.dedup();
        let late = wiring.late[heard] + wiring.delays[heard];
        let (gates, order) = (std::mem::take(&mut wiring.gates), wiring.order.clone());
        let count = nodes.all.len();
        let mut make = Make {
            nodes: nodes.all.into_iter().map(Some).collect(),
            tracks: nodes.tracks,
            scores,
            latenesses,
            wiring,
            rate: samples,
            outs: Vec::with_capacity(count),
            most: [0; 3],
            chokes: vec![],
        };
        make.chokes = make.chokes()?;
        let made: Vec<_> = (order.iter().map(|&at| make.playing(at))).collect::<Result<_, _>>()?;
        let heard = order.iter().position(|&at| at == heard);
        Ok(Ready {
            time,
            rate,
            late,
            heard: heard.map_or(0, |at| made[at].out),
            nodes: made,
            outs: make.outs,
            latenesses: make.latenesses,
            gates,
            fades: vec![],
            most: make.most,
            count,
            chokes: make.chokes,
        })
    }

    /// How many samples later than written everything is heard, because of nodes that delay the sound.
    pub fn late(&self) -> usize {
        self.late
    }
}

/// Makes the nodes, one after another.
struct Make {
    /// Those that haven't been made yet.
    nodes: Vec<Option<Node>>,
    tracks: Vec<usize>,
    scores: Vec<Arc<Score>>,
    latenesses: Vec<usize>,
    wiring: Wiring,
    rate: SampleRate,
    outs: Vec<Out>,
    most: [usize; 3],
    chokes: Vec<Chokes>,
}

impl Make {
    /// The boxes with choke groups. One that's off plays nothing, so it chokes nothing.
    fn chokes(&self) -> Result<Vec<Chokes>, String> {
        let mut all = vec![];
        for (at, node) in self.nodes.iter().enumerate() {
            let Some(node) = node.as_ref().filter(|n| n.is.holds_nodes && n.on) else {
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

    /// One node, or a box with everything in it.
    fn playing(&mut self, at: usize) -> Result<Playing, String> {
        let node = self.take(at)?;
        let out = self.outs.len();
        self.out(&node, at);
        let wires = &self.wiring.wires[at];
        let settings = settings(&node, wires, self.rate)?;
        let settings: Vec<_> = settings.into_iter().map(|(moving, _)| moving).collect();
        let [sounds, triggers] = [Goes::Sound, Goes::Trigger].map(|into| comes(wires, into, false));
        let (place, seed) = (self.place(at), seed(node.id));
        let score = self.scores[self.tracks[at]].clone();
        let mut newest = None;
        let does = if node.is.holds_nodes {
            let most = settings[Own::new(node.is)?.voices].most();
            let keys = groups(&node)?;
            let parts = Parts {
                is: node.is,
                seed,
                place,
                score,
                inside: vec![],
                exits: comes(wires, Goes::Sound, true),
                late: self.wiring.delays[at] / BLOCK,
                leaves: vec![],
                most: most.round() as usize,
                keys,
                beside: {
                    let on_track = |i: &usize| self.chokes[*i].track == self.tracks[at];
                    // Nothing can choke its voices when none of its own keys has a group.
                    let any = keys.iter().any(|group| *group > 0);
                    (0..self.chokes.len())
                        .filter(|i| any && on_track(i))
                        .collect()
                },
            };
            Does::Holds(Box::new(self.holds(at, parts)?))
        } else {
            newest = node.is.takes(Input::Notes).then(|| Newest::new(score));
            Does::Runs((node.is.one)(self.rate))
        };
        Ok(Playing {
            does,
            id: node.id,
            on: node.on,
            round: Round::new(node.is, self.rate),
            place,
            out,
            sounds,
            triggers,
            settings,
            list: node.list,
            newest,
            seed,
        })
    }

    /// The nodes in a box, and the box around them.
    fn holds(&mut self, at: usize, mut parts: Parts) -> Result<NotesBox, String> {
        let sources = self.sources(at);
        for (i, inside) in self.wiring.inside[at].clone().into_iter().enumerate() {
            let node = self.take(inside)?;
            if self.wiring.leaves[inside] {
                parts.leaves.push(i);
                self.out(&node, inside);
            }
            let wires = &self.wiring.wires[inside];
            let shared = settings(&node, wires, self.rate)?.into_iter();
            parts.inside.push(Inside {
                is: node.is,
                id: node.id,
                on: node.on,
                seed: seed(node.id),
                place: self.place(inside),
                late: (self.wiring.late[inside] - self.wiring.late[at]) / BLOCK,
                source: sources[i],
                sounds: [false, true].map(|inside| comes(wires, Goes::Sound, inside)),
                triggers: [false, true].map(|inside| comes(wires, Goes::Trigger, inside)),
                settings: shared.map(|(moving, by)| Shared::new(moving, by)).collect(),
                list: node.list,
                longest_wait: self.wiring.longest_inside[inside],
            });
        }
        NotesBox::new(parts, self.rate)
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

/// How a message calls a node.
pub(crate) fn name(node: &Node) -> String {
    format!("{} (node {})", node.is.name, node.id.0)
}

fn by_id(nodes: &[Node]) -> Result<HashMap<NodeId, usize>, String> {
    let mut place = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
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
                wait: wire.comes.wait,
                amount: setting.amount(amount)?,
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
        Set::Sample(_) => Err(format!("{id} isn't a recording")),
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
