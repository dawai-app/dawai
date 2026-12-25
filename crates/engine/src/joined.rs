//! A plan together with what still rings of the ones before it. What leaves keeps the cables and the lateness it had, so
//! it sounds as it did, and nothing that stays gets later because of it.
use crate::known::Patches;
use crate::plan::{CableId, Clock, Goes, Node, NodeId};
use crate::wiring::Nodes;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

/// How many boxes with an older patch can ring under one new one. Then the oldest fades.
const RING: usize = 4;

/// A cable between two of the nodes in one list, or from one to the speakers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    /// Those to the speakers have none.
    pub id: Option<CableId>,
    pub from: usize,
    /// Nothing for the speakers.
    pub to: Option<usize>,
    pub into: Goes,
    /// How many samples what comes by it has to wait.
    pub wait: usize,
    /// It goes into a Delay from after it.
    pub back: bool,
    /// It leaves a Delay and leads back to it.
    pub leads_back: bool,
    pub turned: Turned,
    /// If it does or did: its number, which it keeps, and how many samples back that is.
    pub round: u64,
    pub behind: usize,
    /// It isn't in the plan any more.
    pub old: bool,
    pub fade: Option<Fades>,
    /// It waited longer or shorter in a plan before, and may still be on its way.
    pub shift: Option<Shifts>,
    /// Someone can shut it, because it goes from one track to another.
    pub shuts: bool,
    /// Nothing comes by it any more, because it would have closed a loop. What it gave last fades.
    pub cut: bool,
    /// Which of its plan's gates it goes through, if it can be shut. While the next plan is being made, it's the one it had in
    /// the plan before: a line that goes on, or that's left where it was, stays as open as it was.
    pub gate: Option<usize>,
}

/// Whether what a cable gives was read at once in the plan before and is read a block late now, or the other way round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Turned {
    #[default]
    No,
    Closes,
    Opens,
}

/// It has just come or is about to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fades {
    pub serial: u64,
    /// If not, it fades out.
    pub opens: bool,
    /// It's silent until the plan's moment and then opens without a fade, because what comes by it begins there.
    pub at_once: bool,
}

/// It goes to another wait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shifts {
    pub serial: u64,
    /// How long it waited in the plan before, which it may not have got to.
    pub from: usize,
    /// The longest it can still be waiting on its way.
    pub reach: usize,
}

/// What a plan was made into: all that has to be known of it when the next one comes.
#[derive(Default)]
pub(crate) struct Described {
    pub nodes: Nodes,
    pub lines: Vec<Line>,
    /// How many samples late each node runs.
    pub late: Vec<usize>,
    /// How far back in each Delay's line something can still be on its way to.
    pub reach: Vec<usize>,
    pub each: Vec<Known>,
    /// For one in a box, which it is of those in there, in the order they run.
    pub places: Vec<usize>,
    /// What the notes of each track count, if it has any.
    pub counts: Vec<Option<Clock>>,
    /// The next number for a node or a fade. None is given twice.
    pub serial: u64,
}

/// What's known of one node, or of a box and all that's in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Known {
    pub serial: u64,
    /// It isn't in the plan any more.
    pub leaves: bool,
    /// For a box: how many notes it was made for.
    pub room: f32,
    /// Its place among those that play, in the order they run. For one in a box this says nothing.
    pub at: usize,
}

impl Known {
    /// Of a node that's new.
    fn new(serial: u64) -> Self {
        Known {
            serial,
            leaves: false,
            room: 0.0,
            at: 0,
        }
    }
}

/// The nodes of the new plan, and after them those that leave.
pub(crate) struct Joined {
    pub nodes: Nodes,
    pub each: Vec<Known>,
    /// Which of the nodes before each one is, if it isn't new.
    pub was: Vec<Option<usize>>,
    /// The first that leaves.
    pub leaving: usize,
    /// Which track of the plan before each track is, if any of its nodes was there already.
    pub played: Vec<Option<usize>>,
    /// The nodes that go on.
    on: HashSet<NodeId>,
}

impl Described {
    /// Leaves out what has fallen silent, and what has got to where it was going, by their numbers. What led only there goes too.
    pub fn forget(&mut self, over: &[u64]) {
        let is_over = |serial: u64| over.contains(&serial);
        let each = &self.each;
        self.lines.retain(|line| {
            let faded = line.fade.is_some_and(|f| !f.opens && is_over(f.serial));
            !faded && !(each[line.from].leaves && is_over(each[line.from].serial))
        });
        for line in &mut self.lines {
            line.fade = line.fade.filter(|f| !f.opens || !is_over(f.serial));
            line.shift = line.shift.filter(|shift| !is_over(shift.serial));
        }
        // What leaves is only kept while it leads to the speakers or to something that stays, also through a setting. Going
        // back from those finds the ones that do, even if some of the others go round and lead to each other.
        let nodes = &self.nodes;
        let mut led_by = vec![vec![]; self.each.len()];
        let mut left = vec![];
        for line in self.lines.iter().filter(|line| !self.stays_inside(line)) {
            let from = nodes.outermost(line.from);
            match line.to {
                Some(to) => led_by[nodes.outermost(to)].push(from),
                None => left.push(from),
            }
        }
        left.extend((0..self.each.len()).filter(|&i| !self.each[i].leaves));
        let mut leads = vec![false; self.each.len()];
        while let Some(node) = left.pop() {
            if !std::mem::replace(&mut leads[node], true) {
                left.extend(&led_by[node]);
            }
        }
        let silent = |i: usize| self.each[i].leaves && !leads[nodes.outermost(i)];
        let useless = |line: &Line| silent(line.from) || line.to.is_some_and(silent);
        let gone: Vec<bool> = self.lines.iter().map(useless).collect();
        let mut gone = gone.into_iter();
        self.lines.retain(|_| gone.next() != Some(true));
    }

    fn stays_inside(&self, line: &Line) -> bool {
        (line.to).is_some_and(|to| self.nodes.stays((line.from, to), line.into))
    }

    /// Whether a node leaves and can still be heard.
    fn rings_on(&self, heard: &[bool], i: usize) -> bool {
        self.nodes.boxes[i].is_none() && heard[i]
    }

    /// The nodes of a new plan, and which of those here they are. Those that leave are added by [`Described::leave`], once
    /// it's known how late the new ones run.
    pub fn join(
        &mut self,
        tracks: Vec<Vec<Node>>,
        cables: &[crate::plan::Cable],
        anew: &[NodeId],
    ) -> Joined {
        let mut on = {
            let before = self.whole();
            let olds = self.lines.iter().filter_map(|line| self.cable(line));
            let olds: Vec<_> = olds.collect();
            let was = Patches::new(&before, &olds);
            let now = Patches::new(tracks.iter().flatten(), cables);
            let rooms: HashMap<_, _> = (self.staying())
                .map(|i| (self.nodes.all[i].id, self.each[i].room))
                .collect();
            was.go_on(&now, |id| rooms.get(&id).copied().unwrap_or(0.0))
        };
        for node in tracks.iter().flatten() {
            let mut all = [node].into_iter().chain(&node.holds);
            if all.any(|node| anew.contains(&node.id)) {
                on.remove(&node.id);
            }
        }
        // Where the nodes that go on were, those in boxes too.
        let mut before: HashMap<NodeId, usize> = HashMap::new();
        for i in 0..self.nodes.all.len() {
            let outermost = self.nodes.outermost(i);
            if !self.each[i].leaves && on.contains(&self.nodes.all[outermost].id) {
                before.insert(self.nodes.all[i].id, i);
            }
        }
        let place = |node: &Node| before.get(&node.id).copied();
        let old: HashMap<_, _> = (0..self.each.len())
            .filter(|&i| !self.each[i].leaves)
            .map(|i| (self.nodes.all[i].id, self.nodes.tracks[i]))
            .collect();
        let played = (tracks.iter())
            .map(|nodes| nodes.iter().find_map(|node| old.get(&node.id).copied()))
            .collect();
        let mut tracks = tracks;
        for node in tracks.iter_mut().flatten().filter(|n| on.contains(&n.id)) {
            // A box that goes on has its nodes where they were.
            node.holds.sort_by_key(|node| place(node));
        }
        let nodes = Nodes::new(tracks);
        let was: Vec<_> = nodes.all.iter().map(place).collect();
        let mut each: Vec<Known> = Vec::with_capacity(nodes.all.len());
        for (i, was) in was.iter().enumerate() {
            let known = match (was, nodes.boxes[i]) {
                (Some(was), _) => self.each[*was],
                (None, Some(is_in)) => each[is_in],
                (None, None) => {
                    self.serial += 1;
                    Known::new(self.serial)
                }
            };
            each.push(known);
        }
        Joined {
            leaving: nodes.all.len(),
            nodes,
            each,
            was,
            played,
            on,
        }
    }

    /// Adds what leaves. `late` is how many samples late each node of the new plan runs. A box that runs later or earlier
    /// than before is another one: it would play some samples of the song twice or never, and their notes with them.
    pub fn leave(&mut self, joined: &mut Joined, late: &[usize]) {
        let Joined {
            nodes,
            each,
            was,
            leaving,
            played,
            on,
        } = joined;
        for (i, late) in late.iter().enumerate() {
            let moves = nodes.all[i].is.holds_nodes
                && nodes.boxes[i].is_none()
                && was[i].is_some_and(|was| self.late[was] != *late);
            if !moves {
                continue;
            }
            on.remove(&nodes.all[i].id);
            self.serial += 1;
            let holds = nodes.boxes[i + 1..].iter();
            let holds = holds.take_while(|is_in| **is_in == Some(i)).count();
            for node in i..=i + holds {
                was[node] = None;
                each[node] = Known::new(self.serial);
            }
        }
        // What leaves without a track goes after all of them.
        let count = played.len();
        let tracks: HashMap<_, _> = (nodes.all[..*leaving].iter().zip(&nodes.tracks))
            .map(|(node, track)| (node.id, *track))
            .collect();
        let mut heard = vec![false; self.each.len()];
        for line in self.lines.iter().filter(|line| !self.stays_inside(line)) {
            heard[self.nodes.outermost(line.from)] = true;
        }
        for i in 0..self.nodes.all.len() {
            let outermost = self.nodes.outermost(i);
            let id = self.nodes.all[outermost].id;
            let goes_on = !self.each[i].leaves && on.contains(&id);
            if goes_on || !self.rings_on(&heard, outermost) {
                continue;
            }
            // It goes on hearing the notes of the track where its successor is. Without one it hears none.
            let track = tracks.get(&id).copied().unwrap_or(count);
            let is_in = self.nodes.boxes[i].map(|before| nodes.all.len() - (i - before));
            nodes.add(self.nodes.all[i].clone(), is_in, track);
            was.push(Some(i));
            each.push(Known {
                leaves: true,
                ..self.each[i]
            });
        }
    }

    /// Those that were in the plan and not in a box.
    fn staying(&self) -> impl Iterator<Item = usize> {
        (0..self.each.len()).filter(|&i| self.nodes.boxes[i].is_none() && !self.each[i].leaves)
    }

    /// The nodes that were in the plan, each box with what's in it.
    fn whole(&self) -> Vec<Node> {
        let holds = |i: usize| {
            let inside =
                (i + 1..self.each.len()).take_while(move |&n| self.nodes.boxes[n] == Some(i));
            inside.map(|n| self.nodes.all[n].clone()).collect()
        };
        let whole = |i: usize| Node {
            holds: holds(i),
            ..self.nodes.all[i].clone()
        };
        self.staying().map(whole).collect()
    }

    /// A line that was in the plan, as a cable.
    fn cable(&self, line: &Line) -> Option<crate::plan::Cable> {
        let to = line.to.filter(|_| !line.old)?;
        Some(crate::plan::Cable {
            id: line.id?,
            from: self.nodes.all[line.from].id,
            to: self.nodes.all[to].id,
            into: line.into,
        })
    }

    /// Adds the lines that aren't in the plan any more to those that are, and says which fade. `lines` are the plan's, with
    /// their waits, and `order` is how the plan's nodes run.
    pub fn add_old(&mut self, joined: &Joined, order: &[usize], mut lines: Vec<Line>) -> Vec<Line> {
        let nodes = &joined.nodes;
        let leaves = |i: usize| joined.each[i].leaves;
        let mut now = vec![None; self.nodes.all.len()];
        for (i, was) in joined.was.iter().enumerate() {
            if let Some(was) = was {
                now[*was] = Some(i);
            }
        }
        let rings = rings(joined);
        // The plan's lines by where they go. Several can go the same way.
        let mut same: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, line) in lines.iter().enumerate().rev() {
            if let Some(way) = way(line.from, line.to, line.into) {
                same.entry(way).or_default().push(i);
            }
        }
        // Where the box that rings has its successor.
        let successor: HashMap<_, _> = (0..joined.leaving)
            .filter(|&i| nodes.boxes[i].is_none() && nodes.all[i].is.holds_nodes)
            .map(|i| (nodes.all[i].id, i))
            .collect();
        let has: std::collections::HashSet<_> = same.keys().copied().collect();
        let mut taken = vec![false; lines.len()];
        let mut serial = self.serial;
        for line in &self.lines {
            let Some(from) = now[line.from] else { continue };
            let to = match line.to.map(|to| now[to]) {
                Some(None) => continue,
                Some(to) => to,
                None => None,
            };
            let mut old = Line {
                from,
                to,
                old: true,
                // What's still on its way there comes all the same.
                turned: if line.turned == Turned::Opens {
                    Turned::Opens
                } else {
                    Turned::No
                },
                ..*line
            };
            old.shift = line.shift.map(|shift| Shifts {
                from: line.wait,
                ..shift
            });
            if to.is_some_and(leaves) {
                lines.push(old);
                continue;
            }
            let inside = to.is_some_and(|to| nodes.stays((from, to), line.into));
            // What moves a setting goes at once, because the setting slides.
            let Some(way) = way(from, to, line.into).filter(|_| !inside) else {
                continue;
            };
            let closing = line.fade.is_some_and(|fade| !fade.opens);
            if !leaves(from) && !line.old {
                let there = same.get_mut(&way);
                let there = there.and_then(|all| {
                    let same = |&i: &usize| lines[i].shuts == line.shuts;
                    let at = all.iter().position(same)?;
                    Some(all.remove(at))
                });
                if let Some(there) = there {
                    taken[there] = true;
                    let now = &mut lines[there];
                    now.turned = match (line.back || line.turned == Turned::Opens, now.back) {
                        (_, true) if !line.back => Turned::Closes,
                        (true, false) => Turned::Opens,
                        _ => Turned::No,
                    };
                    now.round = line.round;
                    now.fade = line.fade;
                    now.gate = line.gate;
                    if line.shift.is_some() || now.wait != line.wait {
                        // Something late has come or gone, so it goes to the new timing from where it is.
                        now.shift = Some(Shifts {
                            serial: line.shift.map_or_else(
                                || {
                                    serial += 1;
                                    serial
                                },
                                |shift| shift.serial,
                            ),
                            from: line.wait,
                            reach: line
                                .shift
                                .map_or(0, |s| s.reach)
                                .max(line.wait)
                                .max(now.wait),
                        });
                    }
                    continue;
                }
            }
            let goes_on_ringing = leaves(from) && rings[from] && !closing && {
                let successor = successor.get(&nodes.all[from].id);
                successor.is_some_and(|&box_| has.contains(&(box_, way.1, way.2)))
            };
            if !goes_on_ringing {
                let known = line.fade.map(|fade| fade.serial);
                old.fade = Some(Fades {
                    serial: known.unwrap_or_else(|| {
                        serial += 1;
                        serial
                    }),
                    opens: false,
                    at_once: false,
                });
            }
            lines.push(old);
        }

        let before = (self.nodes.all.iter().zip(&self.each)).filter(|(_, known)| !known.leaves);
        let before: HashSet<NodeId> = before.map(|(node, _)| node.id).collect();
        let (sounds, begins) = sounding(joined, order, &lines, &before);
        for (line, _) in lines.iter_mut().zip(&taken).filter(|(_, taken)| !**taken) {
            let new = |i: usize| joined.was[nodes.outermost(i)].is_none();
            let inside = (line.to).is_some_and(|to| nodes.stays((line.from, to), line.into));
            let moves = matches!(line.into, Goes::Setting(..));
            let (sounds, begins) = (sounds[line.from], begins[line.from]);
            if !inside && !moves && !line.to.is_some_and(new) && (sounds || begins) {
                serial += 1;
                line.fade = Some(Fades {
                    serial,
                    opens: true,
                    at_once: !sounds,
                });
            }
        }
        self.serial = serial;
        lines
    }
}

/// Where a line goes, unless it moves a setting. The last is whether it's a trigger.
fn way(from: usize, to: Option<usize>, into: Goes) -> Option<(usize, Option<usize>, bool)> {
    match into {
        Goes::Sound => Some((from, to, false)),
        Goes::Trigger => Some((from, to, true)),
        Goes::Setting(..) => None,
    }
}

/// Which of the boxes that leave may go on ringing: the last few of each.
fn rings(joined: &Joined) -> Vec<bool> {
    let nodes = &joined.nodes;
    let mut rings = vec![false; nodes.all.len()];
    let mut boxes: Vec<_> = (joined.leaving..nodes.all.len())
        .filter(|&i| nodes.boxes[i].is_none() && nodes.all[i].is.holds_nodes)
        .collect();
    boxes.sort_by_key(|&i| std::cmp::Reverse(joined.each[i].serial));
    let mut count: HashMap<NodeId, usize> = HashMap::new();
    for i in boxes {
        let count = count.entry(nodes.all[i].id).or_default();
        *count += 1;
        rings[i] = *count <= RING;
    }
    rings
}

/// Whether each node of the plan may be giving sound already when the plan takes over: it goes on, or something that does
/// comes through it. One that begins anew in place of itself counts too, because it can be in the middle of its sound: `before`
/// are the nodes that were in the plan. A new box is silent until its first note. And whether something new that isn't a box comes through it, which
/// may give sound as soon as it runs.
fn sounding(
    joined: &Joined,
    order: &[usize],
    lines: &[Line],
    before: &HashSet<NodeId>,
) -> (Vec<bool>, Vec<bool>) {
    let nodes = &joined.nodes;
    let mut from = vec![vec![]; nodes.all.len()];
    for line in lines.iter().filter(|line| !line.old) {
        if let (Some(to), Goes::Sound) = (line.to, line.into) {
            from[to].push(line.from);
        }
    }
    let mut sounds = vec![false; nodes.all.len()];
    let mut begins = sounds.clone();
    for &i in order {
        let through = || !nodes.all[i].is.holds_nodes && from[i].iter().any(|&from| sounds[from]);
        let anew = !nodes.all[i].is.holds_nodes && before.contains(&nodes.all[i].id);
        sounds[i] = joined.was[i].is_some() || anew || through();
        let through = || from[i].is_empty() || from[i].iter().any(|&from| begins[from]);
        begins[i] = joined.was[i].is_none() && !nodes.all[i].is.holds_nodes && through();
    }
    (sounds, begins)
}
