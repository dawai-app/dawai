//! When something should land and whether it can be heard before then, worked out a second time: by walking through the
//! song from one beat line to the next, as "When changes land" in plan/core.md says.
use song::{Fact, Id, Kind, Record, Records, Song, Step, Value};
use stage::{OnTrack, Stage, When};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use time::{BarBeat, Line, SignatureChange, TempoChange, Ticks, TimeMap};

/// What each track plays that doesn't follow the timeline.
pub type Launched = BTreeMap<Id, OnTrack>;

/// The running tick this clip was launched on, if that's what the track was told to play.
fn since(on: &OnTrack, clip: Id) -> Option<i64> {
    match on {
        OnTrack::Clip {
            clip: its, since, ..
        } if *its == clip => Some(since.0),
        _ => None,
    }
}

/// The tempos and signatures of a song.
pub fn time_map(song: &Records) -> TimeMap {
    let at = |r: &Record| r.get("at").unwrap().time().unwrap();
    let whole = |r: &Record, field| r.get(field).unwrap().whole().unwrap() as u32;
    let signatures = song.of(Kind::Signature).map(|(_, r)| SignatureChange {
        at: at(r),
        top: whole(r, "top"),
        bottom: whole(r, "bottom"),
    });
    let tempos = song.of(Kind::Tempo).map(|(_, r)| TempoChange {
        at: at(r),
        bpm: r.get("bpm").unwrap().number().unwrap(),
        glides: r.get("then") == Some(&"line".into()),
    });
    TimeMap::new(&signatures.collect::<Vec<_>>(), &tempos.collect::<Vec<_>>()).unwrap()
}

/// Where playing is, and which way it goes from there.
#[derive(Clone, Debug)]
pub struct Course {
    pub running: i64,
    song: i64,
    round: Option<(i64, i64)>,
    map: TimeMap,
}

/// A stretch played without going back: from a running tick, and between two places in the song.
struct Leg {
    running: i64,
    from: i64,
    to: i64,
}

impl Course {
    pub fn new(stage: &Stage) -> Course {
        let (now, round) = (stage.now(), stage.course().goes_round());
        let round = round.map(|(from, to)| (from.0, to.0));
        Course {
            running: now.running.0,
            song: now.song.0,
            round,
            map: stage.time_map().clone(),
        }
    }

    /// What's played, one leg after the other. The last never ends.
    fn legs(&self) -> impl Iterator<Item = Leg> {
        let (mut running, mut from) = (self.running, Some(self.song));
        std::iter::from_fn(move || {
            let to = self.round.map_or(i64::MAX, |(_, to)| to);
            let leg = Leg {
                running,
                from: from?,
                to,
            };
            running = running.saturating_add(to - leg.from);
            from = self.round.map(|(from, _)| from);
            Some(leg)
        })
    }

    /// The running ticks of every line of a kind, from here on. A stretch without any has one each time it goes back.
    fn lines(&self, line: Line) -> impl Iterator<Item = i64> {
        let next = move |at: i64| self.map.next(line, Ticks(at)).0;
        let none = self.round.is_some_and(|(from, to)| next(from) >= to);
        self.legs().enumerate().flat_map(move |(n, leg)| {
            let each = std::iter::successors(Some(next(leg.from)), move |at| Some(next(at + 1)));
            let each = each.take_while(move |at| *at < leg.to);
            let back = (none && n > 0).then_some(leg.running);
            back.into_iter()
                .chain(each.map(move |at| leg.running + (at - leg.from)))
        })
    }

    fn first(&self, line: Line) -> i64 {
        self.lines(line).next().unwrap()
    }

    /// How many bar lines there still are up to a moment, and that one counts.
    pub fn bars_to_go(&self, moment: Ticks) -> usize {
        self.lines(Line::Bar)
            .take(10_000)
            .take_while(|at| *at <= moment.0)
            .count()
            .max(1)
    }

    fn start_of(&self, bar: i64) -> i64 {
        let bar = BarBeat { bar, beat: 1.0 };
        self.map.ticks_at_bar_beat(bar).unwrap().0
    }

    /// Whether the song is past the start of a bar.
    pub fn is_past(&self, bar: i64) -> bool {
        self.song > self.start_of(bar)
    }

    /// The first time the song is at or past a bar. Going round, two legs show all there is.
    fn reaches(&self, bar: i64) -> Option<i64> {
        let start = self.start_of(bar);
        let mut legs = self.legs().take(2);
        legs.find_map(|leg| {
            let at = start.max(leg.from);
            (at < leg.to).then_some(leg.running + (at - leg.from))
        })
    }

    /// The next time the song is right at a bar that has gone by. After a whole time round it's all the same.
    pub fn comes_round(&self, bar: i64) -> Option<Ticks> {
        let start = self.start_of(bar);
        let mut legs = self.legs().take(2);
        let leg = legs.find(|leg| (leg.from..leg.to).contains(&start))?;
        Some(Ticks(leg.running + (start - leg.from)))
    }

    /// The end of the loop of the longest of these clips that's playing.
    fn end_of_loop(&self, clips: &[Id], sound: &Records, launched: &Launched) -> Option<i64> {
        let mut longest: Option<(i64, i64)> = None;
        for clip in clips {
            let Some(record) = sound.get(*clip) else {
                continue;
            };
            let time = |field| record.get(field).and_then(Value::time).map_or(0, |t| t.0);
            let long = time("loop");
            // On the track it's on now, because it can have been moved since.
            let on = launched.get(&record.owner().unwrap());
            let began = on.and_then(|on| since(on, *clip));
            let (played, rest) = match began {
                Some(began) => (self.running - began, i64::MAX),
                None if launched.contains_key(&record.owner().unwrap()) => continue,
                None if record.get("at").is_none() => continue,
                None => {
                    let left = self.round.map_or(i64::MAX, |(_, to)| to - self.song);
                    let played = self.song - time("at");
                    (played, (time("for") - played).min(left))
                }
            };
            if played < 0 || rest <= 0 {
                continue;
            }
            // The first loop end from here on that isn't where the clip began.
            let times = (time("from") + played.max(1) + long - 1) / long;
            let left = (times * long - time("from") - played).min(rest);
            if longest.is_none_or(|(l, _)| long >= l) {
                longest = Some((long, self.running + left));
            }
        }
        longest.map(|(_, at)| at)
    }

    /// When something should land, if it was asked for here or has `bars` to go. `Err` if it has to be refused.
    pub fn moment(
        &self,
        asked: When,
        bars: Option<usize>,
        clips: &[Id],
        sound: &Records,
        launched: &Launched,
    ) -> Result<Option<Ticks>, ()> {
        let nth = |n: usize| self.lines(Line::Bar).nth(n - 1).unwrap();
        let at = match asked {
            When::Now => self.running,
            When::Beat => self.first(Line::Beat),
            When::Bar => nth(bars.unwrap_or(1)),
            When::FourBars => match bars {
                Some(bars) => nth(bars),
                None => self.first(Line::Bars(NonZeroU32::new(4).unwrap())),
            },
            When::Loop => {
                let end = self.end_of_loop(clips, sound, launched);
                end.or(bars.map(nth)).ok_or(())?
            }
            When::AtBar(bar) if bars.is_none() && self.is_past(bar) => {
                return self.comes_round(bar).map(Some).ok_or(());
            }
            When::AtBar(bar) => return Ok(self.reaches(bar).map(Ticks)),
        };
        Ok(Some(Ticks(at)))
    }

    /// The places in the song played before a moment. If it never comes, that's all that will be.
    fn played_before(&self, moment: Option<Ticks>) -> Vec<(i64, i64)> {
        let until = moment.map_or(i64::MAX, |at| at.0);
        let legs = self.legs().take(3).filter(|leg| leg.running < until);
        let part = |leg: Leg| {
            let to = leg.from.saturating_add(until - leg.running);
            (leg.from, leg.to.min(to))
        };
        legs.map(part).collect()
    }
}

/// The clips an edit touches, and whether it's in one at all.
fn clip_of(id: Id, look: &dyn Fn(Id) -> Vec<Record>) -> BTreeSet<Id> {
    match id.kind() {
        Kind::Clip => [id].into(),
        Kind::Note | Kind::Point | Kind::Curve => {
            let owners = look(id).into_iter().filter_map(|r| r.owner());
            owners.flat_map(|of| clip_of(of, look)).collect()
        }
        _ => BTreeSet::new(),
    }
}

/// The clips an edit is about, as the song was before it. A step can turn out to change nothing, and still count.
pub fn clips(steps: &[Step], facts: &[Fact], before: &Records) -> Vec<Id> {
    let look = |id| -> Vec<Record> { before.get(id).cloned().into_iter().collect() };
    let asked = steps.iter().flat_map(|step| match step {
        Step::Make { fields, .. } => {
            let mut holder = fields.iter().filter(|(name, _)| name == "in");
            vec![holder.find_map(|(_, value)| value.id())]
        }
        Step::Set { id, field, to } => {
            let into = to.as_ref().filter(|_| field == "in");
            vec![Some(*id), into.and_then(Value::id)]
        }
        Step::Remove(_) => vec![],
    });
    let gone = facts.iter().filter(|fact| matches!(fact, Fact::Gone(..)));
    let all = asked.flatten().chain(gone.map(Fact::id));
    let all = all.flat_map(|id| clip_of(id, &look));
    let there = all.filter(|id| before.get(*id).is_some());
    there.collect::<BTreeSet<_>>().into_iter().collect()
}

/// Whether nobody hears any of this before its moment. `cued` are the clips that waiting cues are about.
pub fn is_silent(
    facts: &[Fact],
    song: &Song,
    sound: &Records,
    before: (&Course, Option<Ticks>),
    launched: &Launched,
    cued: &BTreeSet<Id>,
) -> bool {
    let (course, moment) = before;
    let played = course.played_before(moment);
    let look = |id: Id| -> Vec<Record> {
        let there = [song.records().get(id).cloned(), sound.get(id).cloned()];
        let was = facts.iter().filter_map(|fact| match fact {
            Fact::Made(of, r) | Fact::Gone(of, r) if *of == id => Some(r.clone()),
            _ => None,
        });
        there.into_iter().flatten().chain(was).collect()
    };
    let clip_plays = |clip: Id| {
        let time = |r: &Record, field| r.get(field).and_then(Value::time).map(|t| t.0);
        let on_timeline = look(clip).into_iter().any(|r| {
            let Some(at) = time(&r, "at") else {
                return false;
            };
            let end = at.saturating_add(time(&r, "for").unwrap());
            played.iter().any(|(from, to)| at < *to && *from < end)
        });
        let playing = launched.values().any(|on| since(on, clip).is_some());
        moment.is_none() || on_timeline || playing || cued.contains(&clip)
    };
    facts.iter().all(|fact| {
        let id = fact.id();
        let field = match fact {
            Fact::Set { field, .. } => field.to_string(),
            _ => String::new(),
        };
        let quiet: &[&str] = match id.kind() {
            Kind::Song | Kind::Row | Kind::Section => return true,
            Kind::Track => &["name", "colour", "order"],
            Kind::Node => &["name", "x", "y"],
            Kind::Sample if matches!(fact, Fact::Made(..)) => return true,
            Kind::Sample | Kind::Clip => &["name"],
            _ => &[],
        };
        if quiet.contains(&field.as_str()) {
            return true;
        }
        let in_clips = clip_of(id, &look);
        // A curve that's ever the arrangement's isn't only in clips.
        let curves = |id: Id| match id.kind() {
            Kind::Point => look(id).into_iter().filter_map(|r| r.owner()).collect(),
            Kind::Curve => vec![id],
            _ => vec![],
        };
        let mut arranged = curves(id).into_iter().flat_map(look);
        let arranged = arranged.any(|r| r.owner().is_none());
        !in_clips.is_empty() && !arranged && !in_clips.into_iter().any(clip_plays)
    })
}
