//! Works out a keep. It reads the log and the song and changes neither, so asking and doing are the same function.
use super::heard::*;
use super::log::*;
use crate::Place;
use crate::clock::{Clock, time_map};
use song::{Id, Kind, Records};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use time::{BarBeat, Line, Ticks, TimeMap};

pub const REACH: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    Heard,
    /// A bar line in the song.
    At(i64),
}

#[derive(Clone, Copy, Debug)]
pub struct Wish {
    /// The running tick of the press.
    pub moment: i64,
    pub bars: usize,
    pub place: Where,
}

/// What the plan leaves open, and faults put in on purpose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Odd {
    /// A note that an edit puts under the playhead begins partway.
    pub partway: bool,
    /// A held note goes on into the next clip, if it's the same note there.
    pub carry: bool,
    pub clip_as_it_is_now: bool,
    pub forget_where_in_the_loop: bool,
    pub song_for_running: bool,
}

/// A clip to put on a timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Put {
    pub track: Id,
    pub at: i64,
    pub much: i64,
    pub long: i64,
    pub into: i64,
    pub notes: Arc<Vec<N>>,
    /// It stays a clip that goes round, and isn't written out.
    pub goes_round: bool,
    pub from: Id,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The bars that were heard, on the running clock.
    pub heard: (i64, i64),
    pub bars: usize,
    pub at: i64,
    pub until: i64,
    /// It would end partway through a bar, because the signature there is another one.
    pub ends_mid_bar: bool,
    /// What's written over: from and to, in the song.
    pub over: BTreeMap<Id, Vec<(i64, i64)>>,
    pub puts: Vec<Put>,
    pub replaces: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum No {
    NothingYet,
    /// Only this many can still be kept.
    TooFarBack(usize),
    NeedsAPlace,
    NothingNew,
}

/// A stretch in which the song's course was the same: running ticks from and to, and what to add to a place in the song.
struct Piece<'a> {
    from: i64,
    to: i64,
    add: i64,
    clock: &'a Clock,
}

fn pieces<'a>(log: &'a [Entry], now: &'a Clock, to: i64) -> Vec<Piece<'a>> {
    let mut pieces = vec![];
    let (mut clock, mut from) = (None, 0);
    let mut add_piece = |clock: &'a Clock, from: i64, to: i64| {
        for (from, to, add, _) in clock.passes(Ticks(from), Ticks(to)) {
            pieces.push(Piece {
                from,
                to,
                add,
                clock,
            });
        }
    };
    for entry in log {
        if let What::Course { was, now, .. } = &entry.what {
            let at = entry.at.running.0.min(to);
            if from < at {
                add_piece(was, from, at);
            }
            (clock, from) = (Some(now), at);
        }
    }
    if from < to {
        add_piece(clock.unwrap_or(now), from, to);
    }
    pieces
}

/// The whole bars that were heard one after the other up to here, the newest first, and whether there were more that
/// are too far back.
fn whole_bars(pieces: &[Piece], oldest_sample: i64) -> (Vec<(i64, i64)>, bool) {
    let mut starts: HashMap<i64, i64> = HashMap::new();
    let mut last = 0;
    let mut since = 0; // from here on, the song has gone straight on
    for (n, piece) in pieces.iter().enumerate() {
        if n == 0 || pieces[n - 1].add != piece.add {
            since = piece.from;
        }
        let map = piece.clock.map();
        let mut line = map.next(Line::Bar, Ticks(piece.from - piece.add)).0;
        while line + piece.add <= piece.to {
            let end = line + piece.add;
            if line > 0 {
                let bar = map.bar_beat(Ticks(line - 1)).bar;
                let start = map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
                let start = start.expect("it's there").0 + piece.add;
                if start >= since {
                    starts.entry(end).or_insert(start);
                    last = last.max(end);
                }
            }
            line = map.next(Line::Bar, Ticks(line + 1)).0;
        }
    }
    let sample = |running: i64| {
        let n = pieces.partition_point(|p| p.to <= running);
        pieces[n].clock.place(Ticks(running)).sample
    };
    let mut bars = vec![];
    let mut end = last;
    while let Some(start) = starts.get(&end) {
        if sample(*start) < oldest_sample {
            return (bars, true);
        }
        bars.push((*start, end));
        end = *start;
    }
    (bars, false)
}

fn is_line(map: &TimeMap, at: i64) -> bool {
    map.next(Line::Bar, Ticks(at)).0 == at
}

/// What a track's timeline plays from one place to another, if playing began there.
pub fn written(song: &Records, track: Id, (from, to): (i64, i64), carry: bool) -> Vec<Heard> {
    let mut spans = vec![];
    let mut at = from;
    for clip in timeline(song, track) {
        let (x, y) = (clip.at.max(from), (clip.at + clip.much).min(to));
        if x >= y {
            continue;
        }
        if x > at {
            spans.push(silence(at, x));
        }
        let source = Source {
            clip: clip.id,
            zero: clip.at - clip.into,
            long: clip.long,
            notes: Arc::new(notes_of(song, clip.id)),
            player: false,
        };
        let mut span = span(x, y, Some(source));
        if x > from {
            span.begins = Begins::Clip;
        }
        spans.push(span);
        at = y;
    }
    if at < to {
        spans.push(silence(at, to));
    }
    let mut all = heard(&spans, false, carry).0;
    all.sort();
    all
}

fn span(from: i64, to: i64, source: Option<Source>) -> Span {
    Span {
        from,
        to,
        begins: Begins::Fresh,
        source,
        written: true,
    }
}

fn silence(from: i64, to: i64) -> Span {
    span(from, to, None)
}

pub fn moved(heard: &[Heard], by: i64) -> Vec<Heard> {
    let moved = heard.iter().map(|h| Heard {
        start: h.start + by,
        end: h.end + by,
        ..*h
    });
    moved.collect()
}

/// `now` is how things are, and comes back as it was. `song` has every edit, or, to change a keep, the song with that
/// one taken back.
pub fn work_out(
    log: &[Entry],
    now: State,
    here: Place,
    rate: f64,
    song: &Records,
    wish: &Wish,
    odd: Odd,
) -> Result<Answer, No> {
    let pieces = pieces(log, &now.clock, wish.moment.min(here.running.0));
    let oldest = here.sample - (REACH * rate) as i64;
    let (bars, more) = whole_bars(&pieces, oldest);
    if bars.len() < wish.bars && more {
        return Err(No::TooFarBack(bars.len()));
    }
    let bars = &bars[..wish.bars.min(bars.len())];
    let (Some((_, b)), Some((a, _))) = (bars.first(), bars.last()) else {
        return Err(No::NothingYet);
    };
    let (a, b) = (*a, *b);
    // Where they were in the song, if it went straight on.
    let mut adds = pieces.iter().filter(|p| p.from < b && p.to > a);
    let add = adds.next().expect("it was played").add;
    let straight = adds.all(|p| p.add == add);
    let map = time_map(song);
    let at = match wish.place {
        Where::At(at) => at,
        Where::Heard if straight && is_line(&map, a - add) && is_line(&map, b - add) => a - add,
        Where::Heard => return Err(No::NeedsAPlace),
    };
    let elsewhere = wish.place != Where::Heard && !(straight && at == a - add);
    let by = at - a;

    let tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
    let spans = listen(log, now, &tracks, a, b);
    let mut over: BTreeMap<Id, Vec<(i64, i64)>> = BTreeMap::new();
    let mut puts = vec![];
    for (track, spans) in spans {
        let (all, breaks) = heard(&spans, odd.partway, odd.carry);
        let mut edges: Vec<i64> = vec![a];
        edges.extend(breaks.into_iter().filter(|r| *r > a && *r < b));
        edges.push(b);
        edges.dedup();
        for edge in edges.windows(2) {
            let (x, y) = (edge[0], edge[1]);
            let first = spans.partition_point(|s| s.to <= x);
            let inside: Vec<&Span> = spans[first..].iter().take_while(|s| s.from < y).collect();
            if !elsewhere && inside.iter().all(|s| s.written) {
                continue; // it only played what's written
            }
            let near = all.partition_point(|h| h.start < y);
            let sounded = part(&all[..near], x, y);
            if moved(&sounded, by) == written(song, track, (x + by, y + by), odd.carry) {
                continue; // what's there already plays that
            }
            let ranges = over.entry(track).or_default();
            match ranges.last_mut() {
                Some(last) if last.1 == x + by => last.1 = y + by,
                _ => ranges.push((x + by, y + by)),
            }
            let song_at = |r: i64| {
                let piece = pieces.iter().find(|p| r < p.to).expect("it was played");
                r - piece.add
            };
            puts.extend(one(
                track,
                &inside,
                &sounded,
                (x, y),
                by,
                song,
                song_at,
                odd,
            ));
        }
    }
    if over.is_empty() {
        return Err(No::NothingNew);
    }
    let mut replaces = BTreeSet::new();
    for (track, ranges) in &over {
        for clip in timeline(song, *track) {
            let hit = |(x, y): &(i64, i64)| clip.at < *y && clip.at + clip.much > *x;
            if ranges.iter().any(hit) {
                replaces.insert(clip.id);
            }
        }
    }
    Ok(Answer {
        heard: (a, b),
        bars: bars.len(),
        at,
        until: b + by,
        ends_mid_bar: !is_line(&map, b + by),
        over,
        puts,
        replaces: replaces.into_iter().collect(),
    })
}

/// Each track's stretches over the bars, and from as much earlier as its held notes began.
fn listen(log: &[Entry], now: State, tracks: &[Id], a: i64, b: i64) -> BTreeMap<Id, Vec<Span>> {
    let mut state = now;
    let mut n = log.len();
    while n > 0 && log[n - 1].at.running.0 > a {
        n -= 1;
        state.back(&log[n]);
    }
    // Which notes could be sounding at the start depends on what landed since they began.
    let mut look = Walk::new(state, a, tracks);
    let first = look.look(a);
    state = look.state;
    let from = first.values().flatten().flat_map(held);
    let from = from.map(|((_, start, _), ..)| start).min().unwrap_or(a);
    let from = from.max(0);
    while n > 0 && log[n - 1].at.running.0 > from {
        n -= 1;
        state.back(&log[n]);
    }
    let mut walk = Walk::new(state, from, tracks);
    for entry in log[n..].iter().take_while(|e| e.at.running.0 < b) {
        walk.forward(entry);
    }
    walk.finish(b)
}

#[allow(clippy::too_many_arguments)]
fn one(
    track: Id,
    spans: &[&Span],
    sounded: &[Heard],
    (x, y): (i64, i64),
    by: i64,
    song: &Records,
    song_at: impl Fn(i64) -> i64,
    odd: Odd,
) -> Option<Put> {
    let first = spans.iter().find_map(|s| s.source.as_ref())?;
    let put = |long, into, notes, goes_round| Put {
        track,
        at: x + by,
        much: y - x,
        long,
        into,
        notes,
        goes_round,
        from: first.clip,
    };
    // One clip that repeated exactly stays one that goes round.
    let same = |s: &&Span| {
        let same = |s: &Source| {
            let where_ = (s.zero - first.zero).rem_euclid(first.long) == 0;
            s.clip == first.clip && s.long == first.long && where_ && s.notes == first.notes
        };
        s.source.as_ref().is_some_and(same)
    };
    if spans.iter().all(same)
        && spans
            .iter()
            .all(|s| s.source.as_ref().is_some_and(|s| !s.player))
    {
        let mut into = (x - first.zero).rem_euclid(first.long);
        let mut notes = first.notes.clone();
        if odd.clip_as_it_is_now && song.get(first.clip).is_some() {
            notes = Arc::new(notes_of(song, first.clip));
        }
        if odd.forget_where_in_the_loop {
            into = 0;
        }
        if odd.song_for_running {
            into = song_at(x).rem_euclid(first.long);
        }
        let span = span(x, y, Some(first.clone()));
        let mut plays = heard(&[span], false, odd.carry).0;
        plays.sort();
        if plays == sounded || odd.clip_as_it_is_now {
            return Some(put(first.long, into, notes, true));
        }
    }
    // Written out. It begins as far in as its longest held note, so that one plays only its rest.
    let into = sounded.iter().map(|h| h.since).max().unwrap_or(0);
    let into = if odd.forget_where_in_the_loop {
        0
    } else {
        into
    };
    let note = |h: &Heard| N {
        id: first.clip,
        at: (h.start - x + into - h.since).max(0),
        len: h.end - h.start + h.since,
        pitch: h.pitch,
        vel: h.vel,
    };
    let notes: Vec<N> = sounded.iter().map(note).collect();
    if notes.is_empty() {
        return None;
    }
    Some(put(into + (y - x), into, Arc::new(notes), false))
}
