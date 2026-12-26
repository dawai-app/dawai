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

    /// The hand is off a setting, at this value. If what it did is recorded, that goes into the song, and the setting stays where it is
    /// until its automation comes to it. Nothing if it isn't recorded, or not into anything: then it's an edit like any other.
    pub(super) fn hand_lets_go_recorded(
        &mut self,
        node: Id,
        setting: &str,
        to: &Value,
        ask: &Ask,
    ) -> Option<Result<Option<Asked>, Refused>> {
        if !self.stage.records_the_hand_on(node, setting) {
            return None;
        }
        let who = &ask.by.who;
        if self.stage.turns(node, setting, to.clone(), who) {
            self.hears_now(node, setting, to);
        }
        let went = self.stage.lets_go_recording(node, setting, &ask.by);
        self.was_let_go(node, setting, who, went)
    }

    /// What came of it. If the song refused what the hand did, the hand is off all the same: the setting stays where it was left,
    /// and whoever turned it is told why that wasn't recorded.
    pub(super) fn was_let_go(
        &mut self,
        node: Id,
        setting: &str,
        who: &Who,
        went: Result<LetGo, Refused>,
    ) -> Option<Result<Option<Asked>, Refused>> {
        match went {
            Ok(went) => {
                self.was_recorded(went.asked.as_ref());
                went.is_held.then_some(Ok(went.asked))
            }
            Err(refused) => {
                self.holds_still(node, setting, who);
                Some(Err(not_recorded(refused)))
            }
        }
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
    fn recorded_by(&self) -> By {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let date = since.map_or(0, |since| since.as_millis() as i64);
        let bar = self.stage.time_map().bar_beat(self.stage.now().song).bar;
        By::new(&self.you.who, date, bar)
    }
}
