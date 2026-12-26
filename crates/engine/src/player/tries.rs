//! Notes that somebody tries. They come beside the plans, and go to every Notes box of a track and to whatever else there takes
//! notes.
use super::Player;
use crate::plan::NodeId;
use crate::ready::Does;
use crate::voices::tried::Tried;
use kit::BLOCK;
use std::collections::VecDeque;

/// How many can wait for their plan.
const ROOM: usize = 64;

#[derive(Clone, Copy)]
pub(crate) enum Try {
    /// Through the track that has this node, as it is from this plan on.
    Begins {
        plan: u64,
        node: NodeId,
        note: Tried,
    },
    /// The one with this number, or all of them. `cut`: also one that plays to the end of its sound.
    LetsGo { number: Option<u64>, cut: bool },
}

/// Those that haven't been done yet, in order.
pub(super) struct Tries {
    all: VecDeque<Try>,
    /// From this sample on everything is as the plan that took over last has it.
    settles: i64,
}

impl Tries {
    pub fn new() -> Tries {
        Tries {
            all: VecDeque::with_capacity(ROOM),
            settles: 0,
        }
    }
}

impl Player {
    /// Another plan takes over on this sample. What it changes slides or fades there, and a note that waited for it would be heard
    /// as it was before: loud, if someone has turned the track down.
    pub(super) fn tries_wait_for(&mut self, at: i64) {
        let slides = self.places.first().map_or(1, |places| places.len()) * BLOCK;
        self.tries.settles = at + slides as i64;
    }

    pub(super) fn hears_of_a_try(&mut self, new: Try) {
        if let Try::LetsGo { number, cut: true } = new {
            // What hasn't begun yet never does.
            self.tries.all.retain(|one| match one {
                Try::Begins { note, .. } => number.is_some_and(|number| note.number != number),
                Try::LetsGo { .. } => true,
            });
        }
        if self.tries.all.len() < ROOM {
            self.tries.all.push_back(new);
        } else if let Try::LetsGo { number, cut } = new {
            // Rather too soon than never.
            self.lets_go_of_tried(number, cut);
        }
    }

    /// Before the nodes of a block run, once the block's plan is known.
    pub(super) fn does_tries(&mut self) {
        while let Some(next) = self.tries.all.front().copied() {
            match next {
                Try::LetsGo { number, cut } => self.lets_go_of_tried(number, cut),
                Try::Begins { plan, node, note } => {
                    let is_there = self.number >= plan;
                    // While the song stands still, that plan can have another sound for the track. While it plays, an edit can
                    // wait for its moment, and a key can't.
                    let stands = self.places.first().is_some_and(|places| places[0].stands);
                    if stands && self.played < self.tries.settles {
                        return;
                    }
                    let mut nodes = self.ready.nodes.iter().filter(|node| !node.leaves);
                    let track = nodes.find(|one| one.id == node).map(|one| one.track);
                    match track.filter(|_| is_there || !stands) {
                        Some(track) => self.tries_on(track, note),
                        None if is_there => {} // the track is gone
                        None => return,
                    }
                }
            }
            self.tries.all.pop_front();
        }
    }

    fn tries_on(&mut self, track: usize, note: Tried) {
        let nodes = self.ready.nodes.iter_mut();
        for node in nodes.filter(|node| node.track == track && !node.leaves && node.on) {
            if let Does::Holds(notes) = &mut node.does {
                notes.tries(note);
            }
            // While the song plays, that's about its own notes.
            if let Some(newest) = &mut node.newest
                && self.places[node.place][0].stands
            {
                newest.tries(note);
            }
        }
    }

    fn lets_go_of_tried(&mut self, number: Option<u64>, cut: bool) {
        for node in &mut self.ready.nodes {
            if let Does::Holds(notes) = &mut node.does {
                notes.lets_go_of_tried(number, cut);
            }
            if let Some(newest) = &mut node.newest {
                newest.lets_go_of_tried(number);
            }
        }
    }
}
