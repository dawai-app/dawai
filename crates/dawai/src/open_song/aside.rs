//! What's beside songs that aren't open: agents' private tries, and the stage with what was played and not kept. When another song is
//! opened they're put aside with the one before, and given back when that's opened again. They're only in memory, so they last until
//! dawai stops. "Private tries" and "Another song and back" in plan/core.md have the rules.
use super::OpenSong;
use song::{Song, Who};
use stage::Stage;
use std::collections::{HashMap, VecDeque};
use tools::Tries;

/// How many stages are kept. Each has a whole song with its history, and up to 64 MB of what players gave.
const STAGES: usize = 3;

/// Each agent's, on one song.
type Each = HashMap<Who, Tries>;

/// By the song's place on the shelf, which it keeps under any name.
#[derive(Default)]
pub(crate) struct Aside {
    tries: HashMap<usize, Each>,
    /// The one that was open last comes last.
    stages: VecDeque<(usize, Stage)>,
}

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
            self.tries.insert(song, tries);
        }
    }

    /// This song is opened, and `newest` is its newest change. If a try was made after a later one, somebody has put an older copy of
    /// the song in its place, and none of them may be worked out on that.
    pub fn gives(&mut self, song: usize, newest: u64) -> Back {
        let tries = self.tries.remove(&song).unwrap_or_default();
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

    /// This song goes, and its stage [rests](Stage::rests) already. The one that was open longest ago makes room.
    pub fn puts_stage(&mut self, song: usize, stage: Stage) {
        self.stages.retain(|(its, _)| *its != song);
        self.stages.push_back((song, stage));
        while self.stages.len() > STAGES {
            self.stages.pop_front();
        }
    }

    /// This song has been `opened` from its folder. Its stage goes on, if the song there is still the same as when that was put aside.
    /// Otherwise nothing of it can be used.
    pub fn gives_stage(&mut self, song: usize, opened: &Song) -> Option<Stage> {
        let at = self.stages.iter().position(|(its, _)| *its == song)?;
        let (_, mut stage) = self.stages.remove(at)?;
        stage.goes_on_with(opened).then_some(stage)
    }
}

impl OpenSong {
    /// The names of this agent's tries that couldn't be given back. Only once.
    pub(crate) fn lost_tries(&mut self, who: &Who) -> Vec<String> {
        self.lost_tries.remove(who).unwrap_or_default()
    }
}
