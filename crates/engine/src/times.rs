//! How long the nodes of each track take, for whoever says which tracks use the most. It's only measured while someone asks for it.
use crate::plan::NodeId;
use kit::BLOCK;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// One block in so many is measured. Devices ask for 128 or 512 samples, so with 16 it would always be the same place in what
/// one asks for.
const EVERY: i64 = 17;

/// Belongs to one plan. The player has it, and its [`Remote`](crate::Remote) too.
#[derive(Clone)]
pub(crate) struct Times {
    /// Someone wants to know. It's the same one in every plan of a player.
    pub wanted: Arc<AtomicBool>,
    /// One for each track, and one for what leaves without a track.
    tracks: Arc<[Took]>,
}

struct Took {
    /// The node that the plan says is loud: the track is known by it.
    node: Option<NodeId>,
    /// In billionths of a second.
    long: AtomicU64,
}

impl Times {
    pub fn new(tracks: &[Option<NodeId>]) -> Times {
        let took = |node| Took {
            node,
            long: AtomicU64::new(0),
        };
        Times {
            wanted: Arc::default(),
            tracks: tracks.iter().copied().chain([None]).map(took).collect(),
        }
    }

    /// What has come together since this was last asked, and leaves nothing.
    pub fn take(&self) -> Vec<(NodeId, u64)> {
        let all = self.tracks.iter();
        all.filter_map(|one| Some((one.node?, one.long.swap(0, Relaxed))))
            .collect()
    }
}

/// Goes along with the nodes of one block, and looks at the clock wherever the next one is of another track.
pub(crate) struct Lap<'a> {
    times: &'a Times,
    /// Nothing in a block that isn't measured.
    since: Option<Instant>,
    track: usize,
}

impl<'a> Lap<'a> {
    /// `played`: how many samples came before this block.
    pub fn new(times: &'a Times, played: i64) -> Lap<'a> {
        let is_one = times.wanted.load(Relaxed) && played / BLOCK as i64 % EVERY == 0;
        Lap {
            times,
            since: is_one.then(Instant::now),
            track: usize::MAX,
        }
    }

    /// A node of this track comes now, however the one before it ended.
    pub fn next(&mut self, track: usize) {
        if let Some(since) = self.since
            && track != self.track
        {
            let now = Instant::now();
            self.adds(now - since);
            (self.since, self.track) = (Some(now), track);
        }
    }

    /// The last node is done.
    pub fn ends(self) {
        if let Some(since) = self.since {
            self.adds(since.elapsed());
        }
    }

    fn adds(&self, long: std::time::Duration) {
        if let Some(took) = self.times.tracks.get(self.track) {
            took.long.fetch_add(long.as_nanos() as u64, Relaxed);
        }
    }
}
