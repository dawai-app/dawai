//! The title of an edit that was one larger action, such as moving a clip: what was done, and not what else it cost. The lines
//! say that.
use super::items::{Item, Items};
use super::names::Side::{self, After, Before};
use super::{counted, listed};
use crate::{Deed, Id, Kind};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use time::Ticks;

/// More tracks than this are only counted.
const MOST_TRACKS: usize = 3;

impl Items<'_> {
    /// Nothing if what changed doesn't agree. Then the title is made from that alone.
    pub(super) fn title_of_deed(&self, deed: &Deed) -> Option<String> {
        let sides = &self.sides;
        match deed {
            Deed::Moved(clips) => self.clips_moved(clips),
            Deed::MovedMarks(marks) => self.mark_moved(marks),
            Deed::Copied(copies) => self.clips_copied(copies),
            Deed::Put(clip) => self.is_new(*clip).then(|| self.title(&Item::Made(*clip))),
            Deed::Trimmed(clip) => {
                let long = |side| sides.time(side, *clip, "for");
                let how = match long(After)?.cmp(&long(Before)?) {
                    Ordering::Less => "shorter",
                    Ordering::Greater => "longer",
                    Ordering::Equal => return None,
                };
                let [was, is] = [Before, After].map(|side| self.own(side, *clip, "for"));
                let clip = sides.subject(After, *clip);
                Some(format!("made {clip} {how}, from {was} to {is}"))
            }
            Deed::Split(clip, second) => {
                let there = sides.get(Before, *clip).is_some() && self.is_new(*second);
                let at = || self.own(After, *second, "at");
                there.then(|| format!("split {} at {}", sides.subject(Before, *clip), at()))
            }
            Deed::Cleared {
                tracks,
                from,
                until,
            } => {
                let within = self.all.iter().flat_map(|item| self.within(item));
                let touched: BTreeSet<Id> = within.collect();
                let mut tracks = tracks.clone();
                tracks.retain(|track| touched.contains(track));
                let is_empty = |track: &Id| !self.has_a_clip_in(*track, *from, *until);
                let agrees = self.has_several() && !tracks.is_empty();
                (agrees && tracks.iter().all(is_empty)).then(|| {
                    let bars = sides.stretch(After, *from, *until);
                    format!("cleared {bars} of {}", self.these_tracks(tracks))
                })
            }
            Deed::CopiedBars {
                from,
                until,
                to,
                copies,
            } => {
                let agrees = self.has_several() && copies.iter().all(|copy| self.is_new(*copy));
                let tracks = self.tracks(After, copies.iter().copied());
                (agrees && !tracks.is_empty()).then(|| {
                    let bars = sides.stretch(After, *from, *until);
                    let to = sides.bar(After, *to);
                    format!("copied {bars} of {} to {to}", self.these_tracks(tracks))
                })
            }
            Deed::CopiedTrack(track, copy) => self.is_new(*copy).then(|| {
                let [track, copy] = [track, copy].map(|id| sides.name(sides.there(*id), *id));
                format!("copied the track {track} as {copy}")
            }),
        }
    }

    /// Only for one of them: several are counted, as ever.
    fn mark_moved(&self, marks: &[Id]) -> Option<String> {
        match self.moved_of(marks)[..] {
            [mark] => Some(self.title(&Item::Moved(mark))),
            _ => None,
        }
    }

    /// Those of these that are somewhere else now.
    fn moved_of(&self, ids: &[Id]) -> Vec<Id> {
        let moved = self.all.iter().filter_map(|item| match item {
            Item::Moved(id) if ids.contains(id) => Some(*id),
            _ => None,
        });
        moved.collect()
    }

    fn clips_moved(&self, clips: &[Id]) -> Option<String> {
        let moved = self.moved_of(clips);
        match moved[..] {
            [] => None,
            [clip] => Some(self.title(&Item::Moved(clip))),
            _ => {
                let from = self.tracks(Before, moved.iter().copied());
                Some(format!("moved {}", self.several("from", &from, &moved)))
            }
        }
    }

    fn clips_copied(&self, copies: &[(Id, Id)]) -> Option<String> {
        let sides = &self.sides;
        let there =
            |(clip, copy): &&(Id, Id)| self.is_new(*copy) && sides.get(Before, *clip).is_some();
        let (old, new): (Vec<Id>, Vec<Id>) = copies.iter().filter(there).copied().unzip();
        match (&old[..], &new[..]) {
            ([clip, ..], [copy]) => {
                let track = sides.owner(After, *copy);
                let track = track.filter(|_| track != sides.owner(Before, *clip));
                let on = track.map(|track| format!(" on {}", sides.name(After, track)));
                Some(format!(
                    "copied {} to {}{}",
                    sides.subject(Before, *clip),
                    self.clip_place(After, *copy),
                    on.unwrap_or_default()
                ))
            }
            ([], _) | (_, []) => None,
            _ => {
                let from = self.tracks(Before, old.into_iter());
                Some(format!("copied {}", self.several("on", &from, &new)))
            }
        }
    }

    /// `3 clips on Chord to bar 9`, or `3 clips from Chord to bar 9 on Bass`: by where the first of them is now.
    fn several(&self, word: &str, from: &[Id], now: &[Id]) -> String {
        let sides = &self.sides;
        let clips = counted(now.len(), "clip");
        let at = |clip: &Id| sides.time(After, *clip, "at").unwrap_or(Ticks(i64::MAX));
        let first = now.iter().copied().min_by_key(at);
        let place = first.map_or(String::new(), |first| self.clip_place(After, first));
        let to = self.tracks(After, now.iter().copied());
        let name = |track: Id| sides.name(sides.there(track), track);
        match (from, &to[..]) {
            ([was], [is]) if was == is => format!("{clips} on {} to {place}", name(*is)),
            ([was], [is]) => format!("{clips} {word} {} to {place} on {}", name(*was), name(*is)),
            _ => {
                let all: BTreeSet<Id> = from.iter().chain(&to).copied().collect();
                format!("{clips} on {} to {place}", counted(all.len(), "track"))
            }
        }
    }

    /// The tracks these clips are on, each once.
    fn tracks(&self, side: Side, clips: impl Iterator<Item = Id>) -> Vec<Id> {
        let mut all = vec![];
        for track in clips.filter_map(|clip| self.sides.owner(side, clip)) {
            if !all.contains(&track) {
                all.push(track);
            }
        }
        all
    }

    /// `Bass and Hats`, or `5 tracks`.
    fn these_tracks(&self, tracks: Vec<Id>) -> String {
        if tracks.len() > MOST_TRACKS {
            return counted(tracks.len(), "track");
        }
        let name = |track: Id| self.sides.name(self.sides.there(track), track);
        listed(tracks.into_iter().map(name).collect())
    }

    /// If only one thing changed, the title from that alone says more: which clip it was. Whoever is shown a change with one line
    /// isn't shown the line.
    fn has_several(&self) -> bool {
        self.all.len() > 1
    }

    fn is_new(&self, id: Id) -> bool {
        let [was, is] = [Before, After].map(|side| self.sides.get(side, id).is_some());
        is && !was
    }

    fn has_a_clip_in(&self, track: Id, from: Ticks, until: Ticks) -> bool {
        let mut clips = self.sides.now().naming_of(track, Kind::Clip);
        clips.any(|clip| {
            let time = |field| self.sides.time(After, clip, field);
            let ends = time("at").zip(time("for"));
            ends.is_some_and(|(at, long)| at < until && from.0 < at.0 + long.0)
        })
    }
}
