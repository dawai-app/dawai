//! The song as a plan.
use crate::clips::{Plays, Span, notes, spans};
use crate::ids::{beside_mute, cable_id, copy_id, node_id};
use crate::nodes::{SOUND, TRIGGER, VOICES_LEAVE};
use crate::performed::{Given, NEVER_AGAIN, Performed};
use crate::recordings::{Made, Recordings};
use crate::values::{at, number, points};
use engine::plan::Node;
use engine::{
    Cable, Clock, Curve, CurvePattern, Entry, EntryValue, Goes, NodeId, Note, Plan, Point, Set,
    Then, Track,
};
use kit::describe::{Def, Setting, Unit, find};
use song::{Fact, Id, Kind, Part, Record, Records, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use time::{SignatureChange, TempoChange, Ticks, TimeMap};

/// Turns one copy of the song into plans: the song itself, the copy that's sounding, or someone's private try. **Each copy
/// has a translator of its own,** because it keeps what can be long from one plan to the next: notes, curves and
/// recordings. A clone shares all of that, so it's cheap. A try starts from a clone of the one for what it's made on.
///
/// Whatever is kept, the plan is always the one that a new translator would make.
#[derive(Clone, Default)]
pub struct Translator {
    /// By clip.
    notes: HashMap<Id, Arc<[Note]>>,
    /// By curve.
    points: HashMap<Id, Arc<[Point]>>,
    made: Made,
}

impl Translator {
    /// Say so whenever the records have changed, with everything that was done to them, once it's done. Only what these
    /// touched is worked out again.
    pub fn changed(&mut self, records: &Records, facts: &[Fact]) {
        for fact in facts {
            let id = fact.id();
            // A note or a point changes what it's in, and what it was in.
            let holder = |record: &Record| record.owner();
            let now = records.get(id).and_then(holder);
            let was = match fact {
                Fact::Gone(_, record) | Fact::Made(_, record) => record.owner(),
                Fact::Set { field, was, .. } if field.to_string() == "in" => {
                    was.as_ref().and_then(Value::id)
                }
                Fact::Set { .. } => None,
            };
            let holders = [now, was].into_iter().flatten();
            match id.kind() {
                Kind::Note => holders.for_each(|clip| drop(self.notes.remove(&clip))),
                Kind::Point => holders.for_each(|curve| drop(self.points.remove(&curve))),
                // How long its loop is says which of its notes are heard.
                Kind::Clip => drop(self.notes.remove(&id)),
                Kind::Curve => drop(self.points.remove(&id)),
                // What a node is says which number each choice is. Its settings say nothing about its curves.
                Kind::Node if !matches!(fact, Fact::Set { field, .. } if field.to_string() != "is") => {
                    for curve in records.naming_of(id, Kind::Curve) {
                        self.points.remove(&curve);
                    }
                }
                _ => {}
            }
        }
    }

    /// Lets go of every recording that isn't among these any more. Otherwise it's kept until the plan after the next.
    pub fn forgets_recordings(&mut self, all: &Recordings) {
        self.made.forgets(all);
    }

    /// The whole song as it is now, with what's performed beside it. A recording that isn't loaded is left empty in it.
    ///
    /// It can't fail for the records of a song that was made with [`nodes`](crate::nodes()).
    pub fn plan(
        &mut self,
        records: &Records,
        performed: &Performed,
        recordings: &Recordings,
    ) -> Result<Plan, String> {
        self.made.begin();
        let tracks = records.of(Kind::Track).map(|(id, _)| id);
        let raw = left_from_raw(records);
        let mut plan = Plan {
            time: time_map(records)?,
            tracks: vec![],
            cables: vec![],
            heard: node_id(own(records, Id::MAIN, Part::Out)?),
        };
        // What's in the song itself, such as its macros, and then each track.
        for holder in [Id::SONG].into_iter().chain(tracks) {
            let plays = performed.tracks.get(&holder).copied().unwrap_or_default();
            let spans = spans(records, holder, plays);
            let mut work = Work {
                kept: self,
                records,
                recordings,
                performed,
                spans: &spans,
            };
            let mut track = Track {
                nodes: work.nodes(holder)?,
                plays: work.plays(holder)?,
                over: performed.players.get(&holder).map(|player| player.over),
                loud: match holder.kind() {
                    // How loud it is once it leaves. For the main track that's after its limiter.
                    Kind::Track => Some(node_id(own(records, holder, Part::Out)?)),
                    _ => None,
                },
            };
            if raw.contains(&holder) {
                let is = definition(records, own(records, holder, Part::In)?)?;
                track.nodes.push(Node::new(beside_mute(holder), is));
            }
            plan.tracks.push(track);
        }
        for (id, cable) in records.of(Kind::Cable) {
            plan.cables.extend(cables(records, &raw, id, cable)?);
        }
        Ok(plan)
    }

    /// What a track plays at this moment, as in a plan: the clips there, and what a player gives in their place.
    pub(crate) fn patterns_at(
        &mut self,
        records: &Records,
        performed: &Performed,
        track: Id,
        (at, running): (Ticks, Ticks),
    ) -> Result<Vec<engine::Pattern>, String> {
        let plays = performed.tracks.get(&track).copied().unwrap_or_default();
        let is_on = |from: Ticks, to: Option<Ticks>, counts| {
            let at = if counts == Clock::Song { at } else { running };
            from <= at && to.is_none_or(|to| at < to)
        };
        let mut spans = spans(records, track, plays);
        spans.retain(|span| is_on(span.from, span.to, span.counts));
        let mut work = Work {
            kept: self,
            records,
            recordings: &Recordings::default(),
            performed,
            spans: &spans,
        };
        let mut all = work.plays(track)?;
        all.retain(|one| is_on(one.from, one.to, one.counts));
        Ok(all)
    }

    /// The same as [`value_before`] for many at one moment. What several of them need is only worked out once, and curves are
    /// kept from one time to the next, as for plans.
    pub fn values_before<'a>(
        &mut self,
        records: &Records,
        performed: &Performed,
        settings: impl IntoIterator<Item = (Id, &'a str)>,
        (at, running): (Ticks, Ticks),
    ) -> Vec<Option<f32>> {
        let mut clips = HashMap::<Id, Vec<Span>>::new();
        let recordings = Recordings::default();
        let value = |(node, setting): (Id, &str)| {
            let is = definition(records, node).ok()?;
            let setting = is.setting(setting).filter(|s| s.unit != Unit::Sample)?;
            let track = records.track_of(node).unwrap_or(Id::SONG);
            let plays = performed.tracks.get(&track).copied().unwrap_or_default();
            let playing = clips.entry(track);
            let mut work = Work {
                kept: self,
                records,
                recordings: &recordings,
                performed,
                spans: playing.or_insert_with(|| spans(records, track, plays)),
            };
            let curves = work.curves(node, is).ok()?;
            let set = work.set_one(node, records.get(node)?, setting, &curves);
            match set.ok()? {
                Some(set) => engine::value_before(setting, &set, at, running),
                None => Some(setting.start),
            }
        };
        settings.into_iter().map(value).collect()
    }
}

/// Which of the plan's tracks this one is, in a plan of these records.
pub fn place_in_plan(records: &Records, track: Id) -> Option<usize> {
    let mut tracks = records.of(Kind::Track);
    // The song itself comes before them.
    tracks.position(|(id, _)| id == track).map(|at| at + 1)
}

/// What a setting is set to just before a moment, in its own unit and by the same sum as the sound: `at` in the song, where
/// the running clock says `running`. Cables come on top of that. Nothing if there's no such setting, or it's a recording.
pub fn value_before(
    records: &Records,
    performed: &Performed,
    setting: (Id, &str),
    moment: (Ticks, Ticks),
) -> Option<f32> {
    let mut new = Translator::default();
    let all = new.values_before(records, performed, [setting], moment);
    all.into_iter().next()?
}

/// One track being translated.
struct Work<'a> {
    kept: &'a mut Translator,
    records: &'a Records,
    recordings: &'a Recordings,
    performed: &'a Performed,
    /// The clips it plays.
    spans: &'a [Span],
}

impl Work<'_> {
    /// The notes of its clips, with what a player gives in the place of one time round, or of all of them for a while.
    fn plays(&mut self, track: Id) -> Result<Vec<engine::Pattern>, String> {
        let given = self.performed.players.get(&track);
        let given = given.map_or(&[][..], |player| &player.given[..]);
        let counts = match self.performed.tracks.get(&track) {
            None | Some(Plays::Timeline) => Some(Clock::Song),
            Some(Plays::Clip { .. }) => Some(Clock::Running),
            Some(Plays::Nothing) => None,
        };
        let whole: Vec<&Given> = given.iter().filter(|given| given.clip.is_none()).collect();
        let patterns = |span: &Span| {
            let notes = match self.kept.notes.get(&span.clip) {
                Some(notes) => notes.clone(),
                None => {
                    let made = notes(self.records, span.clip).ok_or_else(|| wrong(span.clip))?;
                    self.kept.notes.insert(span.clip, made.clone());
                    made
                }
            };
            let its = given.iter().find(|given| given.clip == Some(span.clip));
            Ok(match its {
                Some(given) => span.with(given, notes),
                None => span.without(&whole, notes),
            })
        };
        let all: Result<Vec<_>, String> = self.spans.iter().map(patterns).collect();
        let mut all: Vec<engine::Pattern> = all?.into_iter().flatten().collect();
        // The engine takes them in order only.
        let Some(counts) = counts else {
            return Ok(all);
        };
        for given in whole {
            let its = engine::Pattern {
                counts,
                from: given.begins,
                to: Some(Ticks(given.from.0 + given.long.0)),
                round: given.long,
                into: Ticks(given.begins.0 - given.from.0),
                notes: given.notes.clone(),
            };
            all.insert(all.partition_point(|one| one.from < its.from), its);
        }
        Ok(all)
    }

    /// The nodes in a track, in the song or in a Notes box.
    fn nodes(&mut self, holder: Id) -> Result<Vec<Node>, String> {
        let records = self.records;
        let nodes = records.naming_of(holder, Kind::Node);
        nodes.map(|id| self.node(id)).collect()
    }

    fn node(&mut self, id: Id) -> Result<Node, String> {
        let is = definition(self.records, id)?;
        let record = self.records.get(id).ok_or_else(|| wrong(id))?;
        Ok(Node {
            on: song::is_on(self.records, id),
            set: self.set(id, record, is)?,
            list: self.list(id, is)?,
            holds: self.nodes(id)?,
            ..Node::new(node_id(id), is)
        })
    }

    /// What sets each setting that isn't just where it starts.
    fn set(
        &mut self,
        id: Id,
        record: &Record,
        is: &'static Def,
    ) -> Result<Vec<(&'static str, Set)>, String> {
        let curves = self.curves(id, is)?;
        let mut all = vec![];
        for setting in is.settings {
            let set = self.set_one(id, record, setting, &curves)?;
            all.extend(set.map(|set| (setting.id, set)));
        }
        Ok(all)
    }

    /// Whatever was taken from the song goes over the clips' curves, the arrangement's and what's stored.
    fn set_one(
        &mut self,
        id: Id,
        record: &Record,
        setting: &'static Setting,
        curves: &[Along],
    ) -> Result<Option<Set>, String> {
        let stored = record.get(&format!("set.{}", setting.id));
        if setting.unit == Unit::Sample {
            return Ok(stored.map(|value| Set::Sample(self.sample(value))));
        }
        if let Some(set) = self.performed.set(id, setting) {
            return Ok(Some(set));
        }
        let value = stored.map(|value| number(setting, value).ok_or_else(|| wrong(id)));
        let value = value.transpose()?;
        let along = curves.iter().filter(|curve| curve.of.id == setting.id);
        let curve = set_along(along, value.unwrap_or(setting.start));
        let end = self.records.set_end();
        let curve = curve.map(|curve| match end {
            Some(end) => stays_after(setting, curve, end),
            None => curve,
        });
        let own = curve.map(Set::Curve).or(value.map(Set::Still));
        Ok(self.performed.in_first_loops(id, setting, own))
    }

    /// The curves that move this node's settings now: the arrangement's, and those of the clips its track plays.
    fn curves(&mut self, node: Id, is: &'static Def) -> Result<Vec<Along>, String> {
        let mut all = vec![];
        for id in self.records.naming_of(node, Kind::Curve) {
            let wrong = || wrong(id);
            let record = self.records.get(id).ok_or_else(wrong)?;
            let span = match record.owner() {
                None => None,
                Some(clip) => match self.spans.iter().find(|span| span.clip == clip) {
                    None => continue, // its clip isn't playing
                    span => span.copied(),
                },
            };
            let setting = record.get("setting").and_then(Value::text);
            let of = setting.and_then(|setting| is.setting(setting));
            let of = of.ok_or_else(wrong)?;
            let points = match self.kept.points.get(&id) {
                Some(points) => points.clone(),
                None => {
                    let made = points(self.records, id, of).ok_or_else(wrong)?;
                    self.kept.points.insert(id, made.clone());
                    made
                }
            };
            // One with no points is no curve.
            if !points.is_empty() {
                all.push(Along { of, span, points });
            }
        }
        Ok(all)
    }

    /// The entries of a node's list, in order.
    fn list(&mut self, node: Id, is: &'static Def) -> Result<Vec<Entry>, String> {
        let Some(list) = &is.list else {
            return Ok(vec![]);
        };
        let records = self.records;
        let mut entries = vec![];
        for id in records.naming_of(node, Kind::Entry) {
            let record = records.get(id).ok_or_else(|| wrong(id))?;
            let order = record.get("order").and_then(Value::number);
            entries.push((order.unwrap_or(0.0), id, record));
        }
        entries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut value = |id: Id, record: &Record, setting: &Setting| {
            let stored = record.get(&format!("set.{}", setting.id));
            Ok(match setting.unit {
                Unit::Sample => EntryValue::Sample(stored.and_then(|value| self.sample(value))),
                Unit::Text => {
                    let text = stored.and_then(Value::text);
                    EntryValue::Text(text.unwrap_or_default().to_string())
                }
                _ => EntryValue::Number(match stored {
                    Some(value) => number(setting, value).ok_or_else(|| wrong(id))?,
                    None => setting.start,
                }),
            })
        };
        let entry = |(_, id, record): (f64, Id, &Record)| {
            let values = list.each.iter().map(|setting| value(id, record, setting));
            Ok(Entry {
                // Two in one song would have to be made four billion ids apart to be the same.
                id: id.number() as u32,
                values: values.collect::<Result<_, String>>()?,
            })
        };
        entries.into_iter().map(entry).collect()
    }

    fn sample(&mut self, value: &Value) -> Option<Arc<kit::Audio>> {
        let id = value.id()?;
        self.kept.made.get(self.records, self.recordings, id)
    }
}

/// A curve that's in use, and where its clip plays if it's a clip's.
struct Along {
    of: &'static Setting,
    span: Option<Span>,
    points: Arc<[Point]>,
}

/// A clip's own curve is heard while it plays, then the arrangement's, then what's stored.
fn set_along<'a>(curves: impl Iterator<Item = &'a Along>, stored: f32) -> Option<Curve> {
    let (mut arrangement, mut patterns) = (None, vec![]);
    for curve in curves {
        let points = curve.points.clone();
        match curve.span {
            None => arrangement = Some(points),
            Some(span) => patterns.push(CurvePattern {
                counts: span.counts,
                from: span.from,
                to: span.to,
                round: span.round,
                into: span.into,
                points,
            }),
        }
    }
    if arrangement.is_none() && patterns.is_empty() {
        return None;
    }
    patterns.sort_by_key(|pattern| pattern.from);
    let still = || {
        Arc::from([Point {
            at: Ticks(0),
            value: stored,
            then: Then::Hold,
        }])
    };
    Some(Curve {
        points: arrangement.unwrap_or_else(still),
        patterns,
    })
}

/// The arrangement's automation up to an end that's set for the song, and from there on the value it has come to. The clips' own
/// ends with them. A launched clip's goes on: it goes by the running clock, and as long as it plays the arrangement's isn't heard.
fn stays_after(of: &Setting, mut curve: Curve, end: Ticks) -> Curve {
    let goes_on = curve.points.last().is_some_and(|last| last.at >= end);
    let is_launched = (curve.patterns.iter()).any(|one| one.counts == Clock::Running);
    if !goes_on || is_launched {
        return curve;
    }
    let arrangement = Set::Curve(Curve {
        points: curve.points.clone(),
        patterns: vec![],
    });
    // It goes over the points and leaves them as they are, so up to the end not one sample is different.
    if let Some(value) = engine::value_before(of, &arrangement, end, end) {
        curve.patterns.push(CurvePattern {
            counts: Clock::Song,
            from: end,
            to: None,
            round: NEVER_AGAIN,
            into: Ticks(0),
            points: Arc::from([Point {
                at: Ticks(0),
                value,
                then: Then::Hold,
            }]),
        });
    }
    curve
}

/// The tracks that something leaves from before their mute.
pub(crate) fn left_from_raw(records: &Records) -> HashSet<Id> {
    let cables = records.of(Kind::Cable).map(|(_, cable)| cable);
    let raw = cables.filter(|cable| cable.get("tap").and_then(Value::text) == Some("raw"));
    raw.filter_map(|cable| cable.get("from")?.id()).collect()
}

/// The engine's node that a cable's sound comes from. What's played and what's in a stem both go by this, so the two can't
/// differ.
pub fn comes_from(records: &Records, cable: Id) -> Result<NodeId, String> {
    let record = records.get(cable).ok_or_else(|| wrong(cable))?;
    let from = record.get("from").and_then(Value::id);
    let from = from.ok_or_else(|| wrong(cable))?;
    if from.kind() != Kind::Track {
        return Ok(node_id(from));
    }
    Ok(match record.get("tap").and_then(Value::text) {
        Some("raw") => beside_mute(from),
        Some("before") => node_id(own(records, from, Part::Mute)?),
        _ => node_id(own(records, from, Part::Out)?),
    })
}

/// One cable of the song in the engine's words, and once more beside a mute that something leaves from the front of.
fn cables(
    records: &Records,
    raw: &HashSet<Id>,
    id: Id,
    cable: &Record,
) -> Result<impl Iterator<Item = Cable> + use<>, String> {
    let wrong = || wrong(id);
    let end = |field| cable.get(field).and_then(Value::id).ok_or_else(wrong);
    let to = end("to")?;
    let from = comes_from(records, id)?;
    let (to, into) = if to.kind() == Kind::Track {
        (own(records, to, Part::In)?, Goes::Sound)
    } else {
        let name = cable.get("into").and_then(Value::text).ok_or_else(wrong)?;
        (to, goes(records, to, name, cable).ok_or_else(wrong)?)
    };
    let track = copied_to(records, raw, to).filter(|_| into == Goes::Sound);
    let copied = track.map(|track| Cable {
        id: copy_id(id),
        from,
        to: beside_mute(track),
        into,
    });
    let cable = Cable {
        id: cable_id(id),
        from,
        to: node_id(to),
        into,
    };
    Ok([Some(cable), copied].into_iter().flatten())
}

/// The track whose mute this is, if something leaves that track from before it. Each cable with sound into it then has a copy.
pub(crate) fn copied_to(records: &Records, raw: &HashSet<Id>, to: Id) -> Option<Id> {
    let track = records.get(to).and_then(Record::owner)?;
    let is_mute = records.own_node(track, Part::Mute) == Some(to);
    (is_mute && raw.contains(&track)).then_some(track)
}

fn goes(records: &Records, to: Id, name: &str, cable: &Record) -> Option<Goes> {
    let is = definition(records, to).ok()?;
    if let Some(setting) = is.setting(name) {
        let amount = cable.get("amount")?.number()?;
        return Some(Goes::Setting(setting.id, amount as f32));
    }
    match name {
        TRIGGER => Some(Goes::Trigger),
        SOUND | VOICES_LEAVE => Some(Goes::Sound),
        _ => None,
    }
}

fn time_map(records: &Records) -> Result<TimeMap, String> {
    let signature = |(id, record): (Id, &Record)| {
        let whole = |field| u32::try_from(record.get(field)?.whole()?).ok();
        let change = || {
            Some(SignatureChange {
                at: at(record, "at")?,
                top: whole("top")?,
                bottom: whole("bottom")?,
            })
        };
        change().ok_or_else(|| wrong(id))
    };
    let tempo = |(id, record): (Id, &Record)| {
        let change = || {
            Some(TempoChange {
                at: at(record, "at")?,
                bpm: record.get("bpm")?.number()?,
                glides: record.get("then")?.text()? == "line",
            })
        };
        change().ok_or_else(|| wrong(id))
    };
    let signatures = records.of(Kind::Signature).map(signature);
    let tempos = records.of(Kind::Tempo).map(tempo);
    let signatures: Vec<_> = signatures.collect::<Result<_, String>>()?;
    let tempos: Vec<_> = tempos.collect::<Result<_, String>>()?;
    TimeMap::new(&signatures, &tempos).map_err(|wrong| wrong.to_string())
}

/// What a node says about itself.
pub(crate) fn definition(records: &Records, node: Id) -> Result<&'static Def, String> {
    let is = records
        .get(node)
        .and_then(|record| record.get("is")?.text());
    is.and_then(find).ok_or_else(|| wrong(node))
}

pub(crate) fn own(records: &Records, track: Id, part: Part) -> Result<Id, String> {
    let own = records.own_node(track, part);
    own.ok_or_else(|| format!("{track} has none of the nodes that every track has"))
}

/// Only for records that weren't made with the kit's own list of nodes.
fn wrong(id: Id) -> String {
    format!(
        "{id} can't be put in a plan. Was this song made with the nodes that translator::nodes() gives?"
    )
}
