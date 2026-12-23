//! Which notes sounded on each track, from the log.
use super::log::*;
use crate::clock::Clock;
use song::{Fact, Id, Kind, Record, Records};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use time::Ticks;

/// How things are at one moment.
#[derive(Clone)]
pub struct State {
    pub sound: Records,
    pub clock: Clock,
    pub plays: BTreeMap<Id, Plays>,
    pub given: BTreeMap<Id, Arc<Given>>,
}

/// How a stretch begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Begins {
    /// Something landed. Notes that are still written go on.
    GoesOn,
    /// After a pause.
    Resumed,
    /// The next clip of the timeline. A held note plays its rest. One that's written as the same note goes on.
    Clip,
    /// A launch, a jump, or going round. All that sounded is let go, and held notes play their rest.
    Fresh,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub clip: Id,
    /// The running tick where its loop would have been at 0.
    pub zero: i64,
    pub long: i64,
    pub notes: Arc<Vec<N>>,
    pub player: bool,
}

#[derive(Clone, Debug)]
pub struct Span {
    pub from: i64,
    pub to: i64,
    pub begins: Begins,
    pub source: Option<Source>,
    /// It followed the timeline, with no player.
    pub written: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Heard {
    pub start: i64,
    pub end: i64,
    pub pitch: i64,
    pub vel: i64,
    /// How far into the note it began.
    pub since: i64,
}

pub fn ticks(record: &Record, field: &str) -> Option<i64> {
    Some(record.get(field)?.time()?.0)
}

pub fn notes_of(records: &Records, clip: Id) -> Vec<N> {
    let notes = records.naming_of(clip, Kind::Note).filter_map(|id| {
        let r = records.get(id)?;
        Some(N {
            id,
            at: ticks(r, "at")?,
            len: ticks(r, "len")?,
            pitch: r.get("pitch")?.whole()?,
            vel: r.get("vel")?.whole()?,
        })
    });
    let mut notes: Vec<N> = notes.collect();
    notes.sort_by_key(|n| (n.at, n.pitch));
    notes
}

/// A clip of the timeline.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub id: Id,
    pub at: i64,
    pub much: i64,
    pub long: i64,
    pub into: i64,
}

/// The clips of a track's timeline, in order.
pub fn timeline(records: &Records, track: Id) -> Vec<Placed> {
    let clips = records.naming_of(track, Kind::Clip).filter_map(|id| {
        let r = records.get(id).filter(|r| r.owner() == Some(track))?;
        Some(Placed {
            id,
            at: ticks(r, "at")?,
            much: ticks(r, "for")?,
            long: ticks(r, "loop")?,
            into: ticks(r, "from")?,
        })
    });
    let mut clips: Vec<_> = clips.collect();
    clips.sort_by_key(|c| c.at);
    clips
}

/// A track's stretches so far, and since when it has been as it is.
#[derive(Default)]
struct Open {
    since: i64,
    begins: Option<Begins>,
    spans: Vec<Span>,
    clips: Option<Vec<Placed>>,
}

impl State {
    pub fn plays(&self, track: Id) -> Plays {
        self.plays.get(&track).copied().unwrap_or(Plays::Song)
    }

    /// Takes one entry back.
    pub fn back(&mut self, entry: &Entry) {
        match &entry.what {
            What::Landed(facts) => {
                let back = facts.iter().rev().cloned().map(Fact::reversed);
                let done = self.sound.apply(back.collect());
                done.expect("it was like that before");
            }
            What::Plays { track, was, .. } => drop(self.plays.insert(*track, *was)),
            What::Course { was, .. } => self.clock = was.clone(),
            What::Resumed => {}
            What::Given { track, was, .. } => match was {
                Some(was) => drop(self.given.insert(*track, was.clone())),
                None => drop(self.given.remove(track)),
            },
        }
    }
}

/// Goes forward through the log and gives each track's stretches.
pub struct Walk {
    pub state: State,
    tracks: BTreeMap<Id, Open>,
    notes: HashMap<Id, Arc<Vec<N>>>,
}

impl Walk {
    pub fn new(state: State, from: i64, tracks: &[Id]) -> Walk {
        let open = |t: &Id| {
            let open = Open {
                since: from,
                ..Open::default()
            };
            (*t, open)
        };
        Walk {
            state,
            tracks: tracks.iter().map(open).collect(),
            notes: HashMap::new(),
        }
    }

    /// Closes what a track has been playing up to here, before something changes it.
    fn cut(&mut self, track: Id, at: i64, begins: Begins) {
        let Some(open) = self.tracks.get_mut(&track) else {
            return;
        };
        let mut open = std::mem::take(open);
        if open.since < at {
            let first = open.begins.take().unwrap_or(Begins::GoesOn);
            let (since, mut clips) = (open.since, open.clips.take());
            self.stretches(track, (since, at), first, &mut open.spans, &mut clips);
            (open.since, open.clips) = (at, clips);
        }
        open.begins = open.begins.max(Some(begins));
        self.tracks.insert(track, open);
    }

    /// What a clip plays, with a player's notes in place of its own if there are any.
    fn source(&mut self, track: Id, clip: Id, zero: i64, long: i64) -> Source {
        if let Some(given) = self.state.given.get(&track).filter(|g| g.clip == clip) {
            return Source {
                clip,
                zero: given.from,
                long: given.long,
                notes: given.notes.clone(),
                player: true,
            };
        }
        let sound = &self.state.sound;
        let notes = self.notes.entry(clip);
        let notes = notes.or_insert_with(|| Arc::new(notes_of(sound, clip)));
        Source {
            clip,
            zero,
            long,
            notes: notes.clone(),
            player: false,
        }
    }

    fn stretches(
        &mut self,
        track: Id,
        (from, to): (i64, i64),
        first: Begins,
        spans: &mut Vec<Span>,
        clips: &mut Option<Vec<Placed>>,
    ) {
        let mut push = |from, to, begins, source: Option<Source>, written: bool| {
            let written = written && source.as_ref().is_none_or(|s| !s.player);
            spans.push(Span {
                from,
                to,
                begins,
                source,
                written,
            });
        };
        match self.state.plays(track) {
            Plays::Nothing => push(from, to, first, None, false),
            Plays::Clip(clip, began) => {
                let there = self.state.sound.get(clip).and_then(|r| {
                    // As the translator does: it plays for as long as it's on this track.
                    let mine = r.owner() == Some(track);
                    mine.then_some((ticks(r, "loop")?, ticks(r, "from")?))
                });
                let source = there.map(|(long, into)| self.source(track, clip, began - into, long));
                push(from, to, first, source, false);
            }
            Plays::Song => {
                let clips = clips.get_or_insert_with(|| timeline(&self.state.sound, track));
                let mut begins = first;
                for (start, end, add, back) in self.state.clock.passes(Ticks(from), Ticks(to)) {
                    if back {
                        begins = Begins::Fresh;
                    }
                    let mut at = start;
                    let near = clips.partition_point(|c| c.at + c.much + add <= start);
                    for clip in &clips[near..] {
                        let (x, y) = (clip.at + add, clip.at + clip.much + add);
                        if x >= end {
                            break;
                        }
                        if x > at {
                            push(at, x, begins, None, true);
                        }
                        if x >= at {
                            begins = begins.max(Begins::Clip);
                        }
                        let source = self.source(track, clip.id, x - clip.into, clip.long);
                        let (x, y) = (x.max(at), y.min(end));
                        push(x, y, begins, Some(source), true);
                        (at, begins) = (y, Begins::GoesOn);
                    }
                    if at < end {
                        push(at, end, begins, None, true);
                    }
                    begins = Begins::GoesOn;
                }
            }
        }
    }

    /// Each track's stretch at one tick, without going on.
    pub fn look(&mut self, at: i64) -> BTreeMap<Id, Vec<Span>> {
        let mut all = BTreeMap::new();
        for track in self.tracks.keys().copied().collect::<Vec<_>>() {
            let mut spans = vec![];
            self.stretches(track, (at, at + 1), Begins::GoesOn, &mut spans, &mut None);
            all.insert(track, spans);
        }
        all
    }

    pub fn forward(&mut self, entry: &Entry) {
        let at = entry.at.running.0;
        let all: Vec<Id> = self.tracks.keys().copied().collect();
        match &entry.what {
            What::Landed(facts) => {
                let (tracks, clips) = touched(&self.state.sound, facts);
                for track in &tracks {
                    self.cut(*track, at, Begins::GoesOn);
                    if let Some(open) = self.tracks.get_mut(track) {
                        open.clips = None;
                    }
                }
                for clip in clips {
                    self.notes.remove(&clip);
                }
                let done = self.state.sound.apply(facts.clone());
                done.expect("it landed then");
            }
            What::Plays { track, now, .. } => {
                self.cut(*track, at, Begins::Fresh);
                self.state.plays.insert(*track, *now);
            }
            What::Course { was, now, jumped } => {
                let fresh = *jumped || was.goes_back_at(Ticks(at));
                let begins = if fresh { Begins::Fresh } else { Begins::GoesOn };
                for track in all {
                    if self.state.plays(track) == Plays::Song {
                        self.cut(track, at, begins);
                    }
                }
                self.state.clock = now.clone();
            }
            What::Resumed => {
                for track in all {
                    self.cut(track, at, Begins::Resumed);
                }
            }
            What::Given { track, now, .. } => {
                self.cut(*track, at, Begins::GoesOn);
                match now {
                    Some(now) => drop(self.state.given.insert(*track, now.clone())),
                    None => drop(self.state.given.remove(track)),
                }
            }
        }
    }

    pub fn finish(mut self, at: i64) -> BTreeMap<Id, Vec<Span>> {
        for track in self.tracks.keys().copied().collect::<Vec<_>>() {
            self.cut(track, at, Begins::GoesOn);
        }
        self.tracks.into_iter().map(|(t, o)| (t, o.spans)).collect()
    }
}

/// The tracks these facts can change the notes of, and the clips they touch.
fn touched(sound: &Records, facts: &[Fact]) -> (BTreeSet<Id>, BTreeSet<Id>) {
    let mut owners: HashMap<Id, Vec<Id>> = HashMap::new();
    for fact in facts {
        let owner = match fact {
            Fact::Made(_, r) | Fact::Gone(_, r) => r.owner(),
            Fact::Set { field, now, .. } if field.to_string() == "in" => {
                now.as_ref().and_then(|v| v.id())
            }
            Fact::Set { .. } => None,
        };
        owners.entry(fact.id()).or_default().extend(owner);
    }
    let (mut tracks, mut clips) = (BTreeSet::new(), BTreeSet::new());
    let of = |id: Id| {
        let before = sound.get(id).and_then(Record::owner);
        let more = owners.get(&id).into_iter().flatten().copied();
        before.into_iter().chain(more).collect::<Vec<_>>()
    };
    for id in owners.keys() {
        match id.kind() {
            Kind::Clip => drop(clips.insert(*id)),
            Kind::Note => clips.extend(of(*id)),
            _ => {}
        }
    }
    for clip in &clips {
        tracks.extend(of(*clip));
    }
    (tracks, clips)
}

/// When it began as written, and its pitch. On one track, that's the same note, whichever clip it's in (#97).
type Key = (i64, i64);

/// The notes that are held at the start of a stretch, though they began before it: which, until when, how loud.
pub fn held(span: &Span) -> Vec<(Key, i64, i64)> {
    let Some(s) = &span.source else {
        return vec![];
    };
    let into = (span.from - s.zero).rem_euclid(s.long);
    let before = s.notes.iter().take_while(|n| n.at < into);
    let held = before.filter_map(|n| {
        let end = (n.at + n.len).min(s.long);
        let key = (span.from - (into - n.at), n.pitch);
        (end > into).then_some((key, span.from + (end - into), n.vel))
    });
    held.collect()
}

/// The notes that sounded, and where all the notes of the track were cut at once and began anew.
///
/// `partway`: whether a note that an edit puts under the playhead begins partway. The plan doesn't say.
///
/// `carry`: whether a held note goes on from one clip of the timeline into the next, if it's written as the same note.
pub fn heard(spans: &[Span], partway: bool, carry: bool) -> (Vec<Heard>, Vec<i64>) {
    let (mut all, mut breaks): (Vec<Heard>, _) = (vec![], vec![]);
    // Those still sounding, and where each is in `all`.
    let mut on: Vec<(Key, usize)> = vec![];
    for span in spans {
        let from = span.from;
        let held = held(span);
        let sounds = |key: &Key| on.iter().any(|(k, _)| k == key);
        let fresh = match span.begins {
            Begins::Fresh => true,
            Begins::Clip => !carry,
            Begins::Resumed => !held.iter().all(|(key, ..)| sounds(key)),
            Begins::GoesOn => false,
        };
        let rest = fresh || span.begins == Begins::Clip;
        if fresh || rest && !held.iter().all(|(key, ..)| sounds(key)) {
            breaks.push(from);
        }
        for (key, n) in std::mem::take(&mut on) {
            match held.iter().find(|(k, ..)| *k == key && !fresh) {
                Some((_, end, _)) => {
                    all[n].end = *end;
                    on.push((key, n));
                }
                None => all[n].end = all[n].end.min(from),
            }
        }
        for (key, end, vel) in held {
            if (rest || partway) && !on.iter().any(|(k, _)| *k == key) {
                on.push((key, all.len()));
                all.push(Heard {
                    start: from,
                    end,
                    pitch: key.1,
                    vel,
                    since: from - key.0,
                });
            }
        }
        if let Some(s) = &span.source {
            let mut zero = s.zero + (from - s.zero).div_euclid(s.long) * s.long;
            while zero < span.to {
                let first = s.notes.partition_point(|n| zero + n.at < from);
                for n in &s.notes[first..] {
                    let start = zero + n.at;
                    if n.at >= s.long || start >= span.to {
                        break;
                    }
                    let end = zero + (n.at + n.len).min(s.long);
                    if end >= span.to {
                        on.push(((start, n.pitch), all.len()));
                    }
                    all.push(Heard {
                        start,
                        end,
                        pitch: n.pitch,
                        vel: n.vel,
                        since: 0,
                    });
                }
                zero += s.long;
            }
        }
        // One that ends right here goes on if it turns out to be longer from here on.
        on.retain(|(_, n)| all[*n].end >= span.to);
    }
    let last = spans.last().map_or(0, |s| s.to);
    for (_, n) in on {
        all[n].end = all[n].end.min(last);
    }
    (all, breaks)
}

/// The part of what sounded between two running ticks, as if it had begun at the first.
pub fn part(heard: &[Heard], from: i64, to: i64) -> Vec<Heard> {
    let part = heard.iter().filter(|h| h.start < to && h.end > from);
    let part = part.map(|h| Heard {
        start: h.start.max(from),
        end: h.end.min(to),
        since: h.since + (from - h.start).max(0),
        ..*h
    });
    let mut part: Vec<Heard> = part.collect();
    part.sort();
    part
}
