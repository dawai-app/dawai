//! Recording: what a person sets a knob to while the song plays becomes points in a line. "Performing" in plan/core.md has the rules.
//!
//! What a hand did, and when, is in the record of what settings were set to already. So what's kept here is which knob goes into
//! which line, and where it was taken. **From on to off is one group,** and nothing else of it is in the song.
//!
//! - `lines` is which line moves a setting where the song is, and when playing comes to a place of it.
//! - `write` makes points of what a hand did.
//!
//! **Once it's let go, a knob waits:** its line is on again, but the hand holds the setting until playing comes to a place where the
//! knob was taken, or the song jumps or starts. That's in no list of what's waiting, and only the places are kept. When it is, is
//! worked out from them each time that's asked, so another loop or a jump needs nothing cancelled.
use crate::keep::{as_kept, can_be};
use crate::log::{Moves, What};
use crate::moved_bars::{moved, still_there};
use crate::taken::{Line as Taken, Taker, curves_of, setting};
use crate::{Ask, Asked, Refused, Stage};
use song::{By, Ends, Id, MovedBars, ReplaceStretch, Step, Value, Who};
use std::collections::BTreeMap;
use time::Ticks;

mod lines;
mod write;
use write::Piece;

/// A node and which of its settings.
type Which = (Id, String);

/// What's recorded goes into the song at least this often, in seconds of playing, so that little is lost if dawai stops.
const EVERY: f64 = 60.0;

/// One recording at a time, beside the song. And the knobs of earlier ones that still wait.
#[derive(Clone, Debug, Default)]
pub(crate) struct Recorder {
    on: Option<On>,
    /// How many recordings there have been.
    count: u64,
    knobs: BTreeMap<Which, Knob>,
    /// What was written and isn't in the song yet, the oldest first.
    over: Vec<Piece>,
    /// How the song went when this was last looked at.
    course: Option<Moves>,
    /// Everything is known up to this running tick.
    pub seen: Ticks,
}

#[derive(Clone, Debug)]
struct On {
    who: Who,
    group: String,
    /// The group's first change, once there's one.
    first: Option<u64>,
    wrote: Vec<Recorded>,
}

/// A knob that was taken while recording.
#[derive(Clone, Debug, Default)]
struct Knob {
    /// Which recording that was in.
    of: u64,
    places: Vec<Place>,
    /// While it's written.
    open: Option<Piece>,
    /// The hand that's on it is recorded, or was until the writing ended.
    is_turned: bool,
    /// The running tick on which that hand took it.
    took: Ticks,
    /// Something of this turn is in the song.
    is_written: bool,
    /// The first change of its group.
    edit: Option<u64>,
    /// What the hand's line ends with since it let go. If it ends with something else, somebody has taken the setting since.
    waits: Option<(Option<u64>, Value)>,
}

/// Where a knob was taken.
#[derive(Clone, Debug)]
struct Place {
    /// Whose line it is. Nothing for the arrangement's.
    clip: Option<Id>,
    /// Where in that line. In a clip it's the clip's own time.
    at: Ticks,
    /// The running tick.
    taken: Ticks,
}

/// What's recorded now, for windows and agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    pub who: Who,
    pub writing: Vec<Writing>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writing {
    pub node: Id,
    pub setting: String,
    /// The clip whose line it's written into. Nothing for the arrangement's.
    pub clip: Option<Id>,
    /// Where in that line the knob was taken. In a clip it's the clip's own time.
    pub from: Ticks,
    pub is_held: bool,
}

/// What a recording wrote into one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub node: Id,
    pub setting: String,
    pub clip: Option<Id>,
    /// Where in that line: from and until, in order. In a clip it's the clip's own time.
    pub stretches: Vec<(Ticks, Ticks)>,
    /// The line is new.
    pub is_first: bool,
}

/// A setting whose line is on again, and that stays where it is until playing comes to where its knob was taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComesBack {
    pub node: Id,
    pub setting: String,
    /// The clip whose line that is. Nothing for the arrangement's.
    pub clip: Option<Id>,
    /// When. Nothing if that takes a jump or Play, as things are now.
    pub at: Option<crate::Place>,
}

/// What came of a hand that let go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LetGo {
    /// The edit that wrote what was recorded, of all that were let go together.
    pub asked: Option<Asked>,
    /// The settings that stay by what was recorded. For any other, letting go is to be an edit like any other.
    pub held: Vec<(Id, String)>,
}

/// What came of turning recording off.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordingOver {
    /// The edit that wrote what was left, if anything was.
    pub asked: Option<Asked>,
    /// A change of the recording's group: undoing it takes back all that was recorded. Nothing if the song is as it was.
    pub number: Option<u64>,
    /// Empty if there's no number.
    pub recorded: Vec<Recorded>,
}

impl Knob {
    /// Ends the piece that's being written.
    fn closes(&mut self, until: Ticks, over: &mut Vec<Piece>) {
        if let Some(piece) = self.open.take().filter(|piece| piece.from < until) {
            over.push(Piece { until, ..piece });
        }
    }

    fn is_taken_at(&mut self, clip: Option<Id>, at: Ticks, taken: Ticks) {
        // Of the same place the newest counts, or it would come round on the tick where it was taken again.
        self.places.retain(|one| (one.clip, one.at) != (clip, at));
        self.places.push(Place { clip, at, taken });
    }
}

/// Puts a stretch among others, in order, and joins those that touch.
fn adds(all: &mut Vec<(Ticks, Ticks)>, new: (Ticks, Ticks)) {
    all.push(new);
    all.sort_unstable();
    let mut joined: Vec<(Ticks, Ticks)> = Vec::with_capacity(all.len());
    for (from, until) in all.drain(..) {
        match joined.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(until),
            _ => joined.push((from, until)),
        }
    }
    *all = joined;
}

/// Windows and people.
impl Stage {
    /// Turns recording on. What a person sets a knob to from here on is recorded while the song plays. Says whether it was off.
    pub fn starts_recording(&mut self, who: &Who) -> bool {
        if self.recorder.on.is_some() {
            return false;
        }
        let course = self.moves();
        self.recorder.count += 1;
        self.recorder.course = Some(course);
        self.recorder.on = Some(On {
            who: who.clone(),
            // No group of an earlier time that the song was open can have this name.
            group: format!("recording {}", self.song.next_number()),
            first: None,
            wrote: vec![],
        });
        true
    }

    /// Turns recording off, and puts what's left into the song. Nothing jumps: a knob that was let go stays where it is until its line
    /// comes to it. One that's still held does so once it's let go. If the edit is refused, it's off all the same.
    pub fn stops_recording(&mut self, by: &By) -> Result<RecordingOver, Refused> {
        self.writes_so_far();
        let asked = self.writes(by);
        let on = self.recorder.on.take();
        let count = self.recorder.count;
        self.recorder.over.clear();
        self.recorder.knobs.retain(|_, knob| {
            knob.open = None;
            let is_held = knob.is_turned && knob.is_written && knob.of == count;
            knob.waits.is_some() || is_held
        });
        let asked = asked?;
        // Without a first change its lines had just these values already.
        let wrote = on.and_then(|on| Some((on.first?, on.wrote)));
        let (first, recorded) = wrote.unzip();
        // The newest one if there is one, so that a window has the answer inside it.
        let number = asked.as_ref().map(|asked| asked.number).or(first);
        Ok(RecordingOver {
            asked,
            number,
            recorded: recorded.unwrap_or_default(),
        })
    }

    /// Whether it's on, whose it is, and what's being written. It goes off by itself when what it wrote is undone.
    pub fn recording(&self) -> Option<Recording> {
        let on = self.recorder.on.as_ref()?;
        let writing = self.recorder.knobs.iter().filter_map(|(which, knob)| {
            let open = knob.open.as_ref()?;
            let clip = open.line.owner();
            let place = knob.places.iter().rfind(|place| place.clip == clip);
            Some(Writing {
                node: which.0,
                setting: which.1.clone(),
                clip,
                from: place.map_or(Ticks(0), |place| place.at),
                is_held: self.hand_on(which.0, &which.1).is_some(),
            })
        });
        Some(Recording {
            who: on.who.clone(),
            writing: writing.collect(),
        })
    }

    /// The settings whose line is on again, and that wait for it. Nobody may say of these that their automation is off.
    pub fn coming_back(&self) -> Vec<ComesBack> {
        let waits = self.recorder.knobs.iter();
        let waits = waits.filter(|(which, knob)| self.waits_for_its_line(which, knob));
        let now = self.now().running;
        let all = waits.map(|(which, knob)| {
            let places = knob.places.iter();
            let each = places.filter_map(|one| Some((self.comes_to(which, one, now)?, one.clip)));
            let next = each.min_by_key(|(at, _)| *at);
            let here = || self.line_now(which).and_then(|line| line.owner());
            ComesBack {
                node: which.0,
                setting: which.1.clone(),
                clip: next.map_or_else(here, |(_, clip)| clip),
                at: next.map(|(at, _)| self.will_be_at(at)),
            }
        });
        all.collect()
    }

    /// Whether [`Stage::writes_recording`] has something to do: a stretch is over, or it's been a minute.
    pub fn has_recorded(&self) -> bool {
        !self.recorder.over.is_empty() || self.is_long_enough()
    }

    /// Something has been written for a minute, and none of that is in the song yet.
    fn is_long_enough(&self) -> bool {
        let long = (EVERY * self.clock.rate()) as i64;
        let open = self.recorder.knobs.values();
        let mut open = open.filter_map(|knob| knob.open.as_ref());
        open.any(|one| self.played() - one.sample >= long)
    }

    /// Puts the stretches that are over into the song, as one edit in the recording's group. What still goes on is left out until it's
    /// been a minute, because a drag can still be given up.
    pub fn writes_recording(&mut self, by: &By) -> Result<Option<Asked>, Refused> {
        if self.is_long_enough() {
            self.writes_so_far();
        }
        self.writes(by)
    }

    /// Whether what the hand on this does is recorded, so that letting go is for [`Stage::lets_go_recording`].
    pub fn records_the_hand_on(&self, node: Id, id: &str) -> bool {
        let knob = self.recorder.knobs.get(&(node, id.to_string()));
        self.hand_on(node, id).is_some() && knob.is_some_and(|knob| knob.is_turned)
    }

    /// The hand is off these knobs. What was recorded of them goes into the song now, as one edit, and each setting stays where it is
    /// until its line comes to it. What's stored doesn't change. If the edit is refused, the hand is still on.
    pub fn lets_go_recording(&mut self, all: &[(Id, String)], by: &By) -> Result<LetGo, Refused> {
        let mut held = all.to_vec();
        held.retain(|(node, id)| self.records_the_hand_on(*node, id));
        if held.is_empty() {
            return Ok(LetGo::default());
        }
        for which in &held {
            self.is_over_here(which);
        }
        let asked = self.writes(by)?;
        held.retain(|which| self.holds_for_its_line(which, &by.who));
        Ok(LetGo { asked, held })
    }

    /// A person's edit that only sets settings, such as a typed value, an arrow key or a switch, is a turn that's let go at once. Nothing
    /// if it isn't one, nothing is recorded now, or it can't be written: then it's an edit like any other. As with [`Stage::edit`],
    /// there's no number if the line has just these values already.
    pub fn records_an_edit(&mut self, steps: &[Step], by: &By) -> Option<Option<Asked>> {
        if self.recorder.on.is_none() || !self.is_playing() || steps.is_empty() {
            return None;
        }
        let song = self.song.records();
        let read = |step: &Step| {
            let Step::Set {
                id,
                field,
                to: Some(to),
            } = step
            else {
                return None;
            };
            let which = (*id, field.strip_prefix("set.")?.to_string());
            let of = setting(song, which.0, &which.1)?;
            let to = as_kept(of, to);
            let can = of.can_be_automated() && can_be(of, &to);
            let is_heard = self.is_in_the_songs_unit(which.0, &which.1);
            let line = self.line_now(&which);
            let has_line = line.is_some_and(|line| self.can_have_a_line(which.0, line.owner()));
            (can && is_heard && has_line).then_some((which, to))
        };
        let all: Vec<(Which, Value)> = steps.iter().map(read).collect::<Option<_>>()?;
        for (which, to) in &all {
            self.turns(which.0, &which.1, to.clone(), &by.who);
            self.is_over_here(which);
        }
        let went = self.writes(by);
        let mut is_held = went.is_ok();
        for (which, _) in &all {
            if !self.holds_for_its_line(which, &by.who) {
                self.holds(which.0, &which.1);
                is_held = false;
            }
        }
        went.ok().filter(|asked| is_held || asked.is_some())
    }
}

/// What the rest of the stage tells it.
impl Stage {
    /// A hand has just turned this. `was_on` if the same hand was on it already.
    pub(crate) fn is_recorded_from_here(&mut self, which: &Which, was_on: bool) {
        if !self.is_playing() {
            // That's no recorded turn any more: what it does now would be lost otherwise.
            if let Some(knob) = self.recorder.knobs.get_mut(which) {
                knob.is_turned = false;
            }
            return;
        }
        let known = self.recorder.knobs.get(which);
        if was_on && known.is_some_and(|knob| knob.open.is_some()) {
            return;
        }
        if self.recorder.on.is_none() {
            // One that was recorded and is still held stays so. For any other this is a new turn, after the recording.
            if let Some(knob) = self.recorder.knobs.get_mut(which) {
                knob.is_turned &= was_on;
            }
            return;
        }
        self.is_taken_down(which);
    }

    /// From here on what a hand does to this is written, as if it had just been taken here.
    fn is_taken_down(&mut self, which: &Which) {
        let now = self.now();
        let open = self.line_now(which).map(|line| self.piece(which, line));
        let Recorder {
            knobs, over, count, ..
        } = &mut self.recorder;
        let knob = knobs.entry(which.clone()).or_default();
        knob.closes(now.running, over);
        if knob.of != *count {
            // Places of an earlier recording are over.
            *knob = Knob {
                of: *count,
                waits: knob.waits.take(),
                ..Knob::default()
            };
        }
        if !knob.is_turned {
            (knob.is_turned, knob.is_written, knob.took) = (open.is_some(), false, now.running);
        }
        if let Some(piece) = &open {
            let at = piece.line.at(now.song, now.running);
            knob.is_taken_at(piece.line.owner(), at, now.running);
        }
        knob.open = open;
    }

    /// The hand is off and it's as if it had never been there, but for what's in the song already.
    pub(crate) fn recording_gives_up(&mut self, which: &Which) {
        let Some(knob) = self.recorder.knobs.get_mut(which) else {
            return;
        };
        if !knob.is_turned {
            return;
        }
        let took = knob.took;
        (knob.is_turned, knob.open) = (false, None);
        knob.places.retain(|place| place.taken < took);
        let is_its = |piece: &Piece| piece.which == *which && piece.from >= took;
        self.recorder.over.retain(|piece| !is_its(piece));
        self.goes_on_after_letting_go(which);
    }

    /// Goes by what's there now: whether something else has a setting, whether playing has come to a place of it, and which line it's
    /// written into. It comes after everything that can change one of these, and right on each moment that
    /// [`Stage::next_of_the_recording`] says. `bars` are those that have just moved in what sounds. Gives the settings that went back to
    /// their lines.
    pub(crate) fn recording_goes_on(&mut self, bars: &[MovedBars]) -> Vec<Which> {
        let first = self.recorder.on.as_ref().and_then(|on| on.first);
        if first.is_some_and(|first| self.song.undone_by(first).is_some()) {
            // What it wrote is undone, so nothing more is to be written over that.
            self.recorder.on = None;
            self.recorder.over.clear();
            for knob in self.recorder.knobs.values_mut() {
                (knob.open, knob.is_turned) = (None, false);
            }
        }
        if self.recorder.on.is_none() && self.recorder.knobs.is_empty() {
            return vec![];
        }
        let (now, course) = (self.now(), self.moves());
        let was = self.recorder.course.replace(course).unwrap_or(course);
        self.recorder.seen = now.running;
        // Where the song would be if it had only played on. Where it goes back that can be both ends.
        let along = |at: Ticks| bars.iter().fold(at, moved);
        let mut would_be = [was.at(now.running), was.comes_to(now.running.0)].into_iter();
        // What was played ahead and nobody heard is taken off, and then it goes on from there.
        let went_back = now.running < was.running;
        let is_same_music = went_back || would_be.any(|at| along(at) == now.song);
        let goes_on = was.is_playing && course.is_playing && is_same_music;
        let begins = course.is_playing && !goes_on;
        let is_recording = self.recorder.on.is_some();
        for knob in self.recorder.knobs.values_mut() {
            for place in knob.places.iter_mut().filter(|place| place.clip.is_none()) {
                let there = bars.iter().try_fold(place.at, still_there);
                place.at = there.unwrap_or(Ticks(-1));
            }
            knob.places.retain(|place| place.at >= Ticks(0));
        }
        if is_recording && begins && !was.is_playing {
            let held = self.taken.0.iter();
            let held = held.filter(|(_, line)| matches!(line.by, Taker::Hand { on: Some(_), .. }));
            for which in held.map(|(which, _)| which.clone()).collect::<Vec<_>>() {
                self.is_taken_down(&which);
            }
        }
        let mut went = vec![];
        for which in self.recorder.knobs.keys().cloned().collect::<Vec<_>>() {
            let Some(mut knob) = self.recorder.knobs.remove(&which) else {
                continue;
            };
            let is_on = self.hand_on(which.0, &which.1).is_some();
            let is_left = self.is_left_as_recorded(&which, &knob);
            let waits = self.waits_for_its_line(&which, &knob);
            let comes = waits && course.is_playing && {
                let at = self.changes_over(&which, &knob, now.running);
                begins || at.is_some_and(|at| at <= now.running)
            };
            if comes {
                self.taken.0.remove(&which);
                went.push(which.clone());
            }
            if comes || !is_on && !is_left {
                // Its line has it, or something else took it. The places are kept for when it's taken again.
                knob.closes(now.running, &mut self.recorder.over);
                (knob.waits, knob.is_turned) = (None, false);
                if is_recording && knob.of == self.recorder.count {
                    self.recorder.knobs.insert(which, knob);
                }
                continue;
            }
            let can_go_on = is_recording && course.is_playing;
            let can_go_on = can_go_on && (is_on || waits && !knob.places.is_empty());
            let line = can_go_on.then(|| self.line_now(&which)).flatten();
            if let Some(open) = knob.open.clone() {
                let is_same_course = goes_on && was.round == course.round && bars.is_empty();
                if !(is_same_course && line == Some(open.line)) {
                    knob.closes(now.running, &mut self.recorder.over);
                    let new = line.filter(|_| is_on || goes_on);
                    let new = new.map(|line| self.piece(&which, line));
                    if let Some(new) = new {
                        let of = |piece: &Piece| piece.line.owner();
                        let at = new.line.at(now.song, now.running);
                        let before = open.line.at(was.at(now.running), now.running);
                        let is_along = of(&open) == of(&new)
                            && goes_on
                            && (new.line.clip.is_none() || at == before);
                        if is_on && !is_along {
                            knob.is_taken_at(of(&new), at, now.running);
                        }
                        knob.open = (is_on || is_along).then_some(new);
                    }
                }
            }
            self.recorder.knobs.insert(which, knob);
        }
        for piece in &mut self.recorder.over {
            piece.bars.extend(bars);
        }
        went
    }

    /// The next running tick on which a knob that was let go goes back to its line, or another line can begin to move one that's
    /// written. As things are now, and later than what was looked at last.
    pub(crate) fn next_of_the_recording(&self) -> Option<Ticks> {
        if !self.is_playing() || self.recorder.knobs.is_empty() {
            return None;
        }
        let from = self.now().running.max(Ticks(self.recorder.seen.0 + 1));
        let each = self.recorder.knobs.iter().flat_map(|(which, knob)| {
            let waits = self.waits_for_its_line(which, knob);
            let back = waits.then(|| self.changes_over(which, knob, from));
            let line = knob.open.is_some().then(|| self.next_line(which, from));
            [back.flatten(), line.flatten()]
        });
        each.flatten().min()
    }

    /// Bars that an edit has just moved in the song, though they may still wait to be heard.
    pub(crate) fn recorded_goes_along(&mut self, bars: &[MovedBars]) {
        let Some(on) = self.recorder.on.as_mut().filter(|_| !bars.is_empty()) else {
            return;
        };
        for one in on.wrote.iter_mut().filter(|one| one.clip.is_none()) {
            for bars in bars {
                let all = one.stretches.iter();
                // What comes right after a stretch isn't in it, so bars that go in there make it no longer.
                let until = |until: Ticks| {
                    let last = still_there(Ticks(until.0 - 1), bars);
                    last.map_or(moved(until, bars), |last| Ticks(last.0 + 1))
                };
                let all = all.map(|(from, to)| (moved(*from, bars), until(*to)));
                one.stretches = all.filter(|(from, until)| from < until).collect();
            }
        }
    }
}

/// Its own.
impl Stage {
    fn piece(&self, which: &Which, line: lines::Line) -> Piece {
        let now = self.now().running;
        Piece {
            which: which.clone(),
            line,
            moves: self.moves(),
            from: now,
            until: now,
            sample: self.played(),
            bars: vec![],
        }
    }

    fn line_of(&self, which: &Which, knob: &Knob) -> Option<&Taken> {
        let line = self.taken.0.get(which)?;
        let Taker::Hand {
            on: None, edits, ..
        } = &line.by
        else {
            return None;
        };
        (knob.waits.is_some() && edits.last() == knob.waits.as_ref()).then_some(line)
    }

    /// Nothing has taken the setting since the hand let go. It can be undone, and then a redo brings the hand back.
    fn is_left_as_recorded(&self, which: &Which, knob: &Knob) -> bool {
        self.line_of(which, knob).is_some()
    }

    fn waits_for_its_line(&self, which: &Which, knob: &Knob) -> bool {
        let edit = knob.waits.as_ref().and_then(|(edit, _)| *edit);
        self.is_left_as_recorded(which, knob) && self.counts(edit)
    }

    /// When a knob that was let go goes back to its line, from this running tick on.
    fn changes_over(&self, which: &Which, knob: &Knob, from: Ticks) -> Option<Ticks> {
        let places = knob.places.iter();
        places
            .filter_map(|place| self.comes_to(which, place, from))
            .min()
    }

    /// What's being written is over up to here, and goes on from here.
    fn writes_so_far(&mut self) {
        let (now, sample) = (self.now().running, self.played());
        let Recorder { knobs, over, .. } = &mut self.recorder;
        for knob in knobs.values_mut() {
            let on = knob.open.clone();
            knob.closes(now, over);
            knob.open = on.map(|piece| match piece.from < now {
                true => Piece {
                    from: now,
                    sample,
                    bars: vec![],
                    ..piece
                },
                false => piece,
            });
        }
    }

    /// A hand lets go of this one here. If it took it right here, that's one tick all the same.
    fn is_over_here(&mut self, which: &Which) {
        let now = self.now().running;
        let Recorder { knobs, over, .. } = &mut self.recorder;
        if let Some(knob) = knobs.get_mut(which)
            && let Some(from) = knob.open.as_ref().map(|piece| piece.from)
        {
            knob.closes(now.max(Ticks(from.0 + 1)), over);
        }
    }

    /// Puts what's over into the song.
    fn writes(&mut self, by: &By) -> Result<Option<Asked>, Refused> {
        let pieces = std::mem::take(&mut self.recorder.over);
        let Some(on) = &self.recorder.on else {
            return Ok(None);
        };
        let (who, group, first) = (on.who.clone(), on.group.clone(), on.first);
        let strokes = pieces.iter().flat_map(|piece| self.strokes(piece));
        let strokes: Vec<write::Stroke> = strokes.collect();
        if strokes.is_empty() {
            return Ok(None);
        }
        let song = self.song.records();
        let had = |one: &write::Stroke| {
            let mut curves = curves_of(song, one.which.0, &one.which.1);
            curves.any(|curve| {
                song.get(curve)
                    .is_some_and(|curve| curve.owner() == one.clip)
            })
        };
        let had: Vec<bool> = strokes.iter().map(had).collect();
        let (steps, done) = self.make_steps(|song| {
            let mut draft = song.draft();
            let each = strokes.iter().map(|one| {
                let change = ReplaceStretch {
                    of: one.of(),
                    from: one.from,
                    until: one.until,
                    points: one.points.clone(),
                    within: None,
                    ends: Ends::GoesOn { group: first },
                };
                draft.replace_stretch(change).is_ok()
            });
            let done: Vec<bool> = each.collect();
            (draft.done().0, done)
        });
        let by = By {
            who: who.clone(),
            ..by.clone()
        };
        let asked = match steps.is_empty() {
            true => None,
            false => self.edit(steps, Ask::person(by).in_group(&group))?,
        };
        let first = self.song.group(&who, &group);
        let Recorder { on, knobs, .. } = &mut self.recorder;
        let Some(on) = on else {
            return Ok(asked);
        };
        on.first = first;
        for ((one, had), _) in strokes.iter().zip(had).zip(done).filter(|(_, done)| *done) {
            if let Some(knob) = knobs.get_mut(&one.which) {
                (knob.is_written, knob.edit) = (true, first);
            }
            let (node, id) = &one.which;
            let is_it =
                |it: &&mut Recorded| (it.node, &it.setting, it.clip) == (*node, id, one.clip);
            let stretch = (one.from, one.until);
            match on.wrote.iter_mut().find(is_it) {
                Some(it) => adds(&mut it.stretches, stretch),
                None => on.wrote.push(Recorded {
                    node: *node,
                    setting: id.clone(),
                    clip: one.clip,
                    stretches: vec![stretch],
                    is_first: !had,
                }),
            }
        }
        Ok(asked)
    }

    /// The hand is off, and keeps the setting where it is until its line comes to it. Says whether it does: not if nothing of what it did
    /// is in the song.
    ///
    /// Its line is on again from here on, so players that run leave the setting alone, as when it's given back.
    fn holds_for_its_line(&mut self, which: &Which, by: &Who) -> bool {
        let edit = match self.recorder.knobs.get(which) {
            Some(knob) if knob.is_turned && knob.is_written => knob.edit,
            _ => return false,
        };
        let were = self.settings_were();
        self.step_begins();
        self.takes_the_hand_off(which.0, &which.1, edit, None);
        self.notes_the_setting(which);
        let line = self.taken.0.get(which);
        let waits = line.and_then(|line| match &line.by {
            Taker::Hand { edits, .. } => edits.last().cloned(),
            _ => None,
        });
        let (now, round) = (self.now(), self.moves().round);
        if let Some(knob) = self.recorder.knobs.get_mut(which) {
            (knob.waits, knob.is_turned) = (waits, false);
            // The song came into the bars that go round while it was held. If none of its places is in there, it would never come back to
            // its line, and what was just recorded would be written over the next time round. So where they begin counts.
            if let Some((from, to)) = round
                && (from..to).contains(&now.song)
                && !knob.places.is_empty()
                && knob
                    .places
                    .iter()
                    .all(|place| place.clip.is_none() && !(from..to).contains(&place.at))
            {
                knob.is_taken_at(None, from, now.running);
            }
        }
        let stopped = self.players_leave(std::slice::from_ref(which), by);
        self.settings_moved_by_hand(&were);
        if !stopped.is_empty() {
            self.notes(None, None, What::Itself);
        }
        self.goes_on_after_letting_go(which);
        true
    }

    /// It stays where it is, and that's written too.
    fn goes_on_after_letting_go(&mut self, which: &Which) {
        let is_on = self.recorder.on.is_some() && self.is_playing();
        let knob = self.recorder.knobs.get(which);
        let waits = knob.is_some_and(|knob| {
            knob.of == self.recorder.count
                && !knob.places.is_empty()
                && self.waits_for_its_line(which, knob)
        });
        let line = (is_on && waits).then(|| self.line_now(which)).flatten();
        let open = line.map(|line| self.piece(which, line));
        if let Some(knob) = self.recorder.knobs.get_mut(which) {
            knob.open = open;
        }
    }
}
