//! Where every cable goes, in which order nodes run, and how late each one is. A Notes box counts as one node among the
//! others, and has an order of its own inside.
use crate::gate::Gate;
use crate::joined::{Described, Fades, Joined, Line, Shifts};
use crate::order::{Knot, lateness, order};
use crate::plan::{Cable, CableId, Goes, Node, NodeId};
use crate::ready::name;
use kit::describe::Gives;
use kit::{BLOCK, SampleRate};

/// Every node of a plan in one list, a box right before the nodes in it.
#[derive(Default)]
pub(crate) struct Nodes {
    pub all: Vec<Node>,
    /// Which box each is in, and on which track.
    pub boxes: Vec<Option<usize>>,
    pub tracks: Vec<usize>,
}

/// Sound that comes in by one cable.
#[derive(Clone, Copy)]
pub(crate) struct Comes {
    /// Which of what's given, in the order it's made: the player's, or the box's for a cable within one.
    pub from: usize,
    pub wait: usize,
    /// Which gate it goes through, if it can be shut.
    pub gate: Option<usize>,
    /// Which of the fades it goes through, if another plan has just brought it or takes it away.
    pub fade: Option<usize>,
    /// Which of the shifts says how long it waits, if that's another time than in the plan before.
    pub shift: Option<usize>,
}

#[derive(Clone, Copy)]
pub(crate) struct Wire {
    pub comes: Comes,
    pub into: Goes,
    /// It stays within one box.
    pub inside: bool,
    /// It gives something for every sample.
    pub every: bool,
    /// Where it comes from. The same node has the same in the next plan.
    pub source: (u64, NodeId),
}

/// All of the lists that say nothing else are by a node's place in [`Nodes`].
pub(crate) struct Wiring {
    /// The nodes that aren't in a box, as they run.
    pub order: Vec<usize>,
    /// For a box, the nodes in it as they run.
    pub inside: Vec<Vec<usize>>,
    /// How many samples late each runs, and how much later than that its sound is.
    pub late: Vec<usize>,
    pub delays: Vec<usize>,
    /// What comes into each. For a box that includes the sounds that leave its voices.
    pub wires: Vec<Vec<Wire>>,
    /// How long anything outside its box, or in it, waits for what it gives.
    pub longest_wait: Vec<usize>,
    pub longest_inside: Vec<usize>,
    /// Whether something outside its box follows it.
    pub leaves: Vec<bool>,
    /// The sound cables between two tracks, in the order of their ids. After the first `asked` of them come those for what's
    /// left of a cable where it was, once it has gone elsewhere with its id. Nobody can ask those anything.
    pub gates: Vec<(CableId, Gate)>,
    pub asked: usize,
    /// Every cable, also those that only what leaves still has.
    pub lines: Vec<Line>,
    /// The fades, each with how late what it leads to runs. And for one whose cable is cut, which node it came from and how long
    /// it waited.
    pub fades: Vec<(Fades, usize, Option<(usize, usize)>)>,
    /// The cables that are on their way to another wait, each with that.
    pub shifts: Vec<(Shifts, usize)>,
    /// What goes to the speakers.
    pub heard: Vec<Comes>,
}

impl Nodes {
    pub fn new(tracks: Vec<Vec<Node>>) -> Self {
        let mut nodes = Nodes::default();
        for (track, all) in tracks.into_iter().enumerate() {
            for mut node in all {
                let holds = std::mem::take(&mut node.holds);
                let is_in = nodes.all.len();
                nodes.add(node, None, track);
                for node in holds {
                    nodes.add(node, Some(is_in), track);
                }
            }
        }
        nodes
    }

    pub fn add(&mut self, node: Node, is_in: Option<usize>, track: usize) {
        self.all.push(node);
        self.boxes.push(is_in);
        self.tracks.push(track);
    }

    /// The node itself, or the box it's in.
    pub fn outermost(&self, node: usize) -> usize {
        self.boxes[node].unwrap_or(node)
    }

    /// Whether a cable goes between two nodes in one box.
    fn within(&self, (from, to): (usize, usize)) -> bool {
        self.boxes[from].is_some() && self.boxes[from] == self.boxes[to]
    }

    /// Whether it's the sound that leaves a box's voices.
    pub fn exits(&self, (from, to): (usize, usize), into: Goes) -> bool {
        self.boxes[from] == Some(to) && into == Goes::Sound
    }

    /// Whether it stays in one box altogether.
    pub fn stays(&self, ends: (usize, usize), into: Goes) -> bool {
        self.within(ends) || self.exits(ends, into)
    }

    /// `first` is which node the first knot is.
    fn in_order(&self, knots: &[Knot], first: usize) -> Result<Vec<usize>, String> {
        order(knots).map_err(|round| {
            let names: Vec<_> = round.iter().map(|&i| name(&self.all[first + i])).collect();
            format!("the cables go round in a loop: {}", names.join(" > "))
        })
    }
}

impl Wiring {
    /// `ends` are where each of the plan's cables comes from and goes, and `heard` is the node for the speakers.
    pub fn new(
        joined: &mut Joined,
        cables: &[Cable],
        ends: &[(usize, usize)],
        heard: usize,
        before: &mut Described,
        rate: SampleRate,
    ) -> Result<Wiring, String> {
        let nodes = &joined.nodes;
        // First the plan alone, so that what leaves makes nothing in it later.
        let count = nodes.all.len();
        let own = |node: &Node| rate.samples(node.is.delays);
        let mut wiring = Wiring {
            order: vec![],
            inside: vec![vec![]; count],
            late: vec![0; count],
            delays: nodes.all.iter().map(own).collect(),
            wires: vec![vec![]; count],
            longest_wait: vec![0; count],
            longest_inside: vec![0; count],
            leaves: vec![false; count],
            gates: vec![],
            asked: 0,
            lines: vec![],
            fades: vec![],
            shifts: vec![],
            heard: vec![],
        };
        wiring.order_boxes(nodes, ends, 0..count)?;
        let outside = cables.iter().zip(ends);
        let outside = outside.filter(|(cable, ends)| !nodes.stays(**ends, cable.into));
        let knots = wiring.knots(nodes, outside.map(|(_, ends)| *ends));
        let mut order = nodes.in_order(&knots, 0)?;
        order.retain(|&i| nodes.boxes[i].is_none());
        let late = lateness(&knots, &order);
        for (i, own) in wiring.late.iter_mut().enumerate() {
            *own += late[nodes.outermost(i)];
        }
        // Now that it's known how late they run, it's clear which boxes go on, and so what leaves.
        before.leave(joined, &wiring.late);
        let nodes = &joined.nodes;
        let count = nodes.all.len();
        wiring.inside.resize(count, vec![]);
        wiring.late.resize(count, 0);
        (wiring.delays).extend(nodes.all[joined.leaving..].iter().map(own));
        wiring.wires.resize(count, vec![]);
        wiring.longest_wait.resize(count, 0);
        wiring.longest_inside.resize(count, 0);
        wiring.leaves.resize(count, false);
        let lines = wiring.waits(nodes, cables, ends, heard);
        wiring.lines = before.add_old(joined, &order, lines);

        let ends: Vec<_> = (wiring.lines.iter())
            .filter_map(|line| Some((line.from, line.to?)))
            .collect();
        wiring.order_boxes(nodes, &ends, joined.leaving..count)?;
        for i in joined.leaving..count {
            wiring.late[i] = joined.was[i].map_or(0, |was| before.late[was]);
        }
        wiring.order_all(nodes, &mut before.serial)?;
        wiring.connect(joined, rate);
        Ok(wiring)
    }

    /// The boxes among these nodes, each with what's in it.
    fn order_boxes(
        &mut self,
        nodes: &Nodes,
        ends: &[(usize, usize)],
        among: std::ops::Range<usize>,
    ) -> Result<(), String> {
        let mut inside: Vec<Vec<(usize, usize)>> = vec![vec![]; nodes.all.len()];
        for &ends in ends.iter().filter(|ends| nodes.within(**ends)) {
            inside[nodes.outermost(ends.0)].push(ends);
        }
        for is_in in among {
            let after = nodes.boxes[is_in + 1..].iter();
            let holds = after.take_while(|b| **b == Some(is_in)).count();
            if holds > 0 {
                self.order_box(nodes, &mut inside[is_in], is_in, holds)?;
            }
        }
        Ok(())
    }

    /// What each node that isn't in a box needs before it can run.
    fn knots(&self, nodes: &Nodes, outside: impl Iterator<Item = (usize, usize)>) -> Vec<Knot> {
        let knot = |&delays: &usize| Knot {
            from: vec![],
            delays,
        };
        let mut knots: Vec<_> = self.delays.iter().map(knot).collect();
        for (from, to) in outside {
            (knots[nodes.outermost(to)].from).push(nodes.outermost(from));
        }
        knots
    }

    /// The plan's cables with how long each waits, and last the one to the speakers.
    fn waits(
        &self,
        nodes: &Nodes,
        cables: &[Cable],
        ends: &[(usize, usize)],
        heard: usize,
    ) -> Vec<Line> {
        let line = |(cable, &(from, to)): (&Cable, &(usize, usize))| {
            let exits = nodes.exits((from, to), cable.into);
            let by = self.late[to] + if exits { self.delays[to] } else { 0 };
            Line {
                id: Some(cable.id),
                from,
                to: Some(to),
                into: cable.into,
                wait: by - (self.late[from] + self.delays[from]),
                old: false,
                fade: None,
                shift: None,
                shuts: cable.into == Goes::Sound && nodes.tracks[from] != nodes.tracks[to],
                cut: false,
                apart: false,
            }
        };
        let speakers = Line {
            id: None,
            from: heard,
            to: None,
            into: Goes::Sound,
            wait: 0,
            old: false,
            fade: None,
            shift: None,
            shuts: false,
            cut: false,
            apart: false,
        };
        let lines = cables.iter().zip(ends).map(line);
        lines.chain([speakers]).collect()
    }

    /// Everything in one order. The plan's own cables can't go round, but with those of what leaves they may. Then one of
    /// the old ones is cut, until they no longer do.
    fn order_all(&mut self, nodes: &Nodes, serial: &mut u64) -> Result<(), String> {
        loop {
            let outside = self.lines.iter().filter_map(|line| {
                let ends = (line.from, line.to?);
                (!line.cut && !nodes.stays(ends, line.into)).then_some(ends)
            });
            let round = match order(&self.knots(nodes, outside)) {
                Ok(mut order) => {
                    order.retain(|&i| nodes.boxes[i].is_none());
                    self.order = order;
                    return Ok(());
                }
                Err(round) => round,
            };
            let goes_round = |line: &Line| {
                let (from, to) = (
                    nodes.outermost(line.from),
                    line.to.map(|to| nodes.outermost(to)),
                );
                line.old && !line.cut && round.windows(2).any(|w| w[0] == from && Some(w[1]) == to)
            };
            let mut cut = false;
            for line in self.lines.iter_mut().filter(|line| goes_round(line)) {
                (line.cut, cut) = (true, true);
                line.fade.get_or_insert_with(|| {
                    *serial += 1;
                    Fades {
                        serial: *serial,
                        opens: false,
                        at_once: false,
                    }
                });
            }
            if !cut {
                return Err("the cables go round in a loop".into());
            }
        }
    }

    /// Puts the nodes in one box in order. They come right after it.
    fn order_box(
        &mut self,
        nodes: &Nodes,
        ends: &mut [(usize, usize)],
        is_in: usize,
        holds: usize,
    ) -> Result<(), String> {
        // However the cables were given, so that a box that goes on keeps its order.
        ends.sort_unstable();
        let first = is_in + 1;
        let knot = |delays: &usize| Knot {
            from: vec![],
            // In a box each node is late by whole blocks, so that a note begins with a block for all of them.
            delays: delays.next_multiple_of(BLOCK),
        };
        let own = &self.delays[first..first + holds];
        let mut knots: Vec<_> = own.iter().map(knot).collect();
        for &mut (from, to) in ends {
            knots[to - first].from.push(from - first);
        }
        let order = nodes.in_order(&knots, first)?;
        let late = lateness(&knots, &order);
        let done = late
            .iter()
            .zip(&knots)
            .map(|(late, knot)| late + knot.delays);
        self.delays[is_in] = done.max().unwrap_or(0);
        self.late[first..first + holds].copy_from_slice(&late);
        self.inside[is_in] = order.into_iter().map(|i| i + first).collect();
        Ok(())
    }

    fn connect(&mut self, joined: &Joined, rate: SampleRate) {
        let nodes = &joined.nodes;
        let lines = std::mem::take(&mut self.lines);
        let late: Vec<usize> = (lines.iter())
            .map(|line| match line.to {
                Some(to) => self.late[to],
                None => self.late[line.from] + self.delays[line.from] + line.wait,
            })
            .collect();
        (self.gates, self.asked) = gates(&lines, &late, rate);
        for line in &lines {
            // Sound can only leave by the box, so this is a control.
            let leaves =
                |to| nodes.boxes[line.from].is_some() && !nodes.stays((line.from, to), line.into);
            self.leaves[line.from] |= line.to.is_some_and(leaves);
        }
        // Where the player keeps what each gives, and where its box does.
        let all = nodes.all.len();
        let (mut outs, mut places, mut count) = (vec![0; all], vec![0; all], 0);
        for &node in &self.order {
            outs[node] = count;
            count += 1;
            for (place, &inside) in self.inside[node].iter().enumerate() {
                places[inside] = place;
                if self.leaves[inside] {
                    outs[inside] = count;
                    count += 1;
                }
            }
        }
        for (line, &late) in lines.iter().zip(&late) {
            let from = line.from;
            let sound = !matches!(line.into, Goes::Setting(..));
            if line.cut && !sound {
                continue;
            }
            let inside = (line.to).is_some_and(|to| nodes.stays((from, to), line.into));
            let longest = if inside {
                &mut self.longest_inside[from]
            } else {
                &mut self.longest_wait[from]
            };
            *longest = line.wait.max(*longest);
            let shift = line.shift.map(|shift| {
                // Between two samples it takes in two more.
                *longest = (shift.reach + 2).max(*longest);
                self.shifts.push((shift, line.wait));
                self.shifts.len() - 1
            });
            let fade = line.fade.map(|fade| {
                let cut = line.cut.then_some((from, line.wait));
                self.fades.push((fade, late, cut));
                self.fades.len() - 1
            });
            let id = line.id.filter(|_| line.shuts);
            let (asked, left) = self.gates.split_at(self.asked);
            let gate = |id| match line.old && line.apart {
                true => Some(asked.len() + left.iter().position(|(left, _)| *left == id)?),
                false => asked.binary_search_by_key(&id, |(id, _)| *id).ok(),
            };
            let comes = Comes {
                from: if inside { places[from] } else { outs[from] },
                wait: line.wait,
                gate: id.and_then(gate),
                fade,
                shift,
            };
            let Some(to) = line.to else {
                self.heard.push(comes);
                continue;
            };
            self.wires[to].push(Wire {
                comes,
                into: line.into,
                inside,
                every: nodes.all[from].is.gives != Gives::Control,
                source: (joined.each[from].serial, nodes.all[from].id),
            });
        }
        self.lines = lines;
    }
}

/// The gates, and how many of them can be asked for: see [`Wiring::gates`].
fn gates(lines: &[Line], late: &[usize], rate: SampleRate) -> (Vec<(CableId, Gate)>, usize) {
    let shut = lines.iter().zip(late).filter(|(line, _)| line.shuts);
    let gate = |(line, &late): (&Line, &usize)| {
        let gate = Gate::open(rate).before(late);
        Some((line.id?, gate.of_another(line.apart && !line.old)))
    };
    let is_left = |(line, _): &(&Line, &usize)| line.old && line.apart;
    let in_order = |gates: &mut Vec<(CableId, Gate)>| {
        // The plan's own come first, and one of those says if it's another cable.
        gates.sort_by_key(|(id, _)| *id);
        gates.dedup_by_key(|(id, _)| *id);
    };
    let mut gates: Vec<_> = shut
        .clone()
        .filter(|l| !is_left(l))
        .filter_map(gate)
        .collect();
    in_order(&mut gates);
    let asked = gates.len();
    let mut left: Vec<_> = shut.filter(is_left).filter_map(gate).collect();
    in_order(&mut left);
    gates.extend(left);
    (gates, asked)
}
