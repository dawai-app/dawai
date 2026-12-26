//! What's performed beside the song: never saved in it, undone or exported. "Performing" in plan/core.md has the rules.
//!
//! So far that's what each track plays, which tracks are soloed, and in `taken` the settings that aren't set by the song now.
use crate::log::What;
use crate::{Act, Stage};
use song::{Id, Kind, Records, Who};
use std::collections::BTreeMap;
use time::Ticks;
use translator::{Performed, Plays, unheard_but};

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
    /// Where the song was when it was told that. Nothing if it plays the timeline.
    pub told_at: Option<Ticks>,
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

/// What each track plays, and where the song was when it was told so. One that isn't in here plays the timeline.
#[derive(Clone, Debug, Default)]
pub(crate) struct OnTracks(BTreeMap<Id, (OnTrack, Ticks)>);

fn is_on(sound: &Records, clip: Id, track: Id) -> bool {
    let clip = sound.get(clip);
    clip.is_some_and(|clip| clip.owner() == Some(track))
}

impl OnTracks {
    pub fn set(&mut self, track: Id, plays: OnTrack, told_at: Ticks) {
        match plays {
            OnTrack::Timeline => self.0.remove(&track),
            plays => self.0.insert(track, (plays, told_at)),
        };
    }

    pub fn of(&self, track: Id) -> &OnTrack {
        self.0
            .get(&track)
            .map_or(&OnTrack::Timeline, |(plays, _)| plays)
    }

    /// The tracks that don't follow the timeline.
    pub fn away(&self) -> Vec<Id> {
        self.0.keys().copied().collect()
    }

    /// Whether any track was told to play this clip, also if it's gone: it's heard again as soon as an undo that brings it back
    /// lands, so that has to wait for its moment.
    pub fn is_launched(&self, clip: Id) -> bool {
        let mut all = self.0.values();
        all.any(|(plays, _)| plays.clip() == Some(clip))
    }

    /// The clips that go round, and the running tick each was launched on. One that isn't on its track any more doesn't.
    pub fn launched(&self, sound: &Records) -> impl Iterator<Item = (Id, Ticks)> {
        self.0
            .iter()
            .filter_map(move |(track, (plays, _))| match plays {
                OnTrack::Clip { clip, since, .. } if is_on(sound, *clip, *track) => {
                    Some((*clip, *since))
                }
                _ => None,
            })
    }

    fn line(&self, track: Id, sound: &Records) -> TrackPlays {
        let plays = self.of(track).clone();
        TrackPlays {
            track,
            told_at: self.0.get(&track).map(|(_, at)| *at),
            is_gone: plays.clip().is_some_and(|clip| !is_on(sound, clip, track)),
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

    /// Everything that's performed, for the translator, and for a player that began when the running clock said `began`.
    ///
    /// **This is the one place where the stage's running ticks become the player's own,** which count from its beginning. A
    /// clip that was launched before that has played since a tick below 0.
    pub fn performed(&self, began: Ticks) -> Performed {
        let each = self.on_tracks.0.iter().map(|(track, (plays, _))| {
            let plays = match plays {
                OnTrack::Timeline => Plays::Timeline,
                OnTrack::Nothing { .. } => Plays::Nothing,
                OnTrack::Clip { clip, since, .. } => Plays::Clip {
                    clip: *clip,
                    since: Ticks(since.0 - began.0),
                },
            };
            (*track, plays)
        });
        Performed {
            tracks: each.collect(),
            settings: self.settings_for(began).into_iter().collect(),
            players: self.by_players(began).collect(),
            ..Performed::default()
        }
    }

    /// Changes what a track plays, now. Gives the tracks that play something else by it, or the same from its beginning.
    pub(crate) fn puts_on(&mut self, act: &Act, by: &Who) -> Vec<Id> {
        let by = by.clone();
        let (tracks, plays) = match act {
            Act::Launch { clip } => {
                let since = self.now().running;
                let track = self.sound().get(*clip).and_then(|clip| clip.owner());
                let clip = *clip;
                (
                    track.into_iter().collect(),
                    OnTrack::Clip { clip, since, by },
                )
            }
            Act::Silence { track } => match self.on_tracks.of(*track) {
                OnTrack::Nothing { .. } => return vec![],
                _ => (vec![*track], OnTrack::Nothing { by }),
            },
            Act::Back { track } => {
                let mut away = self.on_tracks.away();
                away.retain(|one| track.is_none_or(|track| track == *one));
                (away, OnTrack::Timeline)
            }
            Act::Play { .. }
            | Act::Stop
            | Act::Loop(_)
            | Act::Solo { .. }
            | Act::Unsolo { .. }
            | Act::GiveBack { .. }
            | Act::AutomationOn { .. }
            | Act::Ramp { .. }
            | Act::EndRamp { .. }
            | Act::RampTempo { .. }
            | Act::EndTempoRamp
            | Act::GiveTempoBack
            | Act::StartPlayer { .. }
            | Act::EndPlayer { .. }
            | Act::Restart { .. } => {
                return vec![];
            }
        };
        let at = self.now().song;
        for track in &tracks {
            self.on_tracks.set(*track, plays.clone(), at);
        }
        tracks
    }

    /// The tracks that are soloed, with who did it. It stays through a pause, a jump and another player, and anyone can take
    /// it off again. **One that isn't sounding doesn't count until it's back,** and isn't in here: its edit is still waiting
    /// to land, or it was removed.
    pub fn soloed(&self) -> Vec<(Id, Who)> {
        let sounding = |(track, _): &(&Id, &Who)| self.sound().get(**track).is_some();
        let all = self.soloed.iter().filter(sounding);
        all.map(|(track, by)| (*track, by.clone())).collect()
    }

    /// The same without who did it: what the translator's `shut_all_but` is given for the copy that's sounding. Only tracks
    /// that are there may go to it, or it shuts everything.
    pub fn heard_alone(&self) -> Vec<Id> {
        self.soloed().into_iter().map(|(track, _)| track).collect()
    }

    /// The tracks that nothing is heard of because others are soloed. None if nothing is.
    pub fn unheard_by_solo(&self) -> Vec<Id> {
        unheard_but(self.sound(), &self.heard_alone())
    }

    /// Solos a track or takes that off, now. Says whether anything is different by it. Being soloed doesn't un-mute a track.
    pub(crate) fn solos(&mut self, act: &Act, by: &Who) -> bool {
        match act {
            // Whoever did it first stays the one who did.
            Act::Solo { track } if !self.soloed.contains_key(track) => {
                self.soloed.insert(*track, by.clone());
                true
            }
            Act::Unsolo { track: Some(track) } => self.soloed.remove(track).is_some(),
            Act::Unsolo { track: None } => !std::mem::take(&mut self.soloed).is_empty(),
            _ => false,
        }
    }

    /// From now on this track plays that. It changes nothing in the song.
    pub fn plays_on(&mut self, track: Id, plays: OnTrack) {
        self.step_begins();
        self.on_tracks.set(track, plays, self.now().song);
        self.players_were_moved();
        self.notes(None, None, What::Itself);
    }
}
