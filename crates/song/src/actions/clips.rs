//! What a person or an agent does with whole clips. "Clips" in plan/song-format.md has the rules.
//!
//! All of these go the same way: first the clips get their new places, and then whatever else is there makes way. So clips that
//! move or are copied together are never in each other's way.
use super::copy::belonging;
use super::{Along, CurveOf, Deed, NewNote, PutPoints, SongDraft, Switched, refuse};
use crate::{Id, Kind, LONGEST, Record, Records, Refusal, Step, Timed, Value, Why};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

/// Where a clip goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipAt {
    /// On a track's timeline. If nobody says how long, it stays as long as it is. One from the Clips grid plays its loop once.
    Song {
        track: Id,
        at: Ticks,
        long: Option<Ticks>,
    },
    Grid {
        track: Id,
        row: RowAt,
    },
}

/// A row of the Clips grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowAt {
    In(Id),
    /// The first where the track has no clip, or a new one if there's none, as in [`RowAt::New`].
    Free(String),
    /// A new one at the end, with this name, or the next free one if it's taken.
    New(String),
}

/// A clip with everything in it, such as one that was cut and is put back somewhere.
#[derive(Clone, Debug, PartialEq)]
pub struct NewClip {
    pub name: String,
    /// How long before it repeats.
    pub repeats: Ticks,
    /// How far into the loop it starts.
    pub from: Ticks,
    pub notes: Vec<NewNote>,
    pub curves: Vec<NewCurve>,
    /// Only shown, and only in the Clips grid: beats in a bar, and which note is a beat.
    pub signature: Option<(i64, i64)>,
    pub to: ClipAt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewCurve {
    /// Also one on another track: it's found on the clip's track then, as for a clip that's copied there.
    pub node: Id,
    pub setting: String,
    pub points: Vec<Timed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Put {
    pub clip: Id,
    /// Each node and setting with a curve that has no place on the clip's track.
    pub left_out: Vec<(Id, String)>,
}

/// If this clip is split, the second part is the clip itself, with its players and whatever still waits for it, and the first is
/// the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondStays {
    pub clip: Id,
    /// The first part is in [`Outcome::cut`](crate::Outcome::cut) then, so that it isn't there before what waits for the clip.
    pub first_waits: bool,
}

/// The clips on the timelines of some tracks from here until just before there, again from `to` on.
#[derive(Clone, Debug)]
pub struct CopyBars {
    pub tracks: Vec<Id>,
    pub from: Ticks,
    pub until: Ticks,
    pub to: Ticks,
    pub along: Along,
    /// The switches that are held for a moment, as in [`SongDraft::insert_bars`]. They only count for what comes along.
    pub fills: Vec<Switched>,
}

type Fields = Vec<(&'static str, Option<Value>)>;

/// Where a clip on the timeline is.
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub at: i64,
    pub until: i64,
}

/// Some time of a clip's, or a point's. In a draft it can still lack one, or have one that no song has, because that's only looked at when it's
/// all done. Neither counts, so whatever is worked out from these fits.
pub(super) fn time_of(record: &Record, field: &str) -> Option<i64> {
    let time = record.get(field)?.time()?.0;
    (-LONGEST..=LONGEST).contains(&time).then_some(time)
}

impl Span {
    pub fn of(clip: &Record) -> Option<Span> {
        let at = time_of(clip, "at")?;
        let until = at + time_of(clip, "for")?;
        Some(Span { at, until })
    }

    fn meets(self, other: Span) -> bool {
        self.at < other.until && other.at < self.until
    }
}

/// Only a step of the same edit can leave a clip like that.
pub(super) fn unfinished<T>(clip: Id) -> Result<T, Refusal> {
    refuse(
        "that clip has no `from`, `loop` or track yet",
        "Give a clip all it needs before you change where it plays",
        Why::NotAllowed,
        clip,
    )
}

/// How far into its loop a clip is, this much later.
fn later(clip: &Record, by: i64) -> Option<Ticks> {
    let from = time_of(clip, "from")?;
    if by == 0 {
        return Some(Ticks(from));
    }
    let repeats = time_of(clip, "loop")?.max(1);
    Some(Ticks((from + by).rem_euclid(repeats)))
}

fn signature(record: &Record) -> Option<(Value, Value)> {
    Some((record.get("top")?.clone(), record.get("bottom")?.clone()))
}

impl Records {
    /// The node that a curve for this one and its setting is for, in a clip on this track. `None` if it has no place there, so
    /// [`SongDraft::put_clip`] would leave it out.
    pub fn curved_on(&self, node: Id, setting: &str, track: Id) -> Option<Id> {
        let node = same_on(self, node, track)?;
        let setting = crate::lookup::node(self, node)?.setting(setting)?;
        setting.can_be_automated().then_some(node)
    }
}

/// The same node on another track: the track's own for one of those, and otherwise the only one of that type and name.
fn same_on(records: &Records, node: Id, track: Id) -> Option<Id> {
    if records.track_of(node) == Some(track) {
        return Some(node);
    }
    let is = |node: &Record| {
        let name = node.get("name").filter(|_| node.get("own").is_none());
        (
            node.get("is").cloned(),
            node.get("own").is_some(),
            name.cloned(),
        )
    };
    let wanted = is(records.get(node)?);
    let same = records.of(Kind::Node);
    let mut same =
        same.filter(|(id, node)| is(node) == wanted && records.track_of(*id) == Some(track));
    let first = same.next()?.0;
    same.next().is_none().then_some(first)
}

/// Each curve of a clip, and the node it's for on another track. Nothing if it has none there.
fn curves_on(records: &Records, clip: Id, track: Id) -> Vec<(Id, Option<Id>)> {
    let mut taken = BTreeSet::new();
    let all = records.naming_of(clip, Kind::Curve);
    let all = all.filter_map(|curve| Some((curve, records.get(curve)?)));
    let all = all.map(|(id, curve)| {
        let node = curve.get("node").and_then(Value::id);
        let node = node.and_then(|node| same_on(records, node, track));
        let setting = curve.get("setting").and_then(Value::text);
        // Two that were alike would both go to the one that's there.
        (id, node.filter(|node| taken.insert((*node, setting))))
    });
    all.collect()
}

fn track_of(to: &ClipAt) -> Id {
    match to {
        ClipAt::Song { track, .. } | ClipAt::Grid { track, .. } => *track,
    }
}

pub(super) fn is_a_stretch(from: Ticks, until: Ticks, on: Id) -> Result<(), Refusal> {
    if Ticks(0) <= from && from < until {
        return Ok(());
    }
    refuse(
        "a stretch begins at the start or later, and ends after that",
        "Choose another start or end",
        Why::NotAllowed,
        on,
    )
}

impl SongDraft<'_> {
    /// Puts a new clip somewhere, with its notes and curves.
    pub fn put_clip(&mut self, new: NewClip) -> Result<Put, Refusal> {
        self.larger(|draft| {
            let clip = draft.new_id(Kind::Clip);
            let mut fields = vec![
                ("name", new.name.as_str().into()),
                ("loop", Value::Time(new.repeats)),
                ("from", Value::Time(new.from)),
            ];
            let place = draft.place(None, &new.to, new.repeats)?;
            let is_in_the_grid = matches!(new.to, ClipAt::Grid { .. });
            if let Some((top, bottom)) = new.signature.filter(|_| is_in_the_grid) {
                fields.extend([("top", top.into()), ("bottom", bottom.into())]);
            }
            let place = place.into_iter();
            fields.extend(place.filter_map(|(field, value)| Some((field, value?))));
            draft.step(Step::make(clip, fields))?;
            draft.put_notes(clip, new.notes)?;
            let (track, mut left_out) = (track_of(&new.to), vec![]);
            let mut taken = BTreeSet::new();
            for curve in new.curves {
                let node = draft.records().curved_on(curve.node, &curve.setting, track);
                let of = node.map(|node| CurveOf {
                    node,
                    setting: curve.setting.clone(),
                    clip: Some(clip),
                });
                match of.filter(|of| taken.insert((of.node, of.setting.clone()))) {
                    Some(of) => {
                        let (points, jump) = (curve.points, false);
                        draft.put_points(PutPoints { of, points, jump })?;
                    }
                    None => left_out.push((curve.node, curve.setting)),
                }
            }
            draft.others_make_way(&BTreeSet::from([clip]))?;
            Ok((Put { clip, left_out }, Deed::Put(clip)))
        })
    }

    /// Moves clips, all at once. On another track a clip keeps the curves that have a place there. The others go.
    pub fn move_clips(&mut self, moves: &[(Id, ClipAt)]) -> Result<(), Refusal> {
        self.larger(|draft| {
            for (clip, to) in moves {
                let repeats = draft.repeats(*clip)?;
                let place = draft.place(Some(*clip), to, repeats)?;
                for (curve, node) in curves_on(draft.records(), *clip, track_of(to)) {
                    match node {
                        Some(node) => draft.set_fields(curve, [("node", node.into())])?,
                        None => {
                            draft.left_out.push(curve);
                            draft.step(Step::Remove(curve))?;
                        }
                    }
                }
                for (field, value) in place {
                    match value {
                        Some(value) => draft.set_fields(*clip, [(field, value)])?,
                        None if draft.records().value(*clip, field).is_some() => {
                            draft.step(Step::clear(*clip, field))?;
                        }
                        None => {}
                    }
                }
            }
            let clips: Vec<Id> = moves.iter().map(|(clip, _)| *clip).collect();
            draft.others_make_way(&clips.iter().copied().collect())?;
            Ok(((), Deed::Moved(clips)))
        })
    }

    /// Copies clips with everything in them, all at once, and gives the copies in the same order. Players stay with the first, and
    /// so do curves that have no place on another track: [`crate::Outcome::left_out`].
    pub fn copy_clips(&mut self, copies: &[(Id, ClipAt)]) -> Result<Vec<Id>, Refusal> {
        self.larger(|draft| {
            let mut new = vec![];
            for (clip, to) in copies {
                let repeats = draft.repeats(*clip)?;
                let place = draft.place(Some(*clip), to, repeats)?;
                let copy = draft.copy_clip(*clip, track_of(to), place)?;
                draft.copied.push((*clip, copy));
                new.push(copy);
            }
            draft.others_make_way(&new.iter().copied().collect())?;
            let old = copies.iter().map(|(clip, _)| *clip);
            let deed = Deed::Copied(old.zip(new.iter().copied()).collect());
            Ok((new, deed))
        })
    }

    /// Makes a clip on the timeline start or end somewhere else. Its notes stay where they are in the song, and none is lost: what
    /// was cut off is there again when it's made longer.
    pub fn trim_clip(&mut self, clip: Id, at: Ticks, until: Ticks) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.on_the_timeline(clip)?;
            is_a_stretch(at, until, clip)?;
            draft.trim(clip, at.0, until.0)?;
            draft.others_make_way(&BTreeSet::from([clip]))?;
            Ok(((), Deed::Trimmed(clip)))
        })
    }

    /// Makes two of a clip on the timeline. The first part is the clip itself, and keeps its players. Gives the second.
    pub fn split_clip(&mut self, clip: Id, at: Ticks) -> Result<Id, Refusal> {
        self.larger(|draft| {
            let span = draft.on_the_timeline(clip)?;
            if at.0 <= span.at || span.until <= at.0 {
                return refuse(
                    "a clip is split somewhere inside it",
                    "Choose a place after its start and before its end",
                    Why::NotAllowed,
                    clip,
                );
            }
            let second = draft.second_part(clip, at.0, span.until)?;
            draft.trim(clip, span.at, at.0)?;
            Ok((second, Deed::Split(clip, second)))
        })
    }

    /// Takes away the clips on these timelines from here until just before there. One that goes past an end is trimmed, and one
    /// that goes past both is split as in [`SongDraft::split_clip`]. The song's automation stays.
    pub fn clear(&mut self, tracks: &[Id], from: Ticks, until: Ticks) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.clear_around(tracks, from, until, None)?;
            let tracks = tracks.to_vec();
            let deed = Deed::Cleared {
                tracks,
                from,
                until,
            };
            Ok(((), deed))
        })
    }

    /// The same, but of this clip the second part can stay the clip itself.
    pub fn clear_around(
        &mut self,
        tracks: &[Id],
        from: Ticks,
        until: Ticks,
        second_stays: Option<SecondStays>,
    ) -> Result<(), Refusal> {
        self.whole(|draft| {
            for track in tracks {
                draft.is_a_track(*track)?;
                is_a_stretch(from, until, *track)?;
                let (at, until) = (from.0, until.0);
                let bars = Span { at, until };
                draft.make_way(*track, bars, &BTreeSet::new(), second_stays)?;
            }
            Ok(())
        })
    }

    /// Gives the copies. Of a clip that goes past an end, only the part inside is copied. Where there was nothing to copy, what's
    /// there stays. The automation that comes along is in the new place all of what it was in the old one.
    pub fn copy_bars(&mut self, copy: CopyBars) -> Result<Vec<Id>, Refusal> {
        self.larger(|draft| {
            let bars = Span {
                at: copy.from.0,
                until: copy.until.0,
            };
            let lines = draft.lines_along(&copy)?;
            let mut new = BTreeSet::new();
            for track in copy.tracks.into_iter().collect::<BTreeSet<_>>() {
                draft.is_a_track(track)?;
                is_a_stretch(copy.from, copy.until, track)?;
                for (clip, span) in draft.clips_in(track, bars) {
                    let (from, until) = (span.at.max(bars.at), span.until.min(bars.until));
                    let to = copy.to.0 + from - bars.at;
                    let piece = draft.piece(clip, from, until, to)?;
                    draft.copied.push((clip, piece));
                    new.insert(piece);
                }
            }
            draft.others_make_way(&new)?;
            draft.put_lines(lines)?;
            let new: Vec<Id> = new.into_iter().collect();
            let deed = Deed::CopiedBars {
                from: copy.from,
                until: copy.until,
                to: copy.to,
                copies: new.clone(),
            };
            Ok((new, deed))
        })
    }

    pub(super) fn is_a_track(&self, track: Id) -> Result<(), Refusal> {
        if track.kind() == Kind::Track && self.records().get(track).is_some() {
            return Ok(());
        }
        let wrong = format!("there's no track {track}");
        refuse(wrong, "Name a track that's there", Why::NotThere, track)
    }

    pub(super) fn repeats(&self, clip: Id) -> Result<Ticks, Refusal> {
        let there = self.records().get(clip);
        let there = there.filter(|_| clip.kind() == Kind::Clip);
        match there.and_then(|clip| clip.get("loop")?.time()) {
            Some(repeats) => Ok(repeats),
            None => {
                let wrong = format!("there's no clip {clip}");
                refuse(wrong, "Name a clip that's there", Why::NotThere, clip)
            }
        }
    }

    fn on_the_timeline(&self, clip: Id) -> Result<Span, Refusal> {
        self.repeats(clip)?;
        match self.records().get(clip).and_then(Span::of) {
            Some(span) => Ok(span),
            None => refuse(
                "that clip is in the Clips grid, where it has no start or end",
                "Name one on the timeline, or change how long it is before it repeats",
                Why::NotAllowed,
                clip,
            ),
        }
    }

    /// What a clip's fields are at that place. Those without a value are only for the other kind of place.
    fn place(&mut self, clip: Option<Id>, to: &ClipAt, repeats: Ticks) -> Result<Fields, Refusal> {
        self.is_a_track(track_of(to))?;
        let was = clip.and_then(|clip| self.records().get(clip)).cloned();
        Ok(match to {
            ClipAt::Song { track, at, long } => {
                let was_long = was.and_then(|was| was.get("for")?.time());
                let long = long.or(was_long).unwrap_or(repeats);
                vec![
                    ("in", Some((*track).into())),
                    ("row", None),
                    ("top", None),
                    ("bottom", None),
                    ("at", Some(Value::Time(*at))),
                    ("for", Some(Value::Time(long))),
                ]
            }
            ClipAt::Grid { track, row } => {
                let row = self.row(*track, row)?;
                let mut fields = vec![
                    ("in", Some((*track).into())),
                    ("at", None),
                    ("for", None),
                    ("row", Some(row.into())),
                ];
                let own = was.and_then(|was| self.unlike_the_first(was.get("at")?.time()?));
                if let Some((top, bottom)) = own {
                    fields.extend([("top", Some(top)), ("bottom", Some(bottom))]);
                }
                fields
            }
        })
    }

    /// The signature here, if it isn't the song's first. The Clips grid shows a clip in that one unless it has its own.
    fn unlike_the_first(&self, at: Ticks) -> Option<(Value, Value)> {
        let all = self.records().of(Kind::Signature);
        let all = all.filter_map(|(_, one)| Some((one.get("at")?.time()?, signature(one)?)));
        let all: BTreeMap<Ticks, _> = all.collect();
        let here = all.range(..=at).next_back()?.1;
        (Some(here) != all.values().next()).then(|| here.clone())
    }

    fn row(&mut self, track: Id, row: &RowAt) -> Result<Id, Refusal> {
        let name = match row {
            RowAt::In(row) if row.kind() == Kind::Row && self.records().get(*row).is_some() => {
                return Ok(*row);
            }
            RowAt::In(row) => {
                let wrong = format!("there's no scene {row}");
                return refuse(wrong, "Name a scene that's there", Why::NotThere, *row);
            }
            RowAt::Free(name) => {
                let records = self.records();
                let clips = records.naming_of(track, Kind::Clip);
                let rows = clips.filter_map(|clip| records.value(clip, "row")?.id());
                let taken: BTreeSet<Id> = rows.collect();
                let mut rows = self.in_order(Kind::Row).into_iter();
                if let Some(free) = rows.find(|row| !taken.contains(row)) {
                    return Ok(free);
                }
                name
            }
            RowAt::New(name) => name,
        };
        let name = self.records().free_name(Id::SONG, name);
        self.add_row(&name)
    }

    /// A clip again, without its players and the curves that have no place on this track.
    fn copy_clip(&mut self, clip: Id, track: Id, place: Fields) -> Result<Id, Refusal> {
        let records = self.records();
        let mut all = belonging(records, clip);
        let mut left_out: Vec<Id> = records.naming_of(clip, Kind::Player).collect();
        let place = place.into_iter();
        let mut instead: Vec<_> = place.map(|(field, value)| (clip, field, value)).collect();
        for (curve, node) in curves_on(records, clip, track) {
            match node {
                Some(node) => instead.push((curve, "node", Some(node.into()))),
                None => {
                    for id in belonging(records, curve) {
                        all.remove(&id);
                    }
                    left_out.push(curve);
                }
            }
        }
        let new = self.copies(&all, &instead)?;
        self.left_out.extend(left_out);
        Ok(new[&clip])
    }

    /// The part of a clip on the timeline between these two moments, as a clip of its own that starts at `to`.
    pub(super) fn piece(
        &mut self,
        clip: Id,
        from: i64,
        until: i64,
        to: i64,
    ) -> Result<Id, Refusal> {
        let place = self.records().get(clip).and_then(|clip| {
            let into = later(clip, from - Span::of(clip)?.at)?;
            let fields = [
                ("at", Ticks(to)),
                ("for", Ticks(until - from)),
                ("from", into),
            ];
            let fields = fields.map(|(field, time)| (field, Some(Value::Time(time))));
            Some((clip.owner()?, fields.into()))
        });
        let Some((track, place)) = place else {
            return unfinished(clip);
        };
        self.copy_clip(clip, track, place)
    }

    /// What's left of a clip from there on, where it was, as a clip of its own. The clip itself is still to be trimmed.
    fn second_part(&mut self, clip: Id, from: i64, until: i64) -> Result<Id, Refusal> {
        let part = self.piece(clip, from, until, from)?;
        self.cut.push((clip, part));
        Ok(part)
    }

    /// Its notes stay where they are in the song.
    pub(super) fn trim(&mut self, clip: Id, at: i64, until: i64) -> Result<(), Refusal> {
        let record = self.records().get(clip);
        let into = record.and_then(|clip| later(clip, at - Span::of(clip)?.at));
        let Some(into) = into else {
            return unfinished(clip);
        };
        let fields = [
            ("at", Ticks(at)),
            ("for", Ticks(until - at)),
            ("from", into),
        ];
        self.set_fields(clip, fields.map(|(field, time)| (field, Value::Time(time))))
    }

    /// The clips on a track's timeline with some of it between these two moments, in no order.
    fn clips_in(&self, track: Id, bars: Span) -> Vec<(Id, Span)> {
        let records = self.records();
        let all = records.naming_of(track, Kind::Clip);
        let all = all.filter_map(|id| Some((id, Span::of(records.get(id)?)?)));
        all.filter(|(_, span)| span.meets(bars)).collect()
    }

    /// Everything that isn't one of these makes way for them.
    fn others_make_way(&mut self, for_these: &BTreeSet<Id>) -> Result<(), Refusal> {
        for clip in for_these {
            let there = self.records().get(*clip);
            let there = there.and_then(|clip| {
                let track = clip.owner()?;
                Some((track, Span::of(clip), clip.get("row").cloned()))
            });
            match there {
                Some((track, Some(span), _)) => self.make_way(track, span, for_these, None)?,
                Some((track, None, row @ Some(_))) => {
                    let records = self.records();
                    let others = records.naming_of(track, Kind::Clip);
                    let others = others.filter(|other| {
                        !for_these.contains(other) && records.value(*other, "row") == row
                    });
                    for other in others.collect::<Vec<_>>() {
                        self.step(Step::Remove(other))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn make_way(
        &mut self,
        track: Id,
        bars: Span,
        but: &BTreeSet<Id>,
        second_stays: Option<SecondStays>,
    ) -> Result<(), Refusal> {
        for (clip, span) in self.clips_in(track, bars) {
            if but.contains(&clip) {
                continue;
            }
            let stays = second_stays.filter(|stays| stays.clip == clip);
            match (span.at < bars.at, bars.until < span.until) {
                (false, false) => self.step(Step::Remove(clip))?,
                (true, false) => self.trim(clip, span.at, bars.at)?,
                (false, true) => self.trim(clip, bars.until, span.until)?,
                (true, true) if stays.is_some() => {
                    let first = self.piece(clip, span.at, bars.at, span.at)?;
                    if stays.is_some_and(|stays| stays.first_waits) {
                        self.cut.push((clip, first));
                    }
                    self.trim(clip, bars.until, span.until)?;
                }
                (true, true) => {
                    self.second_part(clip, bars.until, span.until)?;
                    self.trim(clip, span.at, bars.at)?;
                }
            }
        }
        Ok(())
    }
}
