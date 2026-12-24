//! What's performed beside the song: never saved in it, undone or exported. "Performing" in plan/core.md has the rules.
//!
//! So far that's what each track plays.
use crate::Stage;
use song::{Id, Kind, Records, Who};
use std::collections::BTreeMap;
use time::Ticks;

/// What a track was told to play, and who did that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OnTrack {
    /// Its clips on the timeline.
    #[default]
    Timeline,
    /// One clip, round and round.
    Clip {
        clip: Id,
        /// The running tick it was launched on. A jump leaves that as it is, so the clip stays in step.
        since: Ticks,
        by: Who,
    },
    Nothing {
        by: Who,
    },
}

/// One line of the list of what each track plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackPlays {
    pub track: Id,
    pub plays: OnTrack,
    /// The clip it was told to play isn't on it any more, so it's silent. If that's undone, the clip plays on, in step.
    pub is_gone: bool,
}

impl OnTrack {
    pub(crate) fn clip(&self) -> Option<Id> {
        match self {
            OnTrack::Clip { clip, .. } => Some(*clip),
            OnTrack::Timeline | OnTrack::Nothing { .. } => None,
        }
    }
}

/// What each track plays. One that isn't in here plays the timeline.
#[derive(Clone, Debug, Default)]
pub(crate) struct OnTracks(BTreeMap<Id, OnTrack>);

impl OnTracks {
    pub fn set(&mut self, track: Id, plays: OnTrack) {
        match plays {
            OnTrack::Timeline => self.0.remove(&track),
            plays => self.0.insert(track, plays),
        };
    }

    pub fn of(&self, track: Id) -> &OnTrack {
        self.0.get(&track).unwrap_or(&OnTrack::Timeline)
    }

    /// The tracks that don't follow the timeline.
    pub fn away(&self) -> Vec<Id> {
        self.0.keys().copied().collect()
    }

    /// Whether any track was told to play this clip, also if it's gone: it's heard again as soon as an undo that brings it back
    /// lands, so that has to wait for its moment.
    pub fn is_launched(&self, clip: Id) -> bool {
        self.0.values().any(|plays| plays.clip() == Some(clip))
    }

    fn line(&self, track: Id, sound: &Records) -> TrackPlays {
        let plays = self.of(track).clone();
        let is_on_it = |clip| sound.get(clip).is_some_and(|r| r.owner() == Some(track));
        TrackPlays {
            track,
            is_gone: plays.clip().is_some_and(|clip| !is_on_it(clip)),
            plays,
        }
    }
}

impl Stage {
    /// What each track plays, for every track that's sounding.
    pub fn tracks(&self) -> Vec<TrackPlays> {
        let tracks = self.sound().of(Kind::Track);
        tracks
            .map(|(track, _)| self.on_tracks.line(track, self.sound()))
            .collect()
    }

    /// From now on this track plays that. It changes nothing in the song.
    pub fn plays_on(&mut self, track: Id, plays: OnTrack) {
        self.on_tracks.set(track, plays);
    }
}
