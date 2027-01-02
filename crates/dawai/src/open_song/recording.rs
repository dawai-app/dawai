//! Recording what a person's hands do to settings. The stage knows what's recorded and into which line. Here is when that goes into
//! the song, and that the player hears of it.
use super::OpenSong;
use song::{By, Id, Step, Value, Who};
use stage::{Ask, Asked, LetGo, RecordingOver, Refused, When};
use std::time::{SystemTime, UNIX_EPOCH};

/// Of an edit that was refused nothing is left, so whoever turned a knob has to do it again.
fn not_recorded(refused: Refused) -> Refused {
    match refused {
        Refused::Song(refusal) => Refused::Stage {
            wrong: format!(
                "what you just turned wasn't recorded, because {}",
                refusal.wrong
            ),
            fix: refusal.fix,
        },
        other => other,
    }
}

impl OpenSong {
    /// See [`link::Dawai::records`].
    pub(super) fn records(&mut self, on: bool, by: By) -> Result<RecordingOver, Refused> {
        if on {
            self.stage.starts_recording(&by.who);
            return Ok(RecordingOver::default());
        }
        let over = self.stage.stops_recording(&by).map_err(not_recorded)?;
        self.was_recorded(over.asked.as_ref());
        Ok(over)
    }

    /// It goes off by itself: nobody has a window any more, or the song is about to close. What was recorded goes into the song first.
    pub(super) fn records_no_more(&mut self) {
        if self.stage.recording().is_some() {
            let by = self.recorded_by();
            let _ = self.records(false, by); // if it's refused there's nothing to keep
        }
    }

    /// Puts into the song what's over, or what has gone on for a minute. Says whether there was anything.
    pub(crate) fn writes_what_is_recorded(&mut self) -> bool {
        if !self.stage.has_recorded() {
            return false;
        }
        let by = self.recorded_by();
        // If it's refused, that part is lost, and recording goes on.
        if let Ok(asked) = self.stage.writes_recording(&by) {
            self.was_recorded(asked.as_ref());
        }
        true
    }

    /// The hand is off these, each at this value, and what it did to them is recorded. That goes into the song as one edit, and they
    /// stay where they are until their automation comes to them. `held` has those that do: any other wasn't recorded into anything,
    /// so it's an edit like any other.
    pub(super) fn hands_let_go_recorded(
        &mut self,
        all: &[((Id, String), Value)],
        ask: &Ask,
    ) -> Result<LetGo, Refused> {
        let who = &ask.by.who;
        let mut heard = all.to_vec();
        heard.retain(|((node, id), to)| self.stage.turns(*node, id, to.clone(), who));
        self.hears_now(&heard);
        let all: Vec<_> = all.iter().map(|(which, _)| which.clone()).collect();
        let went = self.stage.lets_go_recording(&all, &ask.by);
        self.were_let_go(&all, who, went)
    }

    /// What came of it. If the song refused what the hand did, the hand is off all the same: the settings stay where they were left,
    /// and whoever turned them is told why that wasn't recorded.
    pub(super) fn were_let_go(
        &mut self,
        all: &[(Id, String)],
        who: &Who,
        went: Result<LetGo, Refused>,
    ) -> Result<LetGo, Refused> {
        match &went {
            Ok(went) => self.was_recorded(went.asked.as_ref()),
            Err(_) => {
                self.holds_still(all, who);
            }
        }
        went.map_err(not_recorded)
    }

    /// An edit from a window. While recording, one that only sets settings is a turn of each, let go at once.
    pub(super) fn edit_in_a_window(
        &mut self,
        steps: Vec<Step>,
        ask: Ask,
    ) -> Result<Option<Asked>, Refused> {
        let is_now = ask.person && matches!(ask.when, None | Some(When::Now));
        let recorded = is_now.then(|| self.stage.records_an_edit(&steps, &ask.by));
        let Some(asked) = recorded.flatten() else {
            return self.edit(steps, ask);
        };
        let under = self.hands.under(&steps);
        self.hands.lose(&under);
        self.was_recorded(asked.as_ref());
        Ok(asked)
    }

    /// Who has a setting is different now, and there can be a new edit.
    fn was_recorded(&mut self, asked: Option<&Asked>) {
        self.has_landed(asked.and_then(|asked| asked.landed.as_ref()));
        self.keep_the_news();
        self.sounds_different(self.stage.now().running);
        self.hand_over();
    }

    /// For what the person did, and nobody asks for just now.
    pub(super) fn recorded_by(&self) -> By {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let date = since.map_or(0, |since| since.as_millis() as i64);
        let bar = self.stage.time_map().bar_beat(self.stage.now().song).bar;
        By::new(&self.you.who, date, bar)
    }
}
