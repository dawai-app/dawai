//! A song that's closed while dawai runs, and opened again later. Its stage is put aside meanwhile, so that what was played and not
//! kept is still there: the log with all that "Keep" goes by, what a hand, a ramp or a player left somewhere, what's launched and
//! soloed, and a tempo that was moved. "Another song and back" in plan/core.md has the rules.
use crate::Stage;
use crate::log::What;
use crate::players::Turned;
use song::{Song, Who};

impl Stage {
    /// Another song is opened by `who`, and this one is paused already. **Nothing may move by itself when it's back,** perhaps an
    /// hour later: what waits as a cue is taken out, running players end, and a ramp ends where it is. Edits that wait stay, and land by
    /// the usual rules.
    ///
    /// No recording counts as loaded any more, because their sound isn't kept.
    pub fn rests(&mut self, who: &Who) {
        self.step_begins();
        // One that the stage made itself only keeps the loop going.
        self.queue.retain(|_, item| item.cue.is_none() || item.own);
        let were = self.settings_were();
        let mut turned = Turned::default();
        self.ends_players_of(|_| true, who, &mut turned);
        self.forgets_the_runner();
        self.ends_ramps_of(|_| true);
        self.macros_move_the_tempo(who);
        self.ends_the_tempo_ramp();
        self.players_go_on(&were, &mut turned);
        self.goes_there_soon();
        self.nothing_is_loaded();
        self.notes(None, None, What::Itself);
        // Whoever is told of it hears that another song is open, in words of their own.
        self.take_news();
        self.is_ahead_by(0);
    }

    /// The song has been `opened` again, and this stage goes on with it, if it's the same as when this one was put aside. Otherwise it
    /// says no, and is of no use any more.
    pub fn goes_on_with(&mut self, opened: &Song) -> bool {
        self.song.goes_on_as(opened)
    }
}
