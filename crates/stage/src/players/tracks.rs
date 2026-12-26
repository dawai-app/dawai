//! Which player gives a track its notes. "Performing" in plan/core.md has the rules.
use super::{Is, Loop, LoopHeard, Notes, Now, On, Runs, Sounding, Turned};
use crate::{OnTrack, Stage};
use song::{Id, Kind, Records};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::Ticks;
use translator::Note;

/// The player that has a track.
pub(super) struct Gives {
    pub player: Id,
    /// Nothing while its loop isn't ready. Then what's written plays, and nobody behind it steps in.
    pub plays: Option<Loop>,
}

/// A track whose notes a player gives, also if that's silence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackGiven {
    pub track: Id,
    /// The one on the clip that the track plays, or one on the song.
    pub player: Id,
    /// Its loop isn't ready, so what's written plays. The player keeps its place.
    pub is_late: bool,
}

impl Notes {
    pub fn is_none(&self) -> bool {
        matches!(self, Notes::None)
    }

    fn of_clip(&self) -> Option<&Arc<[Note]>> {
        match self {
            Notes::Clip(notes) => Some(notes),
            Notes::None | Notes::Tracks(_) => None,
        }
    }

    fn of_track(&self, track: Id) -> Option<&Arc<[Note]>> {
        match self {
            Notes::Tracks(all) => all.get(&track),
            Notes::None | Notes::Clip(_) => None,
        }
    }
}

impl Stage {
    /// The player that gives a track its notes now. **Nothing else decides that.** The clip's own comes first if it gives notes, and
    /// then those on the song that give this track some, the one that was started last before the others.
    pub(super) fn gives_notes(&self, track: Id) -> Option<Gives> {
        self.own_player(track)
            .or_else(|| self.player_on_song(track))
    }

    /// The one on the clip that this track plays.
    fn own_player(&self, track: Id) -> Option<Gives> {
        let mut all = self.players.runs.iter().filter_map(|(player, runs)| {
            let now = runs.now.as_ref()?;
            let clip = self.clip_of(*player)?;
            if self.track_of_player(*player) != Some(track) {
                return None;
            }
            let plays = match &now.is {
                Is::Given { notes, .. } => Some(Loop {
                    player: *player,
                    clip: Some(clip),
                    round: now.round,
                    notes: notes.of_clip()?.clone(),
                }),
                Is::Waits { .. } | Is::Written => {
                    (!runs.held.is_empty()).then_some(())?;
                    None
                }
            };
            Some(Gives {
                player: *player,
                plays,
            })
        });
        all.next()
    }

    /// A track that somebody stopped stays silent, and so does one whose launched clip was taken out.
    fn player_on_song(&self, track: Id) -> Option<Gives> {
        self.sound().get(track)?;
        match self.on_tracks.of(track) {
            OnTrack::Timeline => {}
            OnTrack::Clip { clip, .. } => {
                let clip = self.sound().get(*clip)?;
                (clip.owner() == Some(track)).then_some(())?;
            }
            OnTrack::Nothing { .. } => return None,
        }
        self.on_song_for(track)
    }

    /// The player on the song that a clip would get its notes from if its track played it now, instead of what's written in it.
    /// Nothing if it has a running player of its own, because that comes first, unless its loop now gives only settings.
    pub fn in_place_of(&self, clip: Id) -> Option<Id> {
        let only_sets = |runs: &Runs| {
            let is = runs.now.as_ref().map(|now| &now.is);
            matches!(is, Some(Is::Given { notes, .. }) if notes.is_none())
        };
        let mut runs = self.players.runs.iter();
        if runs.any(|(player, runs)| self.clip_of(*player) == Some(clip) && !only_sets(runs)) {
            return None;
        }
        let records = self.song().records();
        let track = records.get(clip).and_then(|clip| clip.owner())?;
        self.on_song_for(track).map(|gives| gives.player)
    }

    /// Of those on the song that give this track notes, or gave it some and are late, the one that was started last.
    fn on_song_for(&self, track: Id) -> Option<Gives> {
        let all = self.players.runs.iter().filter_map(|(player, runs)| {
            (self.on(*player)? == On::Song).then_some(())?;
            let now = runs.now.as_ref()?;
            let plays = match &now.is {
                Is::Given { notes, .. } => Some(Loop {
                    player: *player,
                    clip: None,
                    round: now.round,
                    notes: notes.of_track(track)?.clone(),
                }),
                Is::Waits { .. } | Is::Written => {
                    runs.held.contains(&track).then_some(())?;
                    None
                }
            };
            let player = *player;
            Some((runs.start, Gives { player, plays }))
        });
        all.max_by_key(|(start, _)| *start).map(|(_, one)| one)
    }

    /// The tracks that a player may be on: those of the clips that have one, and those that players on the song gave notes for.
    fn tracks_with_players(&self) -> BTreeSet<Id> {
        let runs = self.players.runs.iter();
        let mut all: BTreeSet<Id> = runs
            .clone()
            .filter_map(|(player, _)| self.track_of_player(*player))
            .collect();
        for (_, runs) in runs {
            all.extend(&runs.held);
            if let Some(Now {
                is:
                    Is::Given {
                        notes: Notes::Tracks(tracks),
                        ..
                    },
                ..
            }) = &runs.now
            {
                all.extend(tracks.keys());
            }
        }
        all
    }

    /// Which player gives each track its notes now. A track that plays what's written, and isn't waiting for a player, isn't here.
    pub fn given(&self) -> Vec<TrackGiven> {
        let all = self.tracks_with_players().into_iter();
        let each = all.filter_map(|track| {
            let gives = self.gives_notes(track)?;
            Some(TrackGiven {
                track,
                player: gives.player,
                is_late: gives.plays.is_none(),
            })
        });
        each.collect()
    }

    /// The tracks that this player's loop gives notes for while another has them, and which one that is. Also if that one is late.
    pub fn not_heard(&self, player: Id) -> Vec<(Id, Id)> {
        let runs = self.players.runs.get(&player);
        let Some(Is::Given { notes, .. }) = runs.and_then(|runs| Some(&runs.now.as_ref()?.is))
        else {
            return vec![];
        };
        let tracks: Vec<Id> = match notes {
            Notes::None => vec![],
            Notes::Clip(_) => self.track_of_player(player).into_iter().collect(),
            Notes::Tracks(all) => all.keys().copied().collect(),
        };
        let each = tracks.into_iter().filter_map(|track| {
            let other = self.gives_notes(track)?.player;
            (other != player).then_some((track, other))
        });
        each.collect()
    }

    /// The loop that each track plays, of those that a player gives notes for.
    pub(super) fn loops_now(&self) -> Sounding {
        let all = self.tracks_with_players().into_iter();
        let each = all.filter_map(|track| Some((track, self.gives_notes(track)?.plays?)));
        each.collect()
    }

    /// The loop of a player that each track is in, for the log: also one that isn't ready, and one on a clip that only gives
    /// settings.
    pub(crate) fn loops_heard(&self) -> Vec<LoopHeard> {
        let tracks = self.tracks_with_players().into_iter();
        let each = tracks.filter_map(|track| {
            let gives = self.gives_notes(track);
            let plays = gives.as_ref().and_then(|gives| gives.plays.clone());
            let on_its_clip = || {
                let mut all = self.players.runs.iter();
                let one = all.find(|(player, runs)| {
                    runs.now.is_some() && self.track_of_player(**player) == Some(track)
                });
                one.map(|(player, _)| *player)
            };
            let player = gives.map(|gives| gives.player).or_else(on_its_clip)?;
            let now = self.players.runs.get(&player)?.now.as_ref()?;
            Some(LoopHeard {
                track,
                clip: self.clip_of(player),
                player,
                n: now.n,
                begins: Ticks(now.round.from.0 + now.round.apart),
                long: now.round.long,
                over: *self.players.over.get(&track)?,
                notes: plays.map(|plays| plays.notes),
            })
        });
        each.collect()
    }

    /// Which tracks play another loop than before, or none any more, and what's over there by that.
    pub(super) fn compares_loops(&mut self, turned: &mut Turned) {
        let now = self.now().running;
        // An edit can have moved a clip to a track where nobody has played yet, in the middle of a loop.
        for track in self.tracks_with_players() {
            self.over_on(Some(track), None);
        }
        let (had, has) = (&self.players.sounding, self.loops_now());
        let joined = std::mem::take(&mut self.players.joined);
        let is_on_song = |one: Option<&Loop>| one.is_some_and(|one| one.clip.is_none());
        let mut over = vec![];
        for track in had.keys().chain(has.keys()) {
            let (was, is) = (had.get(track), has.get(track));
            if was == is {
                continue;
            }
            turned.loops.insert(*track);
            // Where a clip's own player begins or ends in the middle of the song's loop, the notes before are let go too.
            if (is_on_song(was) || is_on_song(is)) && !joined.contains(track) {
                over.push(*track);
            }
        }
        // Without a player there, what it had sounding ends, also if it was taken out.
        let played = self.tracks_with_players();
        let left = had.keys().filter(|track| !played.contains(track));
        let left: Vec<Id> = left.copied().collect();
        self.players.sounding = has;
        for track in over {
            if !turned.afresh.contains(&track) && !left.contains(&track) {
                self.over_on(Some(track), Some(now));
            }
        }
        for track in left {
            self.begins_afresh(Some(track), turned);
        }
    }

    /// The tracks where this one is heard.
    pub(super) fn heard_on(&self, player: Id) -> BTreeSet<Id> {
        let all = self.players.sounding.iter();
        let its = all.filter(|(_, one)| one.player == player);
        its.map(|(track, _)| *track).collect()
    }

    /// Which track each name stands for in what sounds.
    pub(super) fn called(&self) -> BTreeMap<String, Id> {
        called(self.sound())
    }
}

/// Which track each name stands for. Nobody can give notes for a name that two have.
pub(super) fn called(song: &Records) -> BTreeMap<String, Id> {
    let mut all = BTreeMap::new();
    for (track, _) in song.of(Kind::Track).filter(|(id, _)| *id != Id::MAIN) {
        let name = song.name(track).unwrap_or_default().to_string();
        all.insert(name, track);
    }
    all
}
