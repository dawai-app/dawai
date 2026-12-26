//! A sound that isn't in the song, beside it in a plan: somebody tries it before it's added.
use crate::ids::{guest_cable, guest_node, node_id};
use crate::performed::Performed;
use crate::recordings::Recordings;
use crate::translate::{Translator, own, place_in_plan};
use engine::plan::Node;
use engine::{Cable, NodeId, Plan, Track};
use song::{Id, Part, Records};
use std::collections::HashSet;

/// One track with everything on it, made from a small song of its own. It's the last track of every plan it's put in, and goes
/// into the song's Master like a track of the song. Nothing of it has an id of the song: [`song_id`](crate::song_id) gives none.
pub struct Guest {
    track: Track,
    /// Those that go into Master go there in the plan it's put in.
    cables: Vec<(Cable, GoesTo)>,
    plays: NodeId,
}

#[derive(Clone, Copy, PartialEq)]
enum GoesTo {
    Itself,
    Master,
}

impl Guest {
    /// The track `track` of `records`. `number` is another one for each guest, so that none goes on as the one before it. It needs
    /// a box that plays notes.
    pub fn new(
        records: &Records,
        track: Id,
        recordings: &Recordings,
        number: u32,
    ) -> Result<Guest, String> {
        let mut plan = Translator::default().plan(records, &Performed::default(), recordings)?;
        let at = place_in_plan(records, track).filter(|at| *at < plan.tracks.len());
        let at = at.ok_or_else(|| format!("there's no track {track}"))?;
        let mut track = plan.tracks.swap_remove(at);
        // How loud it is is nobody's level.
        track.loud = None;
        let mut its = HashSet::new();
        track
            .nodes
            .iter_mut()
            .for_each(|node| rename(node, number, &mut its));
        let plays = track.nodes.iter().find(|node| node.is.holds_nodes);
        let plays = plays.map(|node| node.id).ok_or("it plays no notes")?;
        let from_it = plan.cables.into_iter();
        let from_it = from_it.filter(|cable| its.contains(&guest_node(cable.from, number)));
        let cables = from_it.map(|cable| {
            let to = guest_node(cable.to, number);
            let goes_to = match its.contains(&to) {
                true => GoesTo::Itself,
                false => GoesTo::Master,
            };
            let cable = Cable {
                id: guest_cable(cable.id, number),
                from: guest_node(cable.from, number),
                to,
                into: cable.into,
            };
            (cable, goes_to)
        });
        Ok(Guest {
            cables: cables.collect(),
            track,
            plays,
        })
    }

    /// The box that plays it, for a note that's tried.
    pub fn plays(&self) -> NodeId {
        self.plays
    }

    /// Puts it in this plan of the song, behind all of the song's own tracks: those are known by their place.
    pub fn join(&self, plan: &mut Plan, song: &Records) -> Result<(), String> {
        let master = node_id(own(song, Id::MAIN, Part::In)?);
        plan.tracks.push(self.track.clone());
        plan.cables.extend(self.cables.iter().map(|(cable, to)| {
            let mut cable = *cable;
            if *to == GoesTo::Master {
                cable.to = master;
            }
            cable
        }));
        Ok(())
    }
}

fn rename(node: &mut Node, number: u32, all: &mut HashSet<NodeId>) {
    node.id = guest_node(node.id, number);
    all.insert(node.id);
    for inside in &mut node.holds {
        rename(inside, number, all);
    }
}
