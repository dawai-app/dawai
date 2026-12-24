//! Runs players' code for the stage: it says which loops, a helper runs them one at a time, and the stage is told what each gave.
//! Nothing here waits for a helper, except where the clock is moved in steps: then an answer is always there before the song goes
//! on, so a test is the same every time.
use super::{Moves, OpenSong};
use players::{Answer, Ask, Gave, Helper, Runner, Stopped};
use std::time::Duration;
use tools::TriedLoops;

/// How long a loop may take by the clock before its helper is ended. A player's own limits are much shorter, and go by processor
/// time.
const PATIENCE: Duration = Duration::from_secs(2);

const NO_HELPER: &str = "There's no helper to run it in.";

/// From this number on, a loop is only tried. The stage counts its own from 1.
const TRIED: u64 = 1 << 63;

/// Loops that somebody only wants to know of.
struct Tries {
    first: u64,
    went: Vec<Option<Result<Gave, Stopped>>>,
    told: TriedLoops,
}

/// Where players are run.
#[derive(Default)]
pub(super) struct Runs {
    /// How a helper is started. Without it no player can run.
    helper: Option<Helper>,
    /// Nothing until the first loop is asked for.
    runner: Option<Runner>,
    /// How many loops were asked for and aren't answered.
    away: usize,
    tries: Vec<Tries>,
    /// How many loops were tried so far.
    tried: u64,
}

impl Runs {
    /// For another song. What was asked for the last one is of no use, so it ends with its runner.
    pub fn for_another_song(&mut self) -> Runs {
        Runs {
            helper: self.helper.take(),
            ..Runs::default()
        }
    }

    fn runner(&mut self) -> Option<&Runner> {
        if self.runner.is_none() {
            let helper = self.helper.clone()?;
            self.runner = Some(Runner::new(helper, PATIENCE));
        }
        self.runner.as_ref()
    }

    /// Whether an answer is still to come.
    pub fn is_busy(&self) -> bool {
        self.away > 0
    }

    /// How a loop went that was only tried. Once all of them are there, whoever asked is told.
    fn was_tried(&mut self, id: u64, went: Result<Gave, Stopped>) {
        let is_it = |tries: &Tries| {
            let end = tries.first + tries.went.len() as u64;
            (tries.first..end).contains(&id)
        };
        let Some(at) = self.tries.iter().position(is_it) else {
            return;
        };
        let tries = &mut self.tries[at];
        tries.went[(id - tries.first) as usize] = Some(went);
        if tries.went.iter().all(Option::is_some) {
            let Tries { went, told, .. } = self.tries.remove(at);
            told(went.into_iter().flatten().collect());
        }
    }

    fn answer(&mut self, waits: bool) -> Option<Answer> {
        let runner = self.runner.as_ref().filter(|_| self.away > 0)?;
        let answer = match waits {
            // It ends each one itself long before that.
            true => runner.wait(PATIENCE * 10),
            false => runner.answer(),
        };
        self.away -= usize::from(answer.is_some());
        answer
    }
}

impl OpenSong {
    /// This is how the helper is started that runs players. Without one, no player can start.
    pub fn runs_players_by(self, helper: Helper) -> OpenSong {
        let runs = Runs {
            helper: Some(helper),
            ..Runs::default()
        };
        OpenSong { runs, ..self }
    }

    /// Runs these loops after those that are about to play, and hands over how they went.
    pub(crate) fn tries_players(
        &mut self,
        loops: Vec<Ask>,
        told: TriedLoops,
    ) -> Result<(), String> {
        let first = TRIED + self.runs.tried;
        let runner = self.runs.runner().ok_or(NO_HELPER)?;
        let count = loops.len();
        for (id, ask) in (first..).zip(loops) {
            runner.try_out(id, ask);
        }
        self.runs.away += count;
        self.runs.tried += count as u64;
        self.runs.tries.push(Tries {
            first,
            went: (0..count).map(|_| None).collect(),
            told,
        });
        self.players_go_on();
        Ok(())
    }

    /// Has the loops run that begin soon, and passes on what has come of those before.
    pub(super) fn players_go_on(&mut self) {
        let waits = matches!(self.moves, Moves::Steps);
        loop {
            let moved = self.stage.loops_moved();
            self.has_landed(moved.as_ref());
            let mut came = vec![];
            for (id, ask) in self.stage.loops_to_run() {
                match self.runs.runner() {
                    Some(runner) => {
                        runner.play(id, ask);
                        self.runs.away += 1;
                    }
                    None => {
                        let went = Err(Stopped::Late(NO_HELPER.into()));
                        came.push(Answer { id, went });
                    }
                }
            }
            came.extend(self.runs.answer(waits));
            if came.is_empty() {
                return;
            }
            for Answer { id, went } in came {
                if id >= TRIED {
                    self.runs.was_tried(id, went);
                    continue;
                }
                let landed = self.stage.loop_came(id, went);
                self.has_landed(landed.as_ref());
            }
        }
    }
}
