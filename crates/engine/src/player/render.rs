//! Plays a plan as fast as it goes, without a sound device, and listens in several places at once.
use super::Player;
use crate::kept::Kept;
use crate::out::{Out, sides};
use crate::place::Start;
use crate::plan::{CableId, NodeId};
use crate::ready::Ready;
use crate::remote::{Failed, Remote};
use kit::{BLOCK, Stereo};

/// The longest piece it hands over at once.
const PIECE: usize = 512;

/// A plan that's played piece by piece, as whoever has it asks for them. So it can wait between two, or be dropped.
///
/// It's the same code as when it's played live, sample for sample, and nothing in it is random from one time to the next.
pub struct Render {
    player: Player,
    remote: Remote,
    /// The speakers first, and then every place that was asked for.
    places: Vec<Listens>,
    /// The last piece of each, in the same order.
    pieces: Vec<Vec<[f32; 2]>>,
    /// How much of the last block has been handed over.
    handed: usize,
}

/// One place that's listened to.
struct Listens {
    /// Which of what's given, or nothing for the speakers.
    out: Option<usize>,
    /// How many samples it waits for the place whose sound is latest.
    wait: usize,
    kept: Kept<Stereo<1>>,
}

impl Render {
    /// What nodes delay is left off, in each place as much as it is there. So the first sample of all of them is the one
    /// where the song starts, and they fit each other. `places` are nodes that give sound and aren't in a Notes box. The
    /// cables in `shut` take no sound to the track they go to, from the very start.
    pub fn new(
        ready: Ready,
        start: Start,
        places: &[NodeId],
        shut: &[CableId],
    ) -> Result<Render, String> {
        Render::goes_by(ready, start, places, shut, None)
    }

    /// The same with a tempo that somebody has moved, in this course from its first sample on. It begins and goes round as `start`
    /// does.
    pub fn goes_by(
        mut ready: Ready,
        start: Start,
        places: &[NodeId],
        shut: &[CableId],
        course: Option<time::Course>,
    ) -> Result<Render, String> {
        let found = places.iter().map(|&node| ready.gives(node));
        let found: Vec<(usize, usize)> = found.collect::<Result<_, _>>()?;
        // Whoever wants to know how loud something is, listens to its sound.
        ready.levels = [].into();
        ready.readings = [].into();
        if let Some(cable) = shut.iter().find(|cable| ready.gate(**cable).is_none()) {
            return Err(format!(
                "cable {} doesn't take sound from one track to another, so it can't be shut",
                cable.0
            ));
        }
        // The same way a player for the speakers begins.
        let (player, mut remote) = Player::new(ready.with_shut(shut), start)?;
        if let Some(course) = course {
            remote.goes_by(course);
        }
        let speakers = (None, player.late());
        let places = found.into_iter().map(|(out, late)| (Some(out), late));
        let places: Vec<_> = [speakers].into_iter().chain(places).collect();
        let latest = places.iter().map(|(_, late)| *late).max();
        let latest = latest.unwrap_or_default();
        let listens = |(out, late)| Listens {
            out,
            wait: latest - late,
            kept: Kept::new(latest - late, Stereo::SILENCE),
        };
        let mut render = Render {
            player,
            remote,
            pieces: places.iter().map(|_| Vec::with_capacity(PIECE)).collect(),
            places: places.into_iter().map(listens).collect(),
            handed: BLOCK,
        };
        render.skip(latest);
        Ok(render)
    }

    /// Plays on by so many samples, and gives none of them.
    pub fn skip(&mut self, mut samples: usize) {
        while samples > 0 {
            samples -= self.next(samples).first().map_or(samples, Vec::len);
        }
    }

    /// The next samples, at most so many: what goes to the speakers first, and then what each place gave, in the order they
    /// were asked for. They're all from the same moment and equally long, and never more than 512. None if none are asked
    /// for. It reserves no memory. They can be changed where they are, such as to fade them.
    pub fn next(&mut self, most: usize) -> &mut [Vec<[f32; 2]>] {
        let much = most.min(PIECE);
        self.pieces.iter_mut().for_each(Vec::clear);
        let mut left = much;
        while left > 0 {
            if self.handed == BLOCK {
                self.block();
                self.handed = 0;
            }
            let now = left.min(BLOCK - self.handed);
            for (piece, place) in self.pieces.iter_mut().zip(&self.places) {
                let samples = self.handed..self.handed + now;
                piece.extend(samples.map(|i| sides(place.kept.ago(place.wait, i))));
            }
            self.handed += now;
            left -= now;
        }
        &mut self.pieces
    }

    fn block(&mut self) {
        self.player.block();
        for place in &mut self.places {
            match place.out.map(|out| &self.player.ready.outs[out]) {
                None => place.kept.push(&self.player.sound),
                Some(Out::Sound { now, .. }) => place.kept.push(now),
                Some(_) => {} // it was refused
            }
        }
    }

    /// The next node that failed since this was last asked.
    pub fn failed(&mut self) -> Option<Failed> {
        self.remote.failed()
    }
}

/// Plays it from the start without waiting for a sound device, and hands over the sound in pieces. What nodes delay is
/// left off, so the first sample is where the song starts. It says which nodes failed on the way.
pub fn render(
    ready: Ready,
    start: Start,
    samples: usize,
    mut take: impl FnMut(&[[f32; 2]]),
) -> Result<Vec<Failed>, String> {
    let mut render = Render::new(ready, start, &[], &[])?;
    let mut left = samples;
    while left > 0 {
        let piece = &render.next(left)[0];
        take(piece);
        left -= piece.len();
    }
    Ok(std::iter::from_fn(|| render.failed()).collect())
}
