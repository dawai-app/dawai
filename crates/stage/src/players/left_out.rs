//! Which players a file leaves out. "Exporting plays the song" in plan/core.md has the rule.
use super::{On, is_too_short};
use crate::{Stage, Taker};
use song::{Id, Value};
use time::Ticks;

/// A running player whose notes or settings are heard, and are in no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub player: Id,
    /// The track of its clip or its setting. Nothing for one on the song.
    pub track: Option<Id>,
    /// Where its clip is on the timeline, from here to there. A file without any of that misses nothing of it. Nothing for one
    /// that every file misses: it's on a setting or the song, or its clip was launched.
    pub between: Option<(Ticks, Ticks)>,
}

impl LeftOut {
    fn is_missed(&self, bars: Option<(Ticks, Ticks)>, stems: bool) -> bool {
        let is_there = match (self.between, bars) {
            (Some((from, to)), Some((first, end))) => from < end && first < to,
            _ => true,
        };
        is_there && !(stems && self.track == Some(Id::MAIN))
    }
}

impl Stage {
    /// Every running player that a file leaves out, in the order they were made. A file goes by the song, so this does too. One
    /// that nobody hears isn't here: its clip is in the grid and doesn't play, or a hand or a ramp has its setting.
    pub fn players_left_out(&self) -> Vec<LeftOut> {
        let song = self.song.records();
        let all = self.players.runs.keys().filter_map(|&player| {
            let (track, between) = match On::of(song, player)? {
                On::Song => (None, None),
                On::Setting(which) => {
                    let line = self.in_force(self.taken.0.get(&which)?);
                    (line.by == Taker::Player { player }).then_some(())?;
                    (song.track_of(which.0), None)
                }
                On::Clip(clip) if is_too_short(song, clip) => return None,
                On::Clip(clip) => {
                    let track = song.get(clip)?.owner();
                    let time = |field| song.value(clip, field).as_ref().and_then(Value::time);
                    let between = match self.on_tracks.is_launched(clip) {
                        true => None,
                        false => {
                            let at = time("at")?;
                            Some((at, Ticks(at.0 + time("for")?.0)))
                        }
                    };
                    (track, between)
                }
            };
            Some(LeftOut {
                player,
                track,
                between,
            })
        });
        all.collect()
    }

    /// Those that a file of these bars misses, or of the whole song. **The one rule for that,** beside
    /// [`Stage::apart_from_a_file`]. A window goes by [`LeftOut::between`] itself, while someone still chooses the bars.
    pub fn left_out_of_a_file(&self, bars: Option<(Ticks, Ticks)>, stems: bool) -> Vec<LeftOut> {
        let mut all = self.players_left_out();
        all.retain(|one| one.is_missed(bars, stems));
        all
    }
}
