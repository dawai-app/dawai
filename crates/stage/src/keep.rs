//! "Keep what I'm hearing": the last bars, as performed, become clips on the timeline. "Keep" in plan/tools.md has the rules.
//!
//! [`Stage::would_keep`] works it out from the log and the song, and changes nothing. [`Stage::steps_to_keep`] makes the steps of
//! one edit from that. So what's asked first and what's then done are the same.
//!
//! So far it's clips and their notes. Settings that were moved come once the log has them.
use crate::{Ask, Asked, OnTrack, Refused, Stage, When, time_map};
use song::{Id, Kind, NewClip, Records, Refusal, SongDraft, Step};
use std::collections::BTreeMap;
use time::{Line, Ticks, TimeMap};

mod bars;
mod heard;
mod write;
use bars::Bars;
use heard::{Placed, listen, timeline};

/// Which bars of what was heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichBars {
    /// So many, up to the last bar line.
    Last(usize),
    /// These of the song, the last time they were heard.
    OfTheSong { from: Ticks, until: Ticks },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToKeep {
    pub bars: WhichBars,
    /// The running tick of the press. What came after it doesn't count, so the bars stay the same while someone decides.
    pub moment: Ticks,
    /// A bar line of the song. `None` is where it was heard.
    pub at: Option<Ticks>,
}

/// What a keep does, or would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Keep {
    /// The running ticks it was heard on.
    pub heard: (Ticks, Ticks),
    pub bars: usize,
    /// The most that could be kept from this moment.
    pub most: usize,
    /// Where it goes in the song.
    pub at: Ticks,
    pub until: Ticks,
    /// The clips that go, or lose a part.
    pub replaces: Vec<Replaced>,
    /// Automation of clips that isn't kept, because the clip was written out: the track, the node and its setting.
    pub left_out: Vec<(Id, Id, String)>,
    /// For each track that's written: from and until.
    over: BTreeMap<Id, Vec<(Ticks, Ticks)>>,
    puts: Vec<NewClip>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub track: Id,
    pub clip: Id,
    /// Nothing of it is left, so its players go too.
    pub is_whole: bool,
    pub players: Vec<Id>,
}

/// Why there's nothing to keep, or not like that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantKeep {
    /// Not one whole bar was heard.
    NothingYet,
    /// It's too long ago. This many can still be kept.
    TooLongAgo { most: usize },
    /// Those bars of the song weren't all heard in one go.
    NotHeard,
    /// The song jumped or went round, or the bars there are others by now, so it has to be said where it goes.
    NeedsAPlace { most: usize },
    /// It has to begin on a bar line, and end on one.
    NotOnABar,
    /// Nothing differed from the song.
    NothingNew { most: usize },
}

fn is_line(map: &TimeMap, at: Ticks) -> bool {
    at >= Ticks(0) && map.next(Line::Bar, at) == at
}

impl Stage {
    /// What keeping this would do. Nothing changes, and no number is used.
    pub fn would_keep(&self, wish: &ToKeep) -> Result<Keep, CantKeep> {
        let song = self.song.records();
        let all = Bars::heard(self, wish.moment);
        let most = all.whole.len();
        let (from, to, bars) = match wish.bars {
            WhichBars::Last(count) => {
                if most < count && all.are_more {
                    return Err(CantKeep::TooLongAgo { most });
                }
                let bars = &all.whole[..count.min(most)];
                let (Some((_, to)), Some((from, _))) = (bars.first(), bars.last()) else {
                    return Err(CantKeep::NothingYet);
                };
                (*from, *to, bars.len())
            }
            WhichBars::OfTheSong { from, until } => {
                let (from, to) = all.of_the_song(from, until).ok_or(CantKeep::NotHeard)?;
                (from, to, all.count(from, to))
            }
        };
        let map = time_map(song);
        // Where they were in the song, if it went straight on.
        let place = all.apart(from, to).map(|apart| Ticks(from - apart));
        let end = |at: Ticks| Ticks(at.0 + to - from);
        let at = match (wish.at, place) {
            (Some(at), _) => at,
            (None, Some(at)) if is_line(&map, at) && is_line(&map, end(at)) => at,
            (None, _) => return Err(CantKeep::NeedsAPlace { most }),
        };
        if !is_line(&map, at) || !is_line(&map, end(at)) {
            return Err(CantKeep::NotOnABar);
        }
        let tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
        let heard = listen(self, &tracks, from, to).ok_or(CantKeep::TooLongAgo { most })?;
        let mut keep = Keep {
            heard: (Ticks(from), Ticks(to)),
            bars,
            most,
            at,
            until: end(at),
            replaces: vec![],
            left_out: vec![],
            over: BTreeMap::new(),
            puts: vec![],
        };
        for (track, spans) in heard {
            keep.writes(track, &spans, place != Some(at), song);
        }
        if keep.over.is_empty() {
            return Err(CantKeep::NothingNew { most });
        }
        keep.says_what_it_replaces(song);
        Ok(keep)
    }

    /// The steps that do it. They're for an edit that lands right away: which part of a clip that's cut in two goes on playing is
    /// only known for now.
    pub fn steps_to_keep(&mut self, keep: &Keep) -> Result<Vec<Step>, Refusal> {
        let here = self.now().song;
        let follows = |track: &Id| *self.on_tracks.of(*track) == OnTrack::Timeline;
        let follow: Vec<Id> = keep.over.keys().copied().filter(follows).collect();
        self.make_steps(|song| {
            let mut draft = song.draft();
            for (track, ranges) in &keep.over {
                let here = Some(here).filter(|_| follow.contains(track));
                for range in ranges {
                    clears(&mut draft, *track, *range, here)?;
                }
            }
            for clip in &keep.puts {
                draft.put_clip(clip.clone())?;
            }
            Ok(draft.steps().to_vec())
        })
    }

    /// Keeps it, right now. It changes nothing that's heard.
    pub fn keep(&mut self, keep: &Keep, ask: Ask) -> Result<Option<Asked>, Refused> {
        let steps = self.steps_to_keep(keep)?;
        self.edit(steps, ask.at(When::Now))
    }
}

fn players_on(song: &Records, clip: Id) -> Vec<Id> {
    song.naming_of(clip, Kind::Player).collect()
}

/// Makes room on a track. If that cuts a clip in two and the song is in the second part, the clip's players go on there. If it's
/// in neither, or the track plays something else, they stay with the first.
fn clears(
    draft: &mut SongDraft<'_>,
    track: Id,
    (from, until): (Ticks, Ticks),
    here: Option<Ticks>,
) -> Result<(), Refusal> {
    let clips = timeline(draft.records(), track);
    let goes_on = |clip: &&Placed| {
        let is_cut_in_two = clip.at < from.0 && clip.until > until.0;
        is_cut_in_two && here.is_some_and(|here| until <= here && here.0 < clip.until)
    };
    let players = match clips.iter().find(goes_on) {
        Some(clip) => players_on(draft.records(), clip.id),
        None => vec![],
    };
    draft.clear(&[track], from, until)?;
    let after = timeline(draft.records(), track);
    let second = after.iter().find(|clip| clip.at == until.0);
    for player in players {
        if let Some(second) = second {
            draft.step(Step::set(player, "on", second.id))?;
        }
    }
    Ok(())
}
