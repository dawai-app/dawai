//! The title of an edit that was one larger action, such as moving a clip: what was done, and not what else it cost. The lines
//! say that.
use super::items::{Item, Items};
use super::names::Side::{self, After, Before};
use super::{counted, listed, short};
use crate::actions::is_held;
use crate::{Deed, Id, Kind, MovedBars, Switched, Value};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use time::Ticks;

/// More tracks than this are only counted.
const MOST_TRACKS: usize = 3;

/// The first half of a cut fill ends one tick early, so that the switch is pressed again for the second: see
/// `SongDraft::cut_held`. It keeps that length when it's moved away from there. To a person it's the whole length, so this is
/// where it ends with that tick. Any length counts that's a tick short of a whole number of 24ths of a beat, whatever made it
/// so: said a thousandth of a beat longer than it is, it misleads nobody.
fn without_the_gap(from: Ticks, until: Ticks) -> Ticks {
    let is_short = (until.0 + 1 - from.0) % (time::TICKS_PER_QUARTER / 24) == 0;
    Ticks(until.0 + i64::from(is_short))
}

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
            Deed::Doubled(clip) => {
                let long = |side| sides.time(side, *clip, "loop");
                let is_double = long(After)?.0 == 2 * long(Before)?.0;
                is_double.then(|| {
                    let [was, is] = [Before, After].map(|side| self.own(side, *clip, "loop"));
                    let clip = sides.subject(After, *clip);
                    format!("doubled the loop of {clip}, from {was} to {is}")
                })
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
            Deed::MovedDrums { settings, from, to } => self.drums_moved(settings, *from, *to),
            Deed::Shaped(clip, with) => {
                let notes = self.all.iter().find_map(|item| match item {
                    Item::Small(small) if small.of == *clip && small.kind == Kind::Note => {
                        // Those that made way for another only count if that's all it did.
                        Some(small.changed)
                            .filter(|n| *n > 0)
                            .or(Some(small.weight()))
                    }
                    _ => None,
                })?;
                let clip = sides.subject(After, *clip);
                Some(format!(
                    "used {with} on {} in {clip}",
                    counted(notes, "note")
                ))
            }
            Deed::Held { of, from, until } => {
                let agrees = self.is(of, *from) && self.is(of, Ticks(until.0 - 1));
                agrees.then(|| format!("held {} {}", self.held(of), self.in_bars(*from, *until)))
            }
            Deed::LetGo { of, from, until } => {
                let agrees = !self.is(of, *from) && !self.is(of, Ticks(until.0 - 1));
                (agrees && self.touches(of)).then(|| {
                    let bars = self.in_bars(*from, *until);
                    format!("cleared the held {} {bars}", self.held(of))
                })
            }
            Deed::MovedHeld { of, from, to } => self.is(of, *to).then(|| {
                let [from, to] = [from, to].map(|at| sides.bar(After, *at));
                format!("moved the held {} from {from} to {to}", self.held(of))
            }),
            Deed::ResizedHeld { of, was, is } => {
                let agrees = self.is(of, is.0) && self.is(of, Ticks(is.1.0 - 1));
                let [was, is] =
                    [was, is].map(|(from, until)| (*from, without_the_gap(*from, *until)));
                let long = |(from, until): (Ticks, Ticks)| until.0 - from.0;
                let how = match long(is).cmp(&long(was)) {
                    Ordering::Less => "shorter",
                    Ordering::Greater => "longer",
                    Ordering::Equal => return None,
                };
                agrees.then(|| {
                    let [was, is] = [was, is].map(|(from, until)| sides.length(After, from, until));
                    format!("made the held {} {how}, from {was} to {is}", self.held(of))
                })
            }
            Deed::MovedBars(moved) => self.agrees_with(moved).then(|| match moved.bars {
                ..0 => {
                    let until = Ticks(moved.at.0 - moved.by.0);
                    format!("removed {}", sides.stretch(Before, moved.at, until))
                }
                bars => format!(
                    "added {} at bar {}",
                    counted(bars as usize, "bar"),
                    moved.bar
                ),
            }),
            Deed::SplitHeld(of, at) => {
                let agrees = self.is(of, *at) && !is_held(sides.now(), of, at.0 - 1);
                agrees.then(|| {
                    format!(
                        "split the held {} at {}",
                        self.held(of),
                        sides.bar(After, *at)
                    )
                })
            }
        }
    }

    /// `moved the drum Kick on Drums from C2 to D2`. Several things can say which note one drum is on: its row, the lowest and
    /// highest note of its Notes box, and its sample. The rows have the names. Without one, it's called what it's in.
    fn drums_moved(&self, settings: &[(Id, String)], from: i64, to: i64) -> Option<String> {
        let sides = &self.sides;
        let is_there = |(id, field): &(Id, String)| {
            let differs = sides.get(Before, *id) != sides.get(After, *id);
            differs && sides.now().value(*id, field) == Some(Value::Whole(to))
        };
        if !settings.iter().all(is_there) {
            return None;
        }
        let track = sides.track(After, settings.first()?.0)?;
        let row = |id: Id| {
            let name = sides.get(After, id)?.get("set.name")?.text()?;
            Some(short(name)).filter(|name| !name.trim().is_empty())
        };
        let rows: BTreeSet<String> = settings.iter().filter_map(|(id, _)| row(*id)).collect();
        let holder = |id: Id| match id.kind() {
            Kind::Entry => sides.owner(After, id).unwrap_or(id),
            _ => id,
        };
        let names = match rows.is_empty() {
            true => {
                let holders = settings
                    .iter()
                    .map(|(id, _)| sides.name(After, holder(*id)));
                holders.collect()
            }
            false => rows,
        };
        let drums = match names.first() {
            Some(name) if names.len() == 1 => format!("the drum {name}"),
            _ => counted(names.len(), "drum"),
        };
        let [from, to] = [from, to].map(|pitch| sides.note(pitch));
        let track = sides.name(After, track);
        Some(format!("moved {drums} on {track} from {from} to {to}"))
    }

    /// Something that was after the place is as much later or earlier now. Or it was in bars that were taken out, and isn't there
    /// any more, or not as long.
    fn agrees_with(&self, moved: &MovedBars) -> bool {
        let sides = &self.sides;
        let (from, by) = (moved.at.0, moved.by.0);
        let place = |side, id| {
            let at = sides.time(side, id, "at")?.0;
            Some((at, sides.time(side, id, "for").map_or(1, |long| long.0)))
        };
        sides.touched().any(|id| {
            let Some((at, long)) = place(Before, id) else {
                return false;
            };
            let is = place(After, id);
            let has_moved = at >= from && is.is_some_and(|(is, _)| is == at + by);
            let was_in = at < from - by && at + long > from;
            has_moved || (was_in && is != Some((at, long)))
        })
    }

    /// Whether this edit changed something of it, and it's held at this moment now.
    fn is(&self, of: &Switched, at: Ticks) -> bool {
        self.touches(of) && is_held(self.sides.now(), of, at.0)
    }

    fn touches(&self, of: &Switched) -> bool {
        let mut within = self.all.iter().flat_map(|item| self.within(item));
        within.any(|id| id == of.node)
    }

    /// `Stutter on Hats`.
    fn held(&self, of: &Switched) -> String {
        let sides = &self.sides;
        let name = sides.name(After, of.node);
        match sides.track(After, of.node) {
            Some(track) => format!("{name} on {}", sides.name(After, track)),
            None => name,
        }
    }

    /// `in bars 7–8`, or `from bar 8, beat 3 to bar 9`.
    fn in_bars(&self, from: Ticks, until: Ticks) -> String {
        let until = without_the_gap(from, until);
        let (bars, is_whole) = self.sides.bars(After, from, until);
        format!("{} {bars}", if is_whole { "in" } else { "from" })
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
