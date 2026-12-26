//! Which line moves a setting where the song is, and when playing comes to a place of it.
use super::{Place, Which};
use crate::players::Plays;
use crate::taken::curves_of;
use crate::{OnTrack, Stage};
use song::Id;
use time::Ticks;

/// The curve that something is written into: a clip's, by how that clip plays, or the arrangement's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub clip: Option<(Id, Plays)>,
}

impl Line {
    const SONG: Line = Line { clip: None };

    pub fn owner(&self) -> Option<Id> {
        self.clip.map(|(clip, _)| clip)
    }

    /// Where in the line that is. In a clip it's the clip's own time.
    pub fn at(&self, song: Ticks, running: Ticks) -> Ticks {
        match &self.clip {
            Some((_, plays)) => {
                let at = if plays.is_launched { running } else { song };
                Ticks((at.0 - plays.zero).rem_euclid(plays.long))
            }
            None => song,
        }
    }
}

impl Stage {
    /// The clips with a curve for this setting that their track plays, or comes to.
    fn clips_that_move(&self, (node, id): &Which) -> Vec<(Id, Plays)> {
        let sound = self.sound();
        let clips = curves_of(sound, *node, id).filter_map(|curve| sound.get(curve)?.owner());
        let plays = clips.filter_map(|clip| Some((clip, self.plays_at_any_length(clip)?)));
        plays.collect()
    }

    /// The line that moves this setting now, or would if it weren't off. If there's none it's the launched clip's, for a setting on
    /// its track, and otherwise the song's. Nothing if its track plays nothing.
    pub(super) fn line_now(&self, which: &Which) -> Option<Line> {
        let sound = self.sound();
        let track = sound.track_of(which.0);
        let on = track.map_or(&OnTrack::Timeline, |track| self.on_tracks.of(track));
        let is_there = |clip: Id| sound.get(clip).is_some_and(|clip| clip.owner() == track);
        let launched = match on {
            OnTrack::Timeline => None,
            OnTrack::Clip { clip, .. } if is_there(*clip) => Some(*clip),
            OnTrack::Clip { .. } | OnTrack::Nothing { .. } => return None,
        };
        let now = self.now();
        let is_on = |(_, plays): &(Id, Plays)| match plays.is_launched {
            true => plays.is_on(now.running.0),
            false => plays.is_on(now.song.0),
        };
        if let Some(clip) = self.clips_that_move(which).into_iter().find(is_on) {
            return Some(Line { clip: Some(clip) });
        }
        let is_the_songs = |curve: Id| sound.get(curve).is_some_and(|one| one.owner().is_none());
        if curves_of(sound, which.0, &which.1).any(is_the_songs) {
            return Some(Line::SONG);
        }
        let new = launched.and_then(|clip| Some((clip, self.plays_at_any_length(clip)?)));
        Some(new.map_or(Line::SONG, |clip| Line { clip: Some(clip) }))
    }

    /// The next running tick, from this one on, on which another line can begin to move it while nothing else happens: at the ends
    /// of timeline clips that have one, and where the song goes back.
    pub(super) fn next_line(&self, which: &Which, from: Ticks) -> Option<Ticks> {
        let clips = self.clips_that_move(which).into_iter();
        let clips = clips.filter(|(_, plays)| !plays.is_launched);
        let ends: Vec<i64> = clips
            .flat_map(|(_, plays)| [plays.from, plays.to])
            .collect();
        if ends.is_empty() {
            return None;
        }
        let find = |x: Ticks, _| {
            ends.iter()
                .filter(|at| **at >= x.0)
                .min()
                .map(|at| Ticks(*at))
        };
        let back = self.clock.next_round(Ticks(from.0 - 1));
        self.clock.find(from, find).into_iter().chain(back).min()
    }

    /// The next running tick, from this one on, on which playing comes to a place of a line. It's later than when the knob was taken
    /// there. Nothing if it never does, as things are now.
    pub(super) fn comes_to(&self, which: &Which, place: &Place, from: Ticks) -> Option<Ticks> {
        let from = from.max(Ticks(place.taken.0 + 1));
        let at = place.at.0;
        let Some(clip) = place.clip else {
            // Where a clip has a line of its own, this one isn't heard.
            let mut clips = self.clips_that_move(which).into_iter();
            let is_hidden = clips.any(|(_, plays)| plays.is_launched || plays.is_on(at));
            let find = |x: Ticks, _| (x.0 <= at).then_some(Ticks(at));
            return (!is_hidden).then(|| self.clock.find(from, find)).flatten();
        };
        let plays = self.plays_at_any_length(clip)?;
        if at >= plays.long {
            return None;
        }
        let next = |x: i64| {
            let x = x.max(plays.from);
            Ticks(x + (at - (x - plays.zero)).rem_euclid(plays.long))
        };
        match plays.is_launched {
            true => Some(next(from.0)),
            false => {
                let find = |x: Ticks, _| Some(next(x.0)).filter(|at| at.0 < plays.to);
                self.clock.find(from, find)
            }
        }
    }
}
