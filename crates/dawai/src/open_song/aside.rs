//! Agents' private tries on songs that aren't open. When another song is opened they're put aside with the one before, and given
//! back when that's opened again. They're only in memory, so they last until dawai stops. "Private tries" in plan/core.md has the
//! rules.
use super::OpenSong;
use song::Who;
use std::collections::HashMap;
use tools::Tries;

/// Each agent's, on one song.
type Each = HashMap<Who, Tries>;

/// By the song's place on the shelf, which it keeps under any name.
#[derive(Default)]
pub(crate) struct Aside(HashMap<usize, Each>);

/// What came back with a song.
#[derive(Default)]
pub(crate) struct Back {
    pub tries: Each,
    /// The names of those that are dropped, for whoever they belonged to.
    pub lost: HashMap<Who, Vec<String>>,
}

impl Aside {
    /// This song goes. It's the one place where its tries are put aside.
    pub fn puts(&mut self, song: usize, mut tries: Each) {
        tries.retain(|_, its| !its.names().is_empty());
        if !tries.is_empty() {
            self.0.insert(song, tries);
        }
    }

    /// This song is opened, and `newest` is its newest change. If a try was made after a later one, somebody has put an older copy of
    /// the song in its place, and none of them may be worked out on that.
    pub fn gives(&mut self, song: usize, newest: u64) -> Back {
        let tries = self.0.remove(&song).unwrap_or_default();
        if !tries.values().any(|its| its.is_after(newest)) {
            return Back {
                tries,
                lost: HashMap::new(),
            };
        }
        let lost = tries.into_iter().map(|(who, its)| (who, its.names()));
        Back {
            tries: Each::new(),
            lost: lost.collect(),
        }
    }
}

impl OpenSong {
    /// The names of this agent's tries that couldn't be given back. Only once.
    pub(crate) fn lost_tries(&mut self, who: &Who) -> Vec<String> {
        self.lost_tries.remove(who).unwrap_or_default()
    }
}
