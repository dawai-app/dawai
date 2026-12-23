//! Where every cable goes, in which order nodes run, and how late each one is. A Notes box counts as one node among the
//! others, and has an order of its own inside.
use crate::gate::Gate;
use crate::order::{Knot, lateness, order};
use crate::plan::{Cable, CableId, Goes, Node};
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
}

#[derive(Clone, Copy)]
pub(crate) struct Wire {
    pub comes: Comes,
    pub into: Goes,
    /// It stays within one box.
    pub inside: bool,
    /// It gives something for every sample.
    pub every: bool,
}

/// All of these are by a node's place in [`Nodes`].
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
    /// The sound cables between two tracks, in the order of their ids.
    pub gates: Vec<(CableId, Gate)>,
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

    fn add(&mut self, node: Node, is_in: Option<usize>, track: usize) {
        self.all.push(node);
        self.boxes.push(is_in);
        self.tracks.push(track);
    }

    /// The node itself, or the box it's in.
    fn outermost(&self, node: usize) -> usize {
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
    fn stays(&self, ends: (usize, usize), into: Goes) -> bool {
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
    /// `ends` are where each cable comes from and goes.
    pub fn new(
        nodes: &Nodes,
        cables: &[Cable],
        ends: &[(usize, usize)],
        rate: SampleRate,
    ) -> Result<Wiring, String> {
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
            gates: gates(nodes, cables, ends, rate),
        };
        for is_in in 0..count {
            let after = nodes.boxes[is_in + 1..].iter();
            let holds = after.take_while(|b| **b == Some(is_in)).count();
            if holds > 0 {
                wiring.order_box(nodes, ends, is_in, holds)?;
            }
        }

        let knot = |&delays: &usize| Knot {
            from: vec![],
            delays,
        };
        let mut knots: Vec<_> = wiring.delays.iter().map(knot).collect();
        for (cable, &(from, to)) in cables.iter().zip(ends) {
            if !nodes.stays((from, to), cable.into) {
                (knots[nodes.outermost(to)].from).push(nodes.outermost(from));
            }
        }
        wiring.order = nodes.in_order(&knots, 0)?;
        wiring.order.retain(|&i| nodes.boxes[i].is_none());
        let late = lateness(&knots, &wiring.order);
        for (i, own) in wiring.late.iter_mut().enumerate() {
            *own += late[nodes.outermost(i)];
        }
        wiring.connect(nodes, cables, ends);
        Ok(wiring)
    }

    /// Puts the nodes in one box in order. They come right after it.
    fn order_box(
        &mut self,
        nodes: &Nodes,
        ends: &[(usize, usize)],
        is_in: usize,
        holds: usize,
    ) -> Result<(), String> {
        let first = is_in + 1;
        let knot = |delays: &usize| Knot {
            from: vec![],
            // In a box each node is late by whole blocks, so that a note begins with a block for all of them.
            delays: delays.next_multiple_of(BLOCK),
        };
        let own = &self.delays[first..first + holds];
        let mut knots: Vec<_> = own.iter().map(knot).collect();
        for &(from, to) in ends.iter().filter(|e| nodes.within(**e)) {
            if nodes.boxes[from] == Some(is_in) {
                knots[to - first].from.push(from - first);
            }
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

    fn connect(&mut self, nodes: &Nodes, cables: &[Cable], ends: &[(usize, usize)]) {
        for (cable, &(from, to)) in cables.iter().zip(ends) {
            // Sound can only leave by the box, so this is a control.
            self.leaves[from] |=
                nodes.boxes[from].is_some() && !nodes.stays((from, to), cable.into);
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
        for (cable, &(from, to)) in cables.iter().zip(ends) {
            let inside = nodes.stays((from, to), cable.into);
            let exits = nodes.exits((from, to), cable.into);
            let by = self.late[to] + if exits { self.delays[to] } else { 0 };
            let wait = by - (self.late[from] + self.delays[from]);
            let longest = if inside {
                &mut self.longest_inside[from]
            } else {
                &mut self.longest_wait[from]
            };
            *longest = wait.max(*longest);
            let between = cable.into == Goes::Sound && nodes.tracks[from] != nodes.tracks[to];
            let gate = (self.gates).binary_search_by_key(&cable.id, |(id, _)| *id);
            self.wires[to].push(Wire {
                comes: Comes {
                    from: if inside { places[from] } else { outs[from] },
                    wait,
                    gate: gate.ok().filter(|_| between),
                    fade: None,
                },
                into: cable.into,
                inside,
                every: nodes.all[from].is.gives != Gives::Control,
            });
        }
    }
}

fn gates(
    nodes: &Nodes,
    cables: &[Cable],
    ends: &[(usize, usize)],
    rate: SampleRate,
) -> Vec<(CableId, Gate)> {
    let between = |(from, to): (usize, usize)| nodes.tracks[from] != nodes.tracks[to];
    let mut gates: Vec<_> = (cables.iter().zip(ends))
        .filter(|(cable, ends)| cable.into == Goes::Sound && between(**ends))
        .map(|(cable, _)| (cable.id, Gate::open(rate)))
        .collect();
    gates.sort_by_key(|(id, _)| *id);
    gates.dedup_by_key(|(id, _)| *id);
    gates
}
