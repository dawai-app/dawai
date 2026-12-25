//! The line in front of the runner. It takes one loop at a time, so one that takes long holds up those behind it. **A player is
//! only stopped for what it does itself,** so here is what each loop had to wait for.
use players::{Gave, Stopped};
use song::Id;

/// A loop that the runner has, or is about to get, and hasn't answered.
#[derive(Clone, Debug)]
pub(super) struct InLine {
    id: u64,
    pub player: Id,
    /// Asked for long enough ahead.
    early: bool,
    /// How many samples had been played when no other player was before it any more.
    first_since: Option<i64>,
    /// It has counted as late already, or its player isn't the one any more that asked for it.
    is_settled: bool,
    is_let_go: bool,
}

impl InLine {
    /// Whether how it went counts as late, and whether that's for running out of its own time. One that held up the others always
    /// does, also if it had waited itself, or two that are stuck could excuse each other for ever.
    pub fn is_late(&self, went: &Result<Gave, Stopped>) -> Option<bool> {
        match went {
            _ if self.is_settled => None,
            Err(Stopped::OutOfTime { .. }) => Some(true),
            Err(Stopped::Late(_)) => self.early.then_some(false),
            _ => None,
        }
    }
}

/// In the order they were asked for.
#[derive(Clone, Debug, Default)]
pub(super) struct Line(Vec<InLine>);

impl Line {
    pub fn joins(&mut self, id: u64, player: Id, early: bool, played: i64) {
        self.0.push(InLine {
            id,
            player,
            early,
            first_since: None,
            is_settled: false,
            is_let_go: false,
        });
        self.moves_up(played);
    }

    /// The runner is done with this one.
    pub fn leaves(&mut self, id: u64, played: i64) -> Option<InLine> {
        let at = self.0.iter().position(|one| one.id == id)?;
        let one = self.0.remove(at);
        self.moves_up(played);
        Some(one)
    }

    fn moves_up(&mut self, played: i64) {
        let Some(first) = self.0.first().map(|one| one.player) else {
            return;
        };
        for one in self.0.iter_mut().take_while(|one| one.player == first) {
            one.first_since.get_or_insert(played);
        }
    }

    /// Whether other players kept it from having so many samples for itself until now.
    pub fn was_held_up(&self, id: u64, played: i64, samples: f64) -> bool {
        let one = self.0.iter().find(|one| one.id == id);
        let first_since = one.map(|one| one.first_since);
        first_since.is_some_and(|since| since.is_none_or(|at| ((played - at) as f64) < samples))
    }

    /// This one has counted, so what comes of it doesn't any more.
    pub fn settles(&mut self, id: u64) {
        let mut all = self.0.iter_mut();
        if let Some(one) = all.find(|one| one.id == id) {
            one.is_settled = true;
        }
    }

    /// Whatever its loops did, that's over.
    pub fn forgets(&mut self, player: Id) {
        for one in self.0.iter_mut().filter(|one| one.player == player) {
            one.is_settled = true;
        }
    }

    /// Those that nobody wants any more, each once.
    pub fn lets_go(&mut self, is_wanted: impl Fn(u64) -> bool) -> Vec<u64> {
        let all = self.0.iter_mut();
        let over = all.filter(|one| !one.is_let_go && !is_wanted(one.id));
        over.map(|one| {
            one.is_let_go = true;
            one.id
        })
        .collect()
    }
}
