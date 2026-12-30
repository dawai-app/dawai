//! Where the song stops by itself, and what keeps it going past that. "At the end of the song" in plan/core.md has the rules.
//!
//! The end is a moment like any other: `next_moment` has it, so the stage gets there on its exact tick. What's due right there
//! lands first, and only then it's asked whether the song still ends there.
use crate::clock::Clock;
use crate::players::is_on_the_song;
use crate::{Act, Stage, Told};
use song::{Fact, Id, Kind, Record, Value};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

/// What can move the song's end.
pub(crate) const MOVES_IT: &[Kind] = &[Kind::Clip, Kind::Song];

/// Whether this can move the song's end.
pub(crate) fn moves_the_end(fact: &Fact) -> bool {
    MOVES_IT.contains(&fact.id().kind())
}

/// The running tick on which the song stops by itself with its end here, by this clock.
pub(crate) fn stops_by(clock: &Clock, end: Option<Ticks>) -> Option<Ticks> {
    let end = end?;
    let now = clock.now();
    // Bars that go round before the end, or right at it, keep the song from ever stopping there. It's in them, or comes to them.
    let round = clock.course().goes_round();
    if round.is_some_and(|(from, _)| from <= end.max(now.song)) {
        return None;
    }
    // So it goes straight on until there.
    Some(Ticks(now.running.0 + (end.0 - now.song.0).max(0)))
}

/// Where the song ends once some of what waits has landed. It only follows the clips and the end that those touch, because a song
/// can have thousands of clips.
pub(crate) struct EndToCome {
    set: Option<Ticks>,
    /// Where the last clip ends that none of them touches.
    others: Option<Ticks>,
    /// Where each of the others is, and how long. Nothing if it isn't there.
    clips: BTreeMap<Id, [Option<Ticks>; 2]>,
}

fn placed(clip: &Record) -> [Option<Ticks>; 2] {
    ["at", "for"].map(|field| clip.get(field).and_then(Value::time))
}

fn clip_ends([at, long]: [Option<Ticks>; 2]) -> Option<Ticks> {
    Some(Ticks(at?.0.saturating_add(long?.0)))
}

impl EndToCome {
    /// As it is now, for when these edits land.
    pub fn new(stage: &Stage, edits: impl Iterator<Item = u64>) -> EndToCome {
        let touched = |number| stage.landing.still_to_do_to(MOVES_IT, number);
        let sound = stage.sound();
        let ids: BTreeSet<Id> = edits.flat_map(touched).map(Fact::id).collect();
        let clips: BTreeMap<Id, [Option<Ticks>; 2]> = (ids.iter().copied())
            .filter(|id| id.kind() == Kind::Clip)
            .map(|id| (id, sound.get(id).map_or([None, None], placed)))
            .collect();
        let others = match ids.is_empty() {
            true => stage.end,
            false => {
                let others = sound
                    .of(Kind::Clip)
                    .filter(|(id, _)| !clips.contains_key(id));
                others.filter_map(|(_, clip)| clip_ends(placed(clip))).max()
            }
        };
        EndToCome {
            set: sound.set_end(),
            others,
            clips,
        }
    }

    pub fn lands(&mut self, stage: &Stage, edit: u64) {
        for fact in stage.landing.still_to_do_to(MOVES_IT, edit) {
            match fact {
                Fact::Set { id, field, now, .. } if *id == Id::SONG && *field == "end" => {
                    self.set = now.as_ref().and_then(Value::time);
                }
                Fact::Set { id, field, now, .. } => {
                    let Some(clip) = self.clips.get_mut(id) else {
                        continue;
                    };
                    let time = now.as_ref().and_then(Value::time);
                    if *field == "at" {
                        clip[0] = time;
                    } else if *field == "for" {
                        clip[1] = time;
                    }
                }
                Fact::Made(id, clip) => {
                    self.clips.insert(*id, placed(clip));
                }
                Fact::Gone(id, _) => {
                    self.clips.insert(*id, [None, None]);
                }
            }
        }
    }

    pub fn is_at(&self) -> Option<Ticks> {
        let clips = self.clips.values().filter_map(|clip| clip_ends(*clip));
        self.set.or_else(|| clips.chain(self.others).max())
    }
}

/// What somebody has started that keeps the song going past its end, as cues that wait change it.
pub(crate) struct Going {
    tracks: BTreeSet<Id>,
    players: BTreeSet<Id>,
}

impl Going {
    pub fn now(stage: &Stage) -> Going {
        let sound = stage.sound();
        let clips = stage.on_tracks.launched(sound);
        Going {
            tracks: clips
                .filter_map(|(clip, _)| sound.get(clip)?.owner())
                .collect(),
            players: stage.players_on_the_song().collect(),
        }
    }

    pub fn is_changed_by(act: &Act) -> bool {
        matches!(
            act,
            Act::Launch { .. }
                | Act::Silence { .. }
                | Act::Back { .. }
                | Act::StartPlayer { .. }
                | Act::EndPlayer { .. }
        )
    }

    pub fn does(&mut self, stage: &Stage, act: &Act) {
        // The clip or the player can still have to land itself.
        let all = [stage.sound(), stage.song().records()];
        match act {
            Act::Launch { clip } => {
                let clip = all.iter().find_map(|records| records.get(*clip));
                self.tracks.extend(clip.and_then(Record::owner));
            }
            Act::Silence { track } | Act::Back { track: Some(track) } => {
                self.tracks.remove(track);
            }
            Act::Back { track: None } => self.tracks.clear(),
            Act::StartPlayer { player } => {
                if all.iter().any(|records| is_on_the_song(records, *player)) {
                    self.players.insert(*player);
                }
            }
            Act::EndPlayer { player } => {
                self.players.remove(player);
            }
            _ => {}
        }
    }

    pub fn keeps_it(&self) -> bool {
        !self.tracks.is_empty() || !self.players.is_empty()
    }
}

impl Stage {
    /// The running tick on which the song stops by itself, as things are now: where it comes to its end, or right here if it's
    /// past that. None if something keeps it going, or if there's nothing on the timeline and no end is set.
    pub(crate) fn stops_on(&self) -> Option<Ticks> {
        self.stops_on_by(&self.clock)
    }

    /// The same if this were the clock.
    pub(crate) fn stops_on_by(&self, clock: &Clock) -> Option<Ticks> {
        stops_by(clock, self.end.filter(|_| !self.is_kept_going()))
    }

    /// Whether somebody has started what plays on past the song's end wherever that is: a launched clip, or a player that isn't on
    /// a clip. One on a clip is over with that, or goes round with it once it's launched. A change or a cue that waits
    /// doesn't count, nor does a ramp or a hand.
    fn is_kept_going(&self) -> bool {
        self.on_tracks.launched(self.sound()).next().is_some()
            || self.players_on_the_song().next().is_some()
    }

    /// If the song is at its end here or past it, and nothing keeps it going, it stops. If somebody has just pressed Play here, it
    /// begins at the play marker instead, or at its start if it would stop there too. It's asked once everything has landed
    /// that's due, and says whether it did one of those.
    pub(crate) fn may_end(&mut self) -> bool {
        let now = self.now().running;
        if !self.is_playing() || self.stops_on().is_none_or(|at| at > now) {
            return false;
        }
        if self.clock.began == Some(now) {
            self.goes_to(self.play_begins_at());
            return true;
        }
        self.stops();
        // As after a Pause: or the next Play would be stopped or moved by what was asked before.
        self.takes_out_what_turns(&Told::SongEnded);
        true
    }

    /// The song's end has to be known again, because this has landed.
    pub(crate) fn finds_the_end(&mut self) {
        self.end = self.sound().ends_at();
    }
}
