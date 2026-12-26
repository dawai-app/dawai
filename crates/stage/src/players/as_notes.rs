//! "Keep as notes": the last loop that a clip's player gave, as notes for that clip. Whoever asks writes them in one edit, and
//! [`Ask::ending`](crate::Ask::ending) stops the player where that lands. "Performing" in plan/core.md has the rules.
use super::{Ended, Is, On, Turned};
use crate::{Landed, Stage};
use song::{Id, NewNote, ReplaceNotes, Who};
use time::Ticks;

/// Why a player has no notes to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoNotes {
    NotRunning,
    /// It's on a setting or on the song.
    NotOnAClip,
    /// Its clip is out of the song already, and still heard.
    ClipIsGone,
    /// No loop it gave notes for has played from its start to its end since the player was started, or none as long as the
    /// clip's loop is now.
    NotYet,
    /// Its loop gives only settings.
    OnlySettings,
}

impl Stage {
    /// The notes that this player gave for the last loop that was heard in full since it was started, in place of those in its
    /// clip. One that was late played what's written, so that isn't it.
    pub fn notes_to_keep(&self, player: Id) -> Result<ReplaceNotes, NoNotes> {
        let Some(runs) = self.players.runs.get(&player) else {
            return Err(match self.players.has(player) {
                true => NoNotes::NotYet,
                false => NoNotes::NotRunning,
            });
        };
        let Some(On::Clip(clip)) = self.on(player) else {
            return Err(NoNotes::NotOnAClip);
        };
        let record = self.song.records().get(clip).ok_or(NoNotes::ClipIsGone)?;
        let long = record.get("loop").and_then(|long| long.time());
        let its = self.loops_played().filter(|one| {
            (one.player, one.clip) == (player, Some(clip))
                && Some(one.long) == long
                && one.from >= runs.since
                && one.from <= one.begins
                && one.until >= Some(Ticks(one.begins.0 + one.long.0))
        });
        let last = its.filter(|one| one.notes.is_some());
        let last = last.max_by_key(|one| one.begins);
        let Some((one, notes)) = last.and_then(|one| Some((one, one.notes.as_ref()?))) else {
            let is = runs.now.as_ref().map(|now| &now.is);
            return Err(match is {
                Some(Is::Given { notes, .. }) if notes.is_none() => NoNotes::OnlySettings,
                _ => NoNotes::NotYet,
            });
        };
        let notes = notes.iter().map(|note| NewNote {
            at: note.at,
            pitch: note.key.into(),
            // Where its loop ended, what it held was let go. In the clip it'd ring on into the next time round.
            len: note.long.min(Ticks(one.long.0 - note.at.0)),
            vel: note.velocity.into(),
        });
        Ok(ReplaceNotes {
            clip,
            // What's past the end of the loop isn't heard, and stays.
            stretch: Some((Ticks(0), one.long)),
            notes: notes.collect(),
        })
    }

    /// Stops a player together with an edit that was just made, so that both are heard at once. `landed` is what that did.
    pub(crate) fn ends_with_an_edit(
        &mut self,
        player: Id,
        landed: Option<Landed>,
        by: &Who,
    ) -> Option<Landed> {
        let were = self.settings_were();
        let mut turned = Turned::default();
        self.stops_player(player, by, Ended::By, &mut turned);
        self.players_go_on(&were, &mut turned);
        self.sounds_since(landed, turned, &[])
    }
}
