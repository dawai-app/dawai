//! Which notes sounded on each track, from the log. It goes by the rules that the engine plays by: "The engine" in plan/core.md.
use super::Which;
use super::moves::value_at;
use super::nodes::Nodes;
use crate::log::{Did, Moves, Noted, Pass, Then};
use crate::taken::setting;
use crate::{LoopPlayed, OnTrack, Stage};
use song::{Fact, Id, Kind, NewCurve, Record, Records, Setting, Timed, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use time::Ticks;
use translator::Note;

/// A note as it's written in a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Written {
    pub at: i64,
    pub len: i64,
    pub pitch: i64,
    pub vel: i64,
}

/// What was in a clip at some time.
#[derive(Debug)]
pub(super) struct Inside {
    pub name: String,
    pub notes: Vec<Written>,
    pub curves: Vec<NewCurve>,
}

impl Inside {
    pub fn of(sound: &Records, clip: Id) -> Inside {
        let notes = sound.naming_of(clip, Kind::Note).filter_map(|id| {
            let note = sound.get(id)?;
            Some(Written {
                at: ticks(note, "at")?,
                len: ticks(note, "len")?,
                pitch: note.get("pitch")?.whole()?,
                vel: note.get("vel")?.whole()?,
            })
        });
        let mut notes: Vec<Written> = notes.collect();
        notes.sort_by_key(|note| (note.at, note.pitch));
        let curves = sound.naming_of(clip, Kind::Curve).filter_map(|id| {
            let curve = sound.get(id)?;
            Some(NewCurve {
                node: curve.get("node")?.id()?,
                setting: curve.get("setting")?.text()?.to_string(),
                points: points(sound, id),
            })
        });
        // One without a point moves nothing. In order, so two clips with the same are the same.
        let mut curves: Vec<NewCurve> = curves.filter(|curve| !curve.points.is_empty()).collect();
        curves.sort_by(|a, b| (a.node, &a.setting).cmp(&(b.node, &b.setting)));
        Inside {
            name: sound.name(clip).unwrap_or("Kept").to_string(),
            curves,
            notes,
        }
    }
}

/// A curve's, in order.
fn points(sound: &Records, curve: Id) -> Vec<Timed> {
    let points = sound.naming_of(curve, Kind::Point).filter_map(|id| {
        let point = sound.get(id)?;
        Some(Timed {
            at: Ticks(ticks(point, "at")?),
            value: point.get("value")?.clone(),
            line: point.get("then").and_then(Value::text) == Some("line"),
        })
    });
    let mut points: Vec<Timed> = points.collect();
    points.sort_by_key(|point| point.at);
    points
}

/// As the translator does: after an end that's set for the song, its automation stays at the value it has come to.
fn stays_after(of: &Setting, points: &mut Vec<Timed>, end: Ticks) {
    let before = points.partition_point(|point| point.at < end);
    if before == points.len() {
        return;
    }
    // Before its first point it has that one's value anyway.
    if before > 0 {
        let value = value_at(of, &points[..=before], end.0);
        let arrives = value.filter(|_| points[before - 1].line);
        points.truncate(before);
        points.extend(arrives.map(|value| Timed {
            at: end,
            value,
            line: false,
        }));
    } else {
        points.truncate(1);
    }
}

/// What the song says of a setting, besides its clips: the arrangement's curve, and what's stored.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Says {
    pub curve: Vec<Timed>,
    pub stored: Option<Value>,
}

impl Says {
    pub fn of(sound: &Records, (node, id): &Which) -> Says {
        let mut curves = sound.naming_of(*node, Kind::Curve).filter(|curve| {
            sound.get(*curve).is_some_and(|curve| {
                let of = curve.get("setting").and_then(Value::text);
                curve.owner().is_none() && of == Some(id)
            })
        });
        let mut curve = curves.next().map_or(vec![], |curve| points(sound, curve));
        if let Some((end, of)) = sound.set_end().zip(setting(sound, *node, id)) {
            stays_after(of, &mut curve, end);
        }
        Says {
            curve,
            stored: sound.value(*node, &format!("set.{id}")),
        }
    }

    /// The same as a curve that's never without a point, if there's anything at all.
    pub fn points(self) -> Vec<Timed> {
        if !self.curve.is_empty() {
            return self.curve;
        }
        let stored = self.stored.into_iter().map(|value| Timed {
            at: Ticks(0),
            value,
            line: false,
        });
        stored.collect()
    }
}

/// What was heard between two running ticks.
pub(super) struct Heard {
    pub tracks: BTreeMap<Id, Vec<Span>>,
    /// The same if no player had given notes.
    pub written: BTreeMap<Id, Vec<Span>>,
    /// Each course the song had, and since when.
    courses: Vec<(i64, Moves)>,
    /// What the song said of each setting that was asked for, and since when.
    says: BTreeMap<Which, Vec<(i64, Says)>>,
    pub nodes: Nodes,
    to: i64,
}

impl Heard {
    /// How the song went on from one running tick to another.
    pub fn passes(&self, from: i64, to: i64) -> Vec<Pass> {
        let all = until_the_next(&self.courses, self.to);
        let all = all.map(|(since, until, course)| (since.max(from), until.min(to), course));
        let all = all.filter(|(from, to, _)| from < to);
        all.flat_map(|(from, to, course)| course.passes(from, to))
            .collect()
    }

    /// What the song said of this setting: from and until when.
    pub fn said(&self, which: &Which) -> impl Iterator<Item = (i64, i64, &Says)> {
        let all = self.says.get(which).map_or(&[][..], Vec::as_slice);
        until_the_next(all, self.to)
    }
}

fn until_the_next<T>(all: &[(i64, T)], end: i64) -> impl Iterator<Item = (i64, i64, &T)> {
    all.iter().enumerate().map(move |(n, (since, one))| {
        let until = all.get(n + 1).map_or(end, |(next, _)| *next);
        (*since, until, one)
    })
}

/// How a stretch begins. The later ones let go of more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Begins {
    /// Something landed. Notes that are still written go on.
    GoesOn,
    /// After a pause.
    Resumed,
    /// The next clip of the timeline. A held note plays its rest. One that's written as the same note goes on.
    Clip,
    /// A launch, a jump, or going round. All that sounded is let go, and held notes play their rest.
    Fresh,
}

/// A clip that played, or a loop of a player on the song.
#[derive(Clone, Debug)]
pub(super) struct Source {
    /// Nothing for a player on the song.
    pub clip: Option<Id>,
    /// A running tick on which its loop would have begun.
    pub zero: i64,
    pub repeats: i64,
    pub inside: Arc<Inside>,
    /// Who gave the notes, if they aren't what's written.
    pub player: Option<Id>,
}

impl Source {
    /// Whether this note is one of its own.
    pub fn has(&self, one: &Sounded) -> bool {
        let at = (one.start - one.since - self.zero).rem_euclid(self.repeats);
        let mut notes = self.inside.notes.iter();
        notes.any(|note| (note.at, note.pitch) == (at, one.pitch))
    }
}

/// One track from one running tick to another, with nothing different in between.
#[derive(Clone, Debug)]
pub(super) struct Span {
    pub from: i64,
    pub to: i64,
    pub begins: Begins,
    /// What sounded before it is let go, because a player gave that or gives this. Only a clip that begins here plays the rest of
    /// what's held.
    pub lets_go: bool,
    /// Whose notes it played.
    pub source: Option<Source>,
    /// While a player on the song had the notes: the clip there, if its automation went on.
    pub under: Option<Source>,
    /// It followed the timeline.
    pub is_song: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Sounded {
    pub start: i64,
    pub end: i64,
    pub pitch: i64,
    pub vel: i64,
    /// How far into the note it began.
    pub since: i64,
}

impl Sounded {
    /// Whether they're written on the same tick with the same pitch.
    pub fn is_same_note(&self, other: &Sounded) -> bool {
        (self.start - self.since, self.pitch) == (other.start - other.since, other.pitch)
    }
}

fn ticks(record: &Record, field: &str) -> Option<i64> {
    Some(record.get(field)?.time()?.0)
}

/// A clip of the timeline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub id: Id,
    pub at: i64,
    pub until: i64,
    repeats: i64,
    into: i64,
}

impl Placed {
    pub fn source(&self, apart: i64, inside: Arc<Inside>) -> Source {
        Source {
            clip: Some(self.id),
            zero: self.at + apart - self.into,
            repeats: self.repeats,
            inside,
            player: None,
        }
    }
}

/// What a track plays of its timeline, in order. As the translator does it: nothing after an end that's set for the song.
pub(super) fn timeline(sound: &Records, track: Id) -> Vec<Placed> {
    clips(sound, track, |id, _| {
        let (from, to) = sound.plays_at(id)?;
        Some((from.0, to.0))
    })
}

/// The clips that are written on a track's timeline, in order, also after the song's end.
pub(super) fn on_the_timeline(sound: &Records, track: Id) -> Vec<Placed> {
    clips(sound, track, |_, clip| {
        let at = ticks(clip, "at")?;
        Some((at, at + ticks(clip, "for")?))
    })
}

fn clips(
    sound: &Records,
    track: Id,
    place: impl Fn(Id, &Record) -> Option<(i64, i64)>,
) -> Vec<Placed> {
    let clips = sound.naming_of(track, Kind::Clip).filter_map(|id| {
        let clip = sound.get(id).filter(|clip| clip.owner() == Some(track))?;
        let (at, until) = place(id, clip)?;
        Some(Placed {
            id,
            at,
            until,
            repeats: ticks(clip, "loop")?,
            into: ticks(clip, "from")?,
        })
    });
    let mut clips: Vec<Placed> = clips.collect();
    clips.sort_by_key(|clip| clip.at);
    clips
}

/// A track's stretches so far, and since when it has been as it is now.
struct Track {
    since: i64,
    begins: Begins,
    spans: Vec<Span>,
    /// When it was last told what to play.
    told: Option<i64>,
}

/// Goes forward through the log, and gives each track's stretches.
struct Walk<'a> {
    stage: &'a Stage,
    then: Then,
    tracks: BTreeMap<Id, Track>,
    /// Each course the song had, and since when.
    courses: Vec<(i64, Moves)>,
    /// What's in each clip and on each timeline, until something about it lands.
    inside: HashMap<Id, Arc<Inside>>,
    timelines: HashMap<Id, Arc<Vec<Placed>>>,
    settings: &'a BTreeSet<Which>,
    says: BTreeMap<Which, Vec<(i64, Says)>>,
    nodes: Nodes,
}

/// What each of these tracks played from one running tick to another, and what the song said of these settings. `None` if that isn't
/// known any more.
pub(super) fn listen(
    stage: &Stage,
    tracks: &[Id],
    settings: &BTreeSet<Which>,
    (from, to): (i64, i64),
) -> Option<Heard> {
    let mut then = stage.then().back_to(stage, Ticks(from))?;
    // A note that's held at the start began earlier, and whether it still sounds depends on what has landed since.
    let none = BTreeSet::new();
    let (look, back) = Walk::new(stage, then, (tracks, &none), from).finish(from + 1);
    then = back;
    let look = as_players_gave(stage, look.tracks, (from, from + 1));
    let held = look.values().flatten().flat_map(held);
    let began = held.map(|held| held.key.0).min().unwrap_or(from);
    let began = began.max(stage.loops_go_back_to().0).min(from);
    then = then.back_to(stage, Ticks(began))?;
    // The clock can have gone back, so the last that counts is found from the end.
    let later: Vec<&Noted> = then.later(stage).collect();
    let count = later.iter().rposition(|noted| noted.at.running.0 < to);
    let mut walk = Walk::new(stage, then, (tracks, settings), began);
    for noted in &later[..count.map_or(0, |last| last + 1)] {
        walk.goes_on(noted)?;
    }
    let (mut heard, then) = walk.finish(to);
    heard.nodes.ends(then.sound);
    Some(Heard {
        tracks: as_players_gave(stage, heard.tracks.clone(), (began, to)),
        written: heard.tracks,
        ..heard
    })
}

/// The same with the notes that players gave, wherever one of their loops played. The rest played what's written. The log only
/// knows the written notes, so this comes after every walk through it.
fn as_players_gave(
    stage: &Stage,
    mut tracks: BTreeMap<Id, Vec<Span>>,
    (from, to): (i64, i64),
) -> BTreeMap<Id, Vec<Span>> {
    let mut loops: BTreeMap<Id, Vec<&LoopPlayed>> = BTreeMap::new();
    for one in stage.loops_played() {
        if one.from.0 < to && one.until.is_none_or(|until| until.0 > from) {
            loops.entry(one.track).or_default().push(one);
        }
    }
    let mut afresh: BTreeMap<Id, Vec<i64>> = BTreeMap::new();
    for (at, track) in stage.began_afresh(Ticks(from), Ticks(to)) {
        afresh.entry(track).or_default().push(at.0);
    }
    for (track, spans) in &mut tracks {
        let loops = loops.remove(track).unwrap_or_default();
        let afresh = afresh.remove(track).unwrap_or_default();
        if !loops.is_empty() || !afresh.is_empty() {
            let name = stage.song.records().name(*track).unwrap_or("Kept");
            *spans = with_loops(std::mem::take(spans), &loops, &afresh, name);
        }
    }
    tracks
}

/// One track's stretches, cut wherever a loop begins or is left and wherever it began afresh. `name` is the track's.
fn with_loops(spans: Vec<Span>, loops: &[&LoopPlayed], afresh: &[i64], name: &str) -> Vec<Span> {
    let ends = loops.iter().filter_map(|one| one.until);
    let mut cuts: Vec<i64> = loops
        .iter()
        .map(|one| one.from)
        .chain(ends)
        .map(|at| at.0)
        .collect();
    cuts.extend(afresh);
    cuts.sort_unstable();
    cuts.dedup();
    let mut all = vec![];
    for span in spans {
        let first = cuts.partition_point(|at| *at <= span.from);
        let inside = cuts[first..].iter().copied().take_while(|at| *at < span.to);
        let (mut from, mut begins) = (span.from, span.begins);
        for to in inside.chain([span.to]) {
            if afresh.binary_search(&from).is_ok() {
                begins = Begins::Fresh;
            }
            // They're in order and never share a moment.
            let near = loops.partition_point(|one| one.until.is_some_and(|until| until.0 <= from));
            let gave = loops.get(near).filter(|one| one.from.0 <= from);
            let lets_go = lets_go(loops, near, from);
            let written = span.source.as_ref();
            let whole = gave.filter(|one| one.clip.is_none());
            let whole = whole.and_then(|one| one.notes.as_ref().map(|notes| (one, notes)));
            all.push(if let Some((one, notes)) = whole {
                let under = written.filter(|clip| !clip.inside.curves.is_empty());
                // No notes is silence, as if no clip were there.
                let has_any = !notes.is_empty() || under.is_some();
                Span {
                    from,
                    to,
                    // Its notes don't care which clip is there. The rest of one that was let go before isn't played.
                    begins: match begins {
                        Begins::Clip => Begins::GoesOn,
                        begins => begins,
                    },
                    lets_go,
                    source: has_any.then(|| gave_by(one, notes, None, name, vec![])),
                    under: under.cloned(),
                    is_song: false,
                }
            } else {
                let gave = gave.and_then(|one| gave_in(one, written?));
                Span {
                    from,
                    to,
                    begins,
                    lets_go,
                    is_song: span.is_song && gave.is_none(),
                    source: gave.or_else(|| written.cloned()),
                    under: None,
                }
            });
            (from, begins) = (to, Begins::GoesOn);
        }
    }
    all
}

/// Whether all that sounded on the track is over here, as the engine is told it: a loop begins or ends for which its player gave the
/// notes. `near` is the first loop that isn't over by then.
fn lets_go(loops: &[&LoopPlayed], near: usize, at: i64) -> bool {
    let next = loops.get(near).filter(|one| one.from.0 == at);
    let before = near.checked_sub(1).map(|before| loops[before]);
    let ended = before.filter(|one| one.notes.is_some() && one.until == Some(Ticks(at)));
    // Its player can also have begun to give others partway through the same loop.
    let goes_on = |one: &LoopPlayed| next.is_some_and(|next| next.begins == one.begins);
    next.is_some_and(|next| next.over.0 == at) || ended.is_some_and(|one| !goes_on(one))
}

/// What a clip played in one loop of its player. Nothing if that was what's written.
fn gave_in(one: &LoopPlayed, written: &Source) -> Option<Source> {
    let notes = one.notes.as_ref().filter(|_| one.clip == written.clip)?;
    let Inside { name, curves, .. } = &*written.inside;
    Some(gave_by(one, notes, written.clip, name, curves.clone()))
}

fn gave_by(
    one: &LoopPlayed,
    notes: &[Note],
    clip: Option<Id>,
    name: &str,
    curves: Vec<NewCurve>,
) -> Source {
    let notes = notes.iter().map(|note| Written {
        at: note.at.0,
        len: note.long.0,
        pitch: note.key.into(),
        vel: note.velocity.into(),
    });
    Source {
        clip,
        zero: one.begins.0,
        repeats: one.long.0,
        inside: Arc::new(Inside {
            name: name.to_string(),
            notes: notes.collect(),
            curves,
        }),
        player: Some(one.player),
    }
}

impl<'a> Walk<'a> {
    fn new(
        stage: &'a Stage,
        then: Then,
        (tracks, settings): (&[Id], &'a BTreeSet<Which>),
        from: i64,
    ) -> Walk<'a> {
        let track = |track: &Id| {
            let begins = Track {
                since: from,
                begins: Begins::GoesOn,
                spans: vec![],
                told: None,
            };
            (*track, begins)
        };
        let mut walk = Walk {
            stage,
            tracks: tracks.iter().map(track).collect(),
            courses: vec![(from, then.course)],
            then,
            inside: HashMap::new(),
            timelines: HashMap::new(),
            settings,
            says: BTreeMap::new(),
            nodes: Nodes::default(),
        };
        walk.reads(from, |_| true);
        walk
    }

    /// Looks at what the song says from here on of the settings of these nodes.
    fn reads(&mut self, at: i64, is_it: impl Fn(Id) -> bool) {
        for which in self.settings.iter().filter(|(node, _)| is_it(*node)) {
            let now = Says::of(&self.then.sound, which);
            let all = self.says.entry(which.clone()).or_default();
            all.pop_if(|(since, _)| *since >= at);
            if all.last().is_none_or(|(_, last)| *last != now) {
                all.push((at, now));
            }
        }
    }

    /// The nodes that these facts say something about: of themselves, or of the automation of their settings.
    fn nodes_of(&self, facts: &[Fact]) -> BTreeSet<Id> {
        let sound = &self.then.sound;
        let node = |fact: &Fact| {
            let curve = match fact.id().kind() {
                Kind::Node => return Some(fact.id()),
                Kind::Curve => fact.id(),
                Kind::Point => sound.get(fact.id())?.owner()?,
                _ => return None,
            };
            sound.get(curve)?.get("node")?.id()
        };
        facts.iter().filter_map(node).collect()
    }

    fn follows(&self, track: Id) -> bool {
        !self.then.tracks.contains_key(&track)
    }

    /// Closes what a track has played up to here, before something changes it.
    fn cut(&mut self, track: Id, at: i64, begins: Begins) {
        let Some(open) = self.tracks.get(&track) else {
            return;
        };
        let (since, first) = (open.since, open.begins);
        let more = match since < at {
            true => self.stretches(track, (since, at), first),
            false => vec![],
        };
        let open = self.tracks.get_mut(&track).expect("it was just there");
        open.begins = match since < at {
            true => begins,
            false => first.max(begins),
        };
        open.since = open.since.max(at);
        open.spans.extend(more);
    }

    fn inside(&mut self, clip: Id) -> Arc<Inside> {
        let sound = &self.then.sound;
        let inside = self.inside.entry(clip);
        inside
            .or_insert_with(|| Arc::new(Inside::of(sound, clip)))
            .clone()
    }

    fn stretches(&mut self, track: Id, (from, to): (i64, i64), first: Begins) -> Vec<Span> {
        let span = |from, to, begins, source, is_song| Span {
            from,
            to,
            begins,
            lets_go: false,
            source,
            under: None,
            is_song,
        };
        match self.then.tracks.get(&track).cloned() {
            Some(OnTrack::Nothing { .. }) => vec![span(from, to, first, None, false)],
            Some(OnTrack::Clip { clip, since, .. }) => {
                let record = self.then.sound.get(clip);
                // As the translator does: it plays for as long as it's on this track.
                let record = record.filter(|record| record.owner() == Some(track));
                let loops = record.and_then(|r| Some((ticks(r, "loop")?, ticks(r, "from")?)));
                let source = loops.map(|(repeats, into)| Source {
                    clip: Some(clip),
                    zero: since.0 - into,
                    repeats,
                    inside: self.inside(clip),
                    player: None,
                });
                vec![span(from, to, first, source, false)]
            }
            Some(OnTrack::Timeline) | None => {
                let sound = &self.then.sound;
                let clips = self.timelines.entry(track);
                let clips = clips.or_insert_with(|| Arc::new(timeline(sound, track)));
                let clips = clips.clone();
                let (mut all, mut begins) = (vec![], first);
                for pass in self.then.course.passes(from, to) {
                    if pass.went_back {
                        begins = Begins::Fresh;
                    }
                    let mut at = pass.from;
                    let near = clips.partition_point(|clip| clip.until + pass.apart <= at);
                    for clip in &clips[near..] {
                        let (x, y) = (clip.at + pass.apart, clip.until + pass.apart);
                        if x >= pass.to {
                            break;
                        }
                        if x > at {
                            all.push(span(at, x, begins, None, true));
                            begins = Begins::GoesOn;
                        }
                        if x >= at {
                            begins = begins.max(Begins::Clip);
                        }
                        let source = clip.source(pass.apart, self.inside(clip.id));
                        let (x, y) = (x.max(at), y.min(pass.to));
                        all.push(span(x, y, begins, Some(source), true));
                        (at, begins) = (y, Begins::GoesOn);
                    }
                    if at < pass.to {
                        all.push(span(at, pass.to, begins, None, true));
                    }
                    begins = Begins::GoesOn;
                }
                all
            }
        }
    }

    /// Nobody heard what was played from here on, so it's as if that hadn't been. What landed there stays.
    fn goes_back(&mut self, at: i64) {
        for track in self.tracks.values_mut() {
            track.spans.retain(|span| span.from < at);
            if let Some(last) = track.spans.last_mut() {
                last.to = last.to.min(at);
            }
            if track.since > at {
                track.since = at;
                let was_told = track.told.is_some_and(|told| told > at);
                track.begins = match was_told {
                    true => Begins::Fresh,
                    false => track.begins,
                };
            }
        }
        while self.courses.len() > 1 && self.courses.last().is_some_and(|(since, _)| *since > at) {
            self.courses.pop();
        }
        let mut again = BTreeSet::new();
        for ((node, _), all) in &mut self.says {
            while all.pop_if(|(since, _)| *since > at).is_some() {
                again.insert(*node);
            }
        }
        self.reads(at, |node| again.contains(&node));
        self.nodes.goes_back(at);
    }

    fn goes_on(&mut self, noted: &Noted) -> Option<()> {
        let at = noted.at.running.0;
        let all: Vec<Id> = self.tracks.keys().copied().collect();
        if self.courses.last().is_some_and(|(since, _)| *since > at)
            || self.tracks.values().any(|track| track.since > at)
        {
            self.goes_back(at);
        }
        let facts = noted.facts(self.stage)?;
        if !facts.is_empty() {
            let mut touched = Touched::by(&self.then.sound, &facts);
            // Another end of the song can be about every clip, and about all automation.
            let ends = |fact: &Fact| matches!(fact, Fact::Set { id: Id::SONG, field, .. } if field.to_string() == "end");
            let another_end = facts.iter().any(ends);
            if another_end {
                touched.tracks.extend(&all);
            }
            for track in &touched.tracks {
                self.cut(*track, at, Begins::GoesOn);
                self.timelines.remove(track);
            }
            touched
                .clips
                .iter()
                .for_each(|clip| drop(self.inside.remove(clip)));
            // Only those can have changed: with much automation, reading all of it at every landing takes long. What's taken out is
            // found before, and what's new after.
            let mut nodes = BTreeSet::new();
            if !self.settings.is_empty() {
                nodes = self.nodes_of(&facts);
            }
            let before = Nodes::before(&self.then.sound, &facts);
            self.then.sound.apply_again(facts.clone()).ok()?;
            self.nodes.become_others(at, before, &self.then.sound);
            if !self.settings.is_empty() {
                nodes.extend(self.nodes_of(&facts));
                self.reads(at, |node| another_end || nodes.contains(&node));
            }
        }
        for did in &noted.did {
            match did {
                // What players gave is put in afterwards.
                Did::Loop { .. } | Did::Player { .. } => {}
                // Everything that played is kept, also what a solo kept from being heard.
                Did::Solo { .. } => {}
                Did::Track { track, now, .. } => {
                    self.cut(*track, at, Begins::Fresh);
                    if let Some(track) = self.tracks.get_mut(track) {
                        track.told = Some(at);
                    }
                    match now {
                        OnTrack::Timeline => drop(self.then.tracks.remove(track)),
                        now => drop(self.then.tracks.insert(*track, now.clone())),
                    }
                }
                Did::Course { now, .. } => {
                    // What was heard before, and not what the stage had done ahead of it.
                    let was = self.courses.last().expect("there's always one").1;
                    // If it was to go back right here and that was called off, it went straight on.
                    let is_fresh = was.comes_to(at) != now.at(Ticks(at));
                    let resumes = !was.is_playing && now.is_playing;
                    for track in &all {
                        let begins = match self.follows(*track) {
                            true if is_fresh => Begins::Fresh,
                            _ if resumes => Begins::Resumed,
                            true => Begins::GoesOn,
                            false => continue,
                        };
                        self.cut(*track, at, begins);
                    }
                    self.then.course = *now;
                    self.courses.push((at, *now));
                }
            }
        }
        Some(())
    }

    /// What each track played until here, and the moment it has come to, with the song as it sounded then.
    fn finish(mut self, at: i64) -> (Heard, Then) {
        for track in self.tracks.keys().copied().collect::<Vec<_>>() {
            self.cut(track, at, Begins::GoesOn);
        }
        let spans = self.tracks.into_iter();
        let spans = spans.map(|(id, mut track)| {
            track.spans.retain(|span| span.from < at);
            if let Some(last) = track.spans.last_mut() {
                last.to = last.to.min(at);
            }
            (id, track.spans)
        });
        let heard = Heard {
            tracks: spans.collect(),
            written: BTreeMap::new(),
            courses: self.courses,
            says: self.says,
            nodes: self.nodes,
            to: at,
        };
        (heard, self.then)
    }
}

/// What some facts are about, of what tracks play.
#[derive(Default)]
struct Touched {
    tracks: BTreeSet<Id>,
    clips: BTreeSet<Id>,
}

impl Touched {
    fn by(sound: &Records, facts: &[Fact]) -> Touched {
        // Whatever holds something before these facts, or because of them.
        let mut holders: HashMap<Id, Vec<Id>> = HashMap::new();
        for fact in facts {
            let holder = match fact {
                Fact::Made(_, record) | Fact::Gone(_, record) => record.owner(),
                Fact::Set { field, now, .. } if field.to_string() == "in" => {
                    now.as_ref().and_then(Value::id)
                }
                Fact::Set { .. } => None,
            };
            let id = fact.id();
            let all = holders.entry(id).or_default();
            all.extend(holder);
            all.extend(sound.get(id).and_then(Record::owner));
        }
        let of = |id: Id| {
            let known = holders.get(&id).cloned();
            known.unwrap_or_else(|| sound.get(id).and_then(Record::owner).into_iter().collect())
        };
        let mut touched = Touched::default();
        for id in holders.keys() {
            // A point is in a curve, a curve or a note is in a clip, and a clip is on a track.
            let mut next = vec![*id];
            while let Some(id) = next.pop() {
                match id.kind() {
                    Kind::Clip => {
                        touched.clips.insert(id);
                        touched.tracks.extend(of(id));
                    }
                    Kind::Note | Kind::Curve | Kind::Point => next.extend(of(id)),
                    _ => {}
                }
            }
        }
        touched
    }
}

/// When it began as written, and its pitch. On one track that's the same note, whichever clip it's in.
type Key = (i64, i64);

pub(super) struct Held {
    pub key: Key,
    end: i64,
    vel: i64,
}

/// The notes that are held at the start of a stretch, though they began before it.
pub(super) fn held(span: &Span) -> Vec<Held> {
    let Some(source) = &span.source else {
        return vec![];
    };
    let into = (span.from - source.zero).rem_euclid(source.repeats);
    let before = source.inside.notes.iter().take_while(|note| note.at < into);
    let held = before.filter_map(|note| {
        let end = (note.at + note.len).min(source.repeats);
        (end > into).then_some(Held {
            key: (span.from - (into - note.at), note.pitch),
            end: span.from + (end - into),
            vel: note.vel,
        })
    });
    held.collect()
}

/// The notes that sounded, and where all the notes of the track were cut at once and began anew.
pub(super) fn sounded(spans: &[Span]) -> (Vec<Sounded>, Vec<i64>) {
    let (mut all, mut breaks): (Vec<Sounded>, _) = (vec![], vec![]);
    // Those still sounding, and where each is in `all`.
    let mut on: Vec<(Key, usize)> = vec![];
    for span in spans {
        let from = span.from;
        let held = held(span);
        let goes_on = |key: Key| !span.lets_go && on.iter().any(|(other, _)| *other == key);
        let all_sound = held.iter().all(|h| goes_on(h.key));
        let is_fresh = span.begins == Begins::Fresh || span.begins == Begins::Resumed && !all_sound;
        let plays_the_rest = is_fresh || span.begins == Begins::Clip;
        if is_fresh || plays_the_rest && !all_sound {
            breaks.push(from);
        }
        for (key, n) in std::mem::take(&mut on) {
            // One that was over by the moment something landed stays so, also if it's longer from then on.
            let is_over = span.begins == Begins::GoesOn && all[n].end <= from;
            let same = held
                .iter()
                .find(|h| h.key == key && !is_fresh && !span.lets_go && !is_over);
            if let Some(same) = same {
                all[n].end = same.end;
                on.push((key, n));
            } else {
                all[n].end = all[n].end.min(from);
            }
        }
        for h in held {
            // A note that an edit puts where the song already is isn't played.
            if plays_the_rest && !on.iter().any(|(key, _)| *key == h.key) {
                on.push((h.key, all.len()));
                all.push(Sounded {
                    start: from,
                    end: h.end,
                    pitch: h.key.1,
                    vel: h.vel,
                    since: from - h.key.0,
                });
            }
        }
        if let Some(source) = &span.source {
            let (notes, repeats) = (&source.inside.notes, source.repeats);
            let mut zero = source.zero + (from - source.zero).div_euclid(repeats) * repeats;
            while zero < span.to {
                let first = notes.partition_point(|note| zero + note.at < from);
                for note in &notes[first..] {
                    let start = zero + note.at;
                    if note.at >= repeats || start >= span.to {
                        break;
                    }
                    let end = zero + (note.at + note.len).min(repeats);
                    if end >= span.to {
                        on.push(((start, note.pitch), all.len()));
                    }
                    all.push(Sounded {
                        start,
                        end,
                        pitch: note.pitch,
                        vel: note.vel,
                        since: 0,
                    });
                }
                zero += repeats;
            }
        }
        // One that ends right here goes on if the next clip has it too.
        on.retain(|(_, n)| all[*n].end >= span.to);
    }
    let last = spans.last().map_or(0, |span| span.to);
    for (_, n) in on {
        all[n].end = all[n].end.min(last);
    }
    (all, breaks)
}

/// The part of what sounded between two running ticks, as if it had begun at the first.
pub(super) fn part(all: &[Sounded], from: i64, to: i64) -> Vec<Sounded> {
    let part = all.iter();
    let part = part.filter(|one| one.start < to && one.end > from && one.end > one.start);
    let part = part.map(|one| Sounded {
        start: one.start.max(from),
        end: one.end.min(to),
        since: one.since + (from - one.start).max(0),
        ..*one
    });
    let mut part: Vec<Sounded> = part.collect();
    part.sort();
    part
}

/// One track's timeline as the song has it, read once for every stretch that's asked about.
pub(super) struct There<'a> {
    sound: &'a Records,
    clips: Vec<Placed>,
    inside: HashMap<Id, Arc<Inside>>,
}

impl<'a> There<'a> {
    pub fn on(sound: &'a Records, track: Id) -> There<'a> {
        There {
            sound,
            clips: timeline(sound, track),
            inside: HashMap::new(),
        }
    }

    /// What it plays from one place to another, if playing began there.
    pub fn plays(&mut self, from: i64, to: i64) -> Vec<Span> {
        let span = |from: i64, to: i64, source: Option<Source>| Span {
            from,
            to,
            begins: Begins::Clip,
            lets_go: false,
            source,
            under: None,
            is_song: true,
        };
        let (mut spans, mut at) = (vec![], from);
        // They're in order and never share a moment.
        let first = self.clips.partition_point(|clip| clip.until <= from);
        for clip in &self.clips[first..] {
            let (x, y) = (clip.at.max(from), clip.until.min(to));
            if clip.at >= to {
                break;
            }
            if x >= y {
                continue;
            }
            if x > at {
                spans.push(span(at, x, None));
            }
            let sound = self.sound;
            let inside = self.inside.entry(clip.id);
            let inside = inside.or_insert_with(|| Arc::new(Inside::of(sound, clip.id)));
            spans.push(span(x, y, Some(clip.source(0, inside.clone()))));
            at = y;
        }
        if at < to {
            spans.push(span(at, to, None));
        }
        spans
    }
}

/// Curves in clips that move settings from one tick to another.
#[derive(Debug, PartialEq)]
pub(super) struct Moving {
    pub from: i64,
    pub to: i64,
    /// Where in its loop tick 0 would be, and how long that is.
    pub zero: i64,
    pub repeats: i64,
    pub curves: Vec<NewCurve>,
}

/// What moved settings in these stretches, this many ticks later than it did.
pub(super) fn moving<'a>(
    spans: impl IntoIterator<Item = &'a Span>,
    (from, to): (i64, i64),
    by: i64,
) -> Vec<Moving> {
    let mut all: Vec<Moving> = vec![];
    for span in spans {
        let (x, y) = (span.from.max(from) + by, span.to.min(to) + by);
        let moves = span.under.as_ref().or(span.source.as_ref());
        let Some(source) = moves.filter(|_| x < y) else {
            continue;
        };
        if source.inside.curves.is_empty() {
            continue;
        }
        let zero = (source.zero + by).rem_euclid(source.repeats);
        match all.last_mut() {
            // It goes on, though something else landed in between.
            Some(last)
                if (last.to, last.zero, last.repeats) == (x, zero, source.repeats)
                    && last.curves == source.inside.curves =>
            {
                last.to = y;
            }
            _ => all.push(Moving {
                from: x,
                to: y,
                zero,
                repeats: source.repeats,
                curves: source.inside.curves.clone(),
            }),
        }
    }
    all
}
