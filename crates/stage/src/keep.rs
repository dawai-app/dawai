//! "Keep what I'm hearing": the last bars, as performed, become clips on the timeline. "Keep" in plan/tools.md has the rules.
//!
//! [`Stage::would_keep`] works it out from the log and the song, and changes nothing. [`Keep::put`] makes one edit of that. So
//! what's asked first and what's then done are the same.
//!
//! It's clips with their notes, and automation for settings that a hand, a ramp or a player had: see `moves`.
use crate::{Act, Loops, OnTrack, Refused, Stage, time_map};
use song::{ClipAt, Id, Kind, LONGEST, NewClip, Records, Refusal, SecondStays, SongDraft, Timed};
use std::collections::{BTreeMap, BTreeSet};
use time::{Line, Ticks, TimeMap};

mod bars;
mod change;
mod heard;
mod moves;
mod nodes;
mod round;
mod sways;
mod write;
use bars::Bars;
pub use change::{First, Stays};
use heard::{Placed, listen, on_the_timeline};
use moves::in_the_arrangement;
pub(crate) use moves::{WITHIN, as_kept, can_be, had_by_hand, part_of};
pub use round::{GoesRound, Top};

/// So many notes, clips and points one keep writes at most, so that doing it doesn't hold up the song for long. Timed right at it,
/// in milliseconds (24 December 2026, `cargo run --release -p dawai --example edit_speed -- keep`, in Docker):
///
/// | Song | To ask | To do | To change it |
/// |---|---|---|---|
/// | 200 tracks, 7 bars | 4 | 24 | 38 |
/// | 50 tracks, 39 bars | 2 | 17 | 33 |
/// | 10 tracks, 199 bars | 1 | 13 | 28 |
///
/// After nine of those, each changed and undone, asking takes 10 at most. What a cut copies doesn't count: with 2,000 notes in each
/// clip that's cut, on 20 tracks, doing it takes 262 (#931).
pub const MOST_WRITTEN: usize = 2_500;

/// So many smaller numbers of last bars are tried at most, if the one that should fit can't be kept for another reason. Each try
/// takes as long as asking does.
const TRIES: usize = 8;

/// A node and which of its settings.
type Which = (Id, String);

/// Which bars of what was heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichBars {
    /// So many: the latest that begin at the top of what goes round, see [`Top`]. Without that, up to the last bar line.
    Last(usize),
    /// So many, up to the last bar line, also if something goes round.
    Newest(usize),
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

/// What someone wants when they press Keep, or Change on a keep that's just been made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepPress {
    New(ToKeep),
    /// Other bars or another place, from the same moment, instead of the keep with this number.
    Instead {
        of: u64,
        bars: WhichBars,
        at: Option<Ticks>,
    },
}

/// What a keep does, or would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Keep {
    /// The moment that was asked for: see [`ToKeep`].
    pub moment: Ticks,
    /// It's instead of an earlier keep.
    pub first: Option<First>,
    /// The running ticks it was heard on.
    pub heard: (Ticks, Ticks),
    pub bars: usize,
    /// It was asked for as [`WhichBars::Newest`]. The usual last bars can turn out to be the newest too, and that doesn't count.
    pub is_newest: bool,
    /// For the last bars: what they begin at the top of, if it's anything.
    pub top: Option<Top>,
    /// The most that could be kept from this moment.
    pub most: usize,
    /// Where it goes in the song.
    pub at: Ticks,
    pub until: Ticks,
    /// That's not where it was heard. Also if the song jumped or went round meanwhile, so that it was heard at no one place.
    pub is_elsewhere: bool,
    /// The clips that go, or lose a part.
    pub replaces: Vec<Replaced>,
    /// Automation of clips that isn't kept, because it or its loop changed while it played, or the node is gone: the track, the
    /// node and its setting. Also a setting that was moved, if it's another kind of setting by now or that isn't known any more. A
    /// macro is on no track.
    pub left_out: Vec<(Option<Id>, Id, String)>,
    /// The settings that were moved and that it writes automation for, in the arrangement or in the clips. With each whether it
    /// stays where it is now, so that this isn't heard until someone gives it back.
    pub moved: BTreeMap<(Id, String), bool>,
    /// Each track of it with a node that goes by the song's time and will be at another point there than where it was heard, such as
    /// a slow LFO. So it can sound different.
    pub sways: Vec<(Id, Id)>,
    moves: Vec<Move>,
    /// For each track that's written: from and until.
    over: BTreeMap<Id, Vec<(Ticks, Ticks)>>,
    puts: Vec<NewClip>,
    /// The players that gave notes that are in those.
    gave: BTreeSet<Id>,
    /// Where the song was when it was worked out, and the tracks that followed the timeline then.
    here: Ticks,
    follow: BTreeSet<Id>,
    /// Where the song could go back to then: the bars that go round, or anywhere if a jump waits.
    back_in: Option<(Ticks, Ticks)>,
}

/// New points for a stretch of the arrangement's automation.
#[derive(Clone, Debug, PartialEq)]
struct Move {
    node: Id,
    setting: String,
    from: Ticks,
    until: Ticks,
    points: Vec<Timed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub track: Id,
    pub clip: Id,
    /// Nothing of it is left, so its players go too.
    pub is_whole: bool,
    pub players: Vec<ItsPlayer>,
}

/// A player on a clip that a keep replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItsPlayer {
    pub player: Id,
    /// Notes that it gave are in what's written, so they stay when it goes. Not if it didn't run in those bars, or was late, or gave
    /// silence or only settings.
    pub is_kept: bool,
}

/// Why there's nothing to keep, or not like that.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Nothing differed from the song, but for automation of clips that can't be kept: see [`Keep::left_out`].
    NothingNew {
        most: usize,
        left_out: Vec<(Option<Id>, Id, String)>,
    },
    /// It would write more than [`MOST_WRITTEN`]. So many of those bars can be kept: the last ones if it was the last bars, and
    /// otherwise the first. With 0 it's not known that fewer can.
    TooMuch { bars: usize },
    /// The keep that this would be instead of is undone, or too long ago.
    CantChange,
    /// It would go where the first keep is, and that can't be taken away.
    InTheWay(Stays),
}

/// Why a press did nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum NotKept {
    Cant(CantKeep),
    Refused(Refused),
}

impl From<CantKeep> for NotKept {
    fn from(cant: CantKeep) -> NotKept {
        NotKept::Cant(cant)
    }
}

impl From<Refused> for NotKept {
    fn from(no: Refused) -> NotKept {
        NotKept::Refused(no)
    }
}

impl From<Refusal> for NotKept {
    fn from(no: Refusal) -> NotKept {
        NotKept::Refused(no.into())
    }
}

fn is_line(map: &TimeMap, at: Ticks) -> bool {
    at >= Ticks(0) && map.next(Line::Bar, at) == at
}

/// Where these running ticks were in the song: from and until. Only if it went straight on, and by bars that are still there.
fn place(bars: &Bars, map: &TimeMap, from: i64, to: i64) -> Option<(Ticks, Ticks)> {
    let apart = bars.apart(from, to)?;
    let (from, until) = (Ticks(from - apart), Ticks(to - apart));
    (is_line(map, from) && is_line(map, until)).then_some((from, until))
}

impl Stage {
    /// What this press would do, as things are now: see [`Stage::would_keep`] and [`Stage::would_change`].
    pub fn would_press(&mut self, press: &KeepPress) -> Result<Keep, CantKeep> {
        match press {
            KeepPress::New(wish) => self.would_keep(wish),
            KeepPress::Instead { of, bars, at } => self.would_change(*of, *bars, *at),
        }
    }

    /// What keeping this would do. Nothing changes, and no number is used.
    pub fn would_keep(&self, wish: &ToKeep) -> Result<Keep, CantKeep> {
        self.would_keep_in(self.song.records(), wish)
    }

    /// The same if the song were this one. What was heard stays what it was.
    fn would_keep_in(&self, song: &Records, wish: &ToKeep) -> Result<Keep, CantKeep> {
        let all = Bars::heard(self, wish.moment);
        let map = time_map(song);
        let (WhichBars::Last(count) | WhichBars::Newest(count)) = wish.bars else {
            let made = self.works_out(song, wish, &all, &map, None);
            return made.map_err(|cant| self.fits_really(song, wish, cant));
        };
        let most = all.whole.len();
        if most < count && all.are_more {
            return Err(CantKeep::TooLongAgo { most });
        }
        let top = match wish.bars {
            WhichBars::Last(_) => round::top(self, &all, wish.moment, count.min(most), &map),
            _ => None,
        };
        let made = self.works_out(song, wish, &all, &map, top);
        made.or_else(|cant| {
            // Bars from a top can be too much, or in the song already, where the newest aren't.
            let newest = top.filter(|top| top.newer > 0);
            let newest = newest.and_then(|_| self.works_out(song, wish, &all, &map, None).ok());
            newest.ok_or_else(|| self.fits_really(song, wish, cant))
        })
    }

    /// For the last bars it begins at this top, or without one it's the newest. If it's too much, how many bars fit is only counted.
    fn works_out(
        &self,
        song: &Records,
        wish: &ToKeep,
        all: &Bars,
        map: &TimeMap,
        top: Option<Top>,
    ) -> Result<Keep, CantKeep> {
        let most = all.whole.len();
        // With the bar lines inside. For the last bars that's where each begins: a signature that changed in the middle of a bar has
        // left older lines in it, and they aren't bars of what was asked for.
        let (from, to, lines) = match wish.bars {
            WhichBars::Last(count) | WhichBars::Newest(count) => {
                let newer = top.map_or(0, |top| top.newer);
                let bars = &all.whole[newer..newer + count.min(most)];
                let (Some((_, to)), Some((from, _))) = (bars.first(), bars.last()) else {
                    return Err(CantKeep::NothingYet);
                };
                let lines = bars.iter().rev().skip(1).map(|(start, _)| *start);
                (*from, *to, lines.collect())
            }
            WhichBars::OfTheSong { from, until } => {
                let (from, to) = all.of_the_song(from, until).ok_or(CantKeep::NotHeard)?;
                (from, to, all.lines(from, to))
            }
        };
        let bars = lines.len() + 1;
        // Where they were in the song, if it went straight on.
        let place = place(all, map, from, to).map(|(at, _)| at);
        let end = |at: Ticks| Ticks(at.0.saturating_add(to - from));
        let at = wish.at.or(place).ok_or(CantKeep::NeedsAPlace { most })?;
        // Someone can ask for any place, also one that no song gets to.
        let is_too_far = end(at) > Ticks(LONGEST);
        if is_too_far || !is_line(map, at) || !is_line(map, end(at)) {
            return Err(CantKeep::NotOnABar);
        }
        let tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
        let is_elsewhere = place != Some(at);
        let had = self.were_had((from, to));
        let mut settings = had.clone();
        if is_elsewhere {
            // There the arrangement has other automation, or none.
            settings.extend(in_the_arrangement(self.sound()));
        }
        // A tick more, which says what went on after them.
        let heard = listen(self, &tracks, &settings, (from, to + 1));
        let mut heard = heard.ok_or(CantKeep::TooLongAgo { most })?;
        let mut beside = moves::beside(&had, &heard, (from, to), is_elsewhere);
        beside.retain(|which| !settings.contains(which));
        if !beside.is_empty() {
            settings.extend(beside.iter().cloned());
            let again = listen(self, &tracks, &settings, (from, to + 1));
            heard = again.ok_or(CantKeep::TooLongAgo { most })?;
        }
        let (moved, lost) = self.moved(song, (&settings, &beside), &heard, (from, to));
        let mut keep = Keep {
            moment: wish.moment,
            first: None,
            heard: (Ticks(from), Ticks(to)),
            bars,
            is_newest: matches!(wish.bars, WhichBars::Newest(_)),
            top,
            most,
            at,
            until: end(at),
            is_elsewhere,
            replaces: vec![],
            left_out: vec![],
            moved: BTreeMap::new(),
            sways: vec![],
            moves: vec![],
            over: BTreeMap::new(),
            puts: vec![],
            gave: BTreeSet::new(),
            here: self.now().song,
            follow: tracks
                .iter()
                .copied()
                .filter(|track| *self.on_tracks.of(*track) == OnTrack::Timeline)
                .collect(),
            back_in: match self.a_jump_waits() {
                true => Some((Ticks(i64::MIN), Ticks(i64::MAX))),
                false => self.course().goes_round(),
            },
        };
        let further = heard.passes(from, to).into_iter();
        let further = further.map(|pass| at.0 - (from - pass.apart)).collect();
        let mut in_clips = BTreeMap::new();
        let nodes = heard.nodes;
        for (track, spans) in heard.tracks {
            let moved = moved.on.get(&Some(track)).map_or(&[][..], Vec::as_slice);
            let written = &heard.written[&track];
            let heard = (&spans[..], &written[..], moved);
            let song = (song, &nodes);
            keep.writes(track, heard, is_elsewhere, song, &mut in_clips);
        }
        keep.writes_moves(song, &moved, &in_clips);
        for (which, stays) in &mut keep.moved {
            *stays = self.is_to_stay(which);
        }
        for (node, setting) in lost {
            let left = (song.track_of(node), node, setting);
            if !keep.left_out.contains(&left) {
                keep.left_out.push(left);
            }
        }
        if keep.over.is_empty() && keep.moves.is_empty() {
            let left_out = keep.left_out;
            return Err(CantKeep::NothingNew { most, left_out });
        }
        let points = keep.moves.iter().map(|one| one.points.len());
        if keep.puts.iter().map(written).chain(points).sum::<usize>() > MOST_WRITTEN {
            let from_the_end = !matches!(wish.bars, WhichBars::OfTheSong { .. });
            let in_song = lines.iter().map(|line| line + at.0 - from);
            let bars = keep.fits(&in_song.collect::<Vec<_>>(), from_the_end);
            return Err(CantKeep::TooMuch { bars });
        }
        keep.sways = sways::differ(song, &keep.tracks().collect(), &further);
        keep.says_what_it_replaces(song);
        Ok(keep)
    }

    /// If it's too much: a number of bars that can really be kept. Fewer bars can write more, such as a whole clip of which only some
    /// was heard, or they're in the song already, or they begin at the top of something else. So what's said was tried first. Each
    /// try is of fewer bars.
    fn fits_really(&self, song: &Records, wish: &ToKeep, cant: CantKeep) -> CantKeep {
        let CantKeep::TooMuch { bars } = cant else {
            return cant;
        };
        let tried = |bars, wants| {
            let wish = ToKeep {
                bars: wants,
                ..*wish
            };
            match self.would_keep_in(song, &wish) {
                Ok(_) => Some(bars),
                Err(CantKeep::TooMuch { bars }) => Some(bars),
                Err(_) => None,
            }
        };
        let last = |bars| match wish.bars {
            WhichBars::Newest(_) => tried(bars, WhichBars::Newest(bars)),
            _ => tried(bars, WhichBars::Last(bars)),
        };
        let fits = match wish.bars {
            _ if bars == 0 => None,
            WhichBars::Last(_) | WhichBars::Newest(_) => {
                last(bars).or_else(|| (1..bars).rev().take(TRIES).find_map(last))
            }
            WhichBars::OfTheSong { from, until } => {
                let all = Bars::heard(self, wish.moment);
                let end = all.of_the_song(from, until).and_then(|(a, b)| {
                    let line = *all.lines(a, b).get(bars - 1)?;
                    Some(Ticks(from.0 + line - a))
                });
                end.and_then(|until| tried(bars, WhichBars::OfTheSong { from, until }))
            }
        };
        CantKeep::TooMuch {
            bars: fits.unwrap_or(0),
        }
    }
}

/// How much one clip is to write.
fn written(clip: &NewClip) -> usize {
    let points = clip.curves.iter().map(|curve| curve.points.len());
    1 + clip.notes.len() + points.sum::<usize>()
}

impl Keep {
    /// About how many of its bars could be written, counted from one end. These are the bar lines inside it, in the song.
    fn fits(&self, lines: &[i64], from_the_end: bool) -> usize {
        let bars = lines.len() + 1;
        // The first number of bars that this tick is in.
        let needs = |at: i64| match from_the_end {
            true => bars - lines.partition_point(|line| *line <= at),
            false => lines.partition_point(|line| *line <= at) + 1,
        };
        // For each number of bars, what's written more than with one fewer.
        let mut more = vec![0; bars + 1];
        for clip in &self.puts {
            let ClipAt::Song { at, long, .. } = &clip.to else {
                continue;
            };
            let long = long.map_or(0, |long| long.0);
            let begins = needs(if from_the_end { at.0 + long - 1 } else { at.0 });
            if clip.repeats.0 != clip.from.0 + long {
                // It goes round, so any part of it needs all that's in it.
                more[begins] += written(clip);
                continue;
            }
            more[begins] += 1;
            let points = clip.curves.iter().flat_map(|curve| &curve.points);
            let inside = clip.notes.iter().map(|note| note.at);
            for one in inside.chain(points.map(|point| point.at)) {
                let place = at.0 + (one.0 - clip.from.0).clamp(0, long - 1);
                more[needs(place)] += 1;
            }
        }
        let points = self.moves.iter().flat_map(|one| &one.points);
        for point in points {
            more[needs(point.at.0)] += 1;
        }
        let mut all = 0;
        let fit = more.iter().skip(1).take_while(|more| {
            all += **more;
            all <= MOST_WRITTEN
        });
        fit.count()
    }

    /// Makes the steps that do it, for an edit that lands right away and has nothing else in it: which part of a clip that's cut
    /// in two goes on playing is only known for now. An agent's waits rather than let a change on such a clip be heard early.
    pub fn put(&self, draft: &mut SongDraft<'_>, is_a_persons: bool) -> Result<(), Refusal> {
        let back_in = self.back_in.filter(|_| !is_a_persons);
        for (track, ranges) in &self.over {
            let here = Some(self.here).filter(|_| self.follow.contains(track));
            for range in ranges {
                clears(draft, *track, *range, here, back_in)?;
            }
        }
        for clip in &self.puts {
            // What has no place there was taken out and named when it was worked out.
            draft.put_clip(clip.clone())?;
        }
        self.moves.iter().try_for_each(|one| one.put(draft))
    }

    /// The tracks it writes on.
    pub fn tracks(&self) -> impl Iterator<Item = Id> {
        self.over.keys().copied()
    }

    /// The settings that it writes automation for and that stay where they are: for [`Ask::holding`](crate::Ask::holding).
    pub fn stay(&self) -> impl Iterator<Item = &(Id, String)> {
        let all = self.moved.iter();
        all.filter(|(_, stays)| **stays).map(|(which, _)| which)
    }

    /// Where it writes on this track: from and until.
    pub fn writes_on(&self, track: Id) -> &[(Ticks, Ticks)] {
        self.over.get(&track).map_or(&[], Vec::as_slice)
    }
}

impl Stage {
    /// Whether a cue is still to come that takes the song elsewhere.
    fn a_jump_waits(&self) -> bool {
        let cues = self.queue.values().filter_map(|item| item.cue.as_ref());
        cues.flat_map(|cue| &cue.acts).any(|act| {
            matches!(
                act,
                Act::Play { from: Some(_) } | Act::Loop(Loops::These { .. } | Loops::On)
            )
        })
    }
}

fn players_on(song: &Records, clip: Id) -> Vec<Id> {
    song.naming_of(clip, Kind::Player).collect()
}

/// Makes room on a track. If that cuts a clip in two, the part that plays stays that clip, with its players and whatever waits for
/// it, so nothing sounds different. If neither plays, or the track plays something else, the first part does.
///
/// The other part is a new clip that already has every change that waits. If it's the first, and the song can go back in there,
/// it waits for those too. For how long isn't worked out: that would be a second reckoning of where the song will be.
fn clears(
    draft: &mut SongDraft<'_>,
    track: Id,
    (from, until): (Ticks, Ticks),
    here: Option<Ticks>,
    back_in: Option<(Ticks, Ticks)>,
) -> Result<(), Refusal> {
    let clips = on_the_timeline(draft.records(), track);
    let plays = |clip: &&Placed| here.is_some_and(|at| (clip.at..clip.until).contains(&at.0));
    let plays = clips.iter().find(plays);
    let second_stays = plays.filter(|_| here >= Some(until));
    let second_stays = second_stays.map(|clip| SecondStays {
        clip: clip.id,
        first_waits: back_in.is_some_and(|(a, b)| a < from && clip.at < b.0),
    });
    draft.clear_around(&[track], from, until, second_stays)
}
