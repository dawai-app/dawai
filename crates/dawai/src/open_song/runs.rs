//! Runs players' code for the stage: it says which loops, a helper runs them one at a time, and the stage is told what each gave.
//! Nothing here waits for a helper, except where the clock is moved in steps: then an answer is always there before the song goes
//! on, so a test is the same every time.
use super::{Moves, OpenSong};
use players::{Answer, Helper, Runner, Stopped};
use std::time::Duration;

/// How long a loop may take by the clock before its helper is ended. A player's own limits are much shorter, and go by processor
/// time.
const PATIENCE: Duration = Duration::from_secs(2);

/// Where players are run.
#[derive(Default)]
pub(super) struct Runs {
    /// How a helper is started. Without it no player can run.
    helper: Option<Helper>,
    /// Nothing until the first loop is asked for.
    runner: Option<Runner>,
    /// How many loops were asked for and aren't answered.
    away: usize,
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
                        let why = "There's no helper to run it in.".into();
                        let went = Err(Stopped::Late(why));
                        came.push(Answer { id, went });
                    }
                }
            }
            for id in self.stage.loops_let_go() {
                if let Some(runner) = &self.runs.runner {
                    runner.let_go(id);
                }
            }
            came.extend(self.runs.answer(waits));
            if came.is_empty() {
                return;
            }
            for Answer { id, went } in came {
                let landed = self.stage.loop_came(id, went);
                self.has_landed(landed.as_ref());
            }
        }
    }
}
