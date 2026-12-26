//! Writing the log, one step of the stage at a time. **What's different is found by comparing,** once a step is over, with how it was
//! when the last one was. So whatever changes what a track plays or where the song is can't be left out.
use super::{Did, Facts, Known, Log, Moves, Noted, Press, Pressed, Ran, Together, What};
use crate::stage::KEPT;
use crate::{OnTrack, Stage};
use song::{By, Fact, Id, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use time::Ticks;

/// How many entries stay besides edits, once they're older than that.
const MOST: usize = 10_000;
/// About how many bytes the facts may take that no edit has. The oldest go first.
const MOST_FACTS: usize = 64 << 20;
/// Old entries are looked for once in so many.
const TIDY: usize = 1_000;

/// About how many bytes this takes.
fn size(fact: &Fact) -> usize {
    let of = |value: &Value| 16 + size_of::<Value>() + value.text().map_or(0, str::len);
    let more: usize = match fact {
        Fact::Set { was, now, .. } => [was, now].into_iter().flatten().map(of).sum(),
        Fact::Made(_, record) | Fact::Gone(_, record) => {
            record.fields().map(|(_, value)| of(value)).sum()
        }
    };
    size_of::<Fact>() + more
}

/// Whether these are the same facts, in any order. If two are about the same thing they aren't, because then the order counts.
fn are_the_same<'a>(facts: &[Fact], mut made: impl Iterator<Item = &'a Fact>) -> bool {
    let about = |fact: &Fact| match fact {
        Fact::Set { id, field, .. } => (*id, Some(*field)),
        Fact::Made(id, _) | Fact::Gone(id, _) => (*id, None),
    };
    let mut left: HashMap<_, &Fact> = facts.iter().map(|fact| (about(fact), fact)).collect();
    left.len() == facts.len()
        && made.all(|fact| left.remove(&about(fact)) == Some(fact))
        && left.is_empty()
}

impl Stage {
    /// Someone presses a button. All that's done until [`Stage::press_is_over`] is one entry, whatever it takes. If something
    /// lands on the way, that has an entry of its own, after this one. A press during another is a part of that.
    pub fn is_pressed(&mut self, by: By, press: Press) {
        self.is_doing(Some(by), What::Press(press));
    }

    /// The same for what dawai does by itself in more than one go. Says whether it's to be ended with
    /// [`Stage::press_is_over`]: during a press it's a part of that.
    #[must_use]
    pub fn does_itself(&mut self) -> bool {
        self.is_doing(None, What::Itself)
    }

    fn is_doing(&mut self, by: Option<By>, what: What) -> bool {
        if self.log.pressed.is_some() {
            return false;
        }
        self.log.pressed = Some(Pressed {
            by,
            what,
            took_out: vec![],
            before: self.log.known.course,
            running: self.now().running,
            number: None,
        });
        true
    }

    /// If nothing is different by it, it's in no entry.
    pub fn press_is_over(&mut self) {
        self.notes_the_press(true);
        let Some(pressed) = self.log.pressed.take() else {
            return;
        };
        // It couldn't be done, and the song is back where it was. If the running clock went back too, the entry stays: what
        // landed after that place stays landed.
        let now = self.now().running;
        let is_back = now >= pressed.running && self.log.known.course.is_like(&pressed.before, now);
        let only_the_course = |noted: &Noted| {
            let mut did = noted.did.iter();
            noted.took_out.is_empty() && did.all(|did| matches!(did, Did::Course { .. }))
        };
        if let Some(last) = self.log.all.back()
            && Some(last.number) == pressed.number
            && is_back
            && only_the_course(last)
        {
            self.log.all.pop_back();
            self.log.known.course = pressed.before;
        }
    }

    /// What the press has done until now. More of it can come, and that's in the same entry if nothing else came between. If
    /// it has only taken cues out, that's kept for when it does more or is over, so it has one entry also if something lands
    /// first.
    fn notes_the_press(&mut self, is_over: bool) {
        let Some(mut pressed) = self.log.pressed.take() else {
            return;
        };
        if pressed.number.is_none() {
            let gone = self.cues_gone();
            pressed.took_out.extend(gone);
        }
        let newest = self.log.all.back().map(|noted| noted.number);
        if pressed.number.is_some() && pressed.number == newest {
            self.adds_to_the_last();
        } else if is_over || self.has_moved() {
            self.log.took_out = std::mem::take(&mut pressed.took_out);
            let number = self.notes(None, pressed.by.clone(), pressed.what.clone());
            pressed.number = number.or(pressed.number);
        }
        self.log.pressed = Some(pressed);
    }

    /// The cues that are gone since the last step, without having landed.
    fn cues_gone(&mut self) -> Vec<u64> {
        let queue = &self.queue;
        let gone = |number: &u64| !queue.contains_key(number);
        let known = &mut self.log.known.cues;
        let all: Vec<u64> = known.iter().copied().filter(gone).collect();
        known.retain(|number| !gone(number));
        all
    }

    /// Whether the song was started, stopped or moved since the last step, or the loop is another.
    fn has_moved(&self) -> bool {
        let (now, known) = (self.moves(), &self.log.known);
        now.running < known.running
            || !now.is_like(&known.course, now.running)
            || self.looping() != known.looping
    }

    pub(crate) fn moves(&self) -> Moves {
        let at = self.now();
        Moves {
            is_playing: self.is_playing(),
            running: at.running,
            song: at.song,
            round: self.course().goes_round(),
        }
    }

    /// A step begins that has an entry of its own.
    pub(crate) fn step_begins(&mut self) {
        self.players.is_stale = true;
        if !self.log.is_looking {
            self.notes_the_press(false);
        }
    }

    /// The song was started, stopped or moved, by whoever is pressing something now, or else by dawai itself.
    pub(crate) fn was_moved(&mut self) {
        self.players_were_moved();
        if self.log.pressed.is_none() {
            self.notes(None, None, What::Itself);
        }
    }

    /// Some edits and cues have just landed in this step.
    pub(crate) fn note_what_landed(&mut self, landed: Vec<(Vec<u64>, &[Fact])>, cues: &[u64]) {
        if self.log.is_looking {
            return;
        }
        for (edits, facts) in landed {
            let made = edits.iter().flat_map(|number| &self.change(*number).facts);
            let facts = match are_the_same(facts, made) {
                true => Facts::AsMade,
                false => Facts::Own(facts.to_vec()),
            };
            self.log.landed.0.push(Together { edits, facts });
        }
        self.log.landed.1.extend(cues);
    }

    /// A step is over. Gives the number of its entry. Without one of its own it takes the next, or has no entry if nothing is
    /// different.
    pub(crate) fn notes(&mut self, number: Option<u64>, by: Option<By>, what: What) -> Option<u64> {
        if self.log.is_looking {
            return None;
        }
        let (landed, cues) = std::mem::take(&mut self.log.landed);
        let (did, gone) = self.compares(number, &cues);
        let mut took_out = std::mem::take(&mut self.log.took_out);
        took_out.extend(gone);
        let is_nothing =
            landed.is_empty() && cues.is_empty() && did.is_empty() && took_out.is_empty();
        // An edit that waits is only in the song.
        if is_nothing && (number.is_none() || what == What::Edit) {
            return None;
        }
        let number = number.unwrap_or_else(|| self.song.new_number());
        let own = landed.iter().map(|one| match &one.facts {
            Facts::Own(facts) => facts.iter().map(size).sum(),
            _ => 0,
        });
        let own: usize = own.sum();
        if own > 0 {
            self.log.own.push_back((number, own));
            self.log.bytes += own;
        }
        self.log.put(Noted {
            number,
            by,
            at: self.now(),
            what,
            landed,
            cues,
            did,
            took_out,
        });
        self.log_lets_go();
        Some(number)
    }

    /// A press goes on, and nothing came between. How it was before the first part of it stays.
    fn adds_to_the_last(&mut self) {
        let (did, took_out) = self.compares(None, &[]);
        let at = self.now();
        if let Some(last) = self.log.all.back_mut() {
            last.at = at;
            last.took_out.extend(took_out);
            did.into_iter().for_each(|more| last.adds(more));
        }
    }

    /// What's different since the last step was over, and the cues that are gone without having landed. One that the stage made
    /// itself, to go back into the loop, gets its entry here.
    fn compares(&mut self, asked: Option<u64>, landed: &[u64]) -> (Vec<Did>, Vec<u64>) {
        let mut did = vec![];
        let at = self.now();
        let now = self.moves();
        let looping = self.looping();
        let ran = self.players_ran();
        let known: &mut Known = &mut self.log.known;
        // The clock going back counts too, also when the song goes back with it: what landed there stays landed.
        if at.running < known.running || !now.is_like(&known.course, at.running) {
            let was = std::mem::replace(&mut known.course, now);
            did.push(Did::Course { was, now });
        }
        known.running = at.running;
        if looping != known.looping {
            let was = std::mem::replace(&mut known.looping, looping.clone());
            did.push(Did::Loop { was, now: looping });
        }
        let away = self.on_tracks.away();
        let all: BTreeSet<Id> = known.tracks.keys().copied().chain(away).collect();
        for track in all {
            let now = self.on_tracks.of(track).clone();
            let was = match &now {
                OnTrack::Timeline => known.tracks.remove(&track),
                now => known.tracks.insert(track, now.clone()),
            };
            let was = was.unwrap_or_default();
            if was != now {
                did.push(Did::Track { track, was, now });
            }
        }
        let all: BTreeSet<Id> = known.players.keys().chain(ran.keys()).copied().collect();
        for player in all {
            let of = |all: &BTreeMap<Id, Ran>| all.get(&player).cloned().unwrap_or_default();
            let (was, now) = (of(&known.players), of(&ran));
            if was != now {
                did.push(Did::Player { player, was, now });
            }
        }
        known.players = ran;
        if self.soloed != known.soloed {
            let was = std::mem::replace(&mut known.soloed, self.soloed.clone());
            let now = self.soloed.clone();
            did.push(Did::Solo { was, now });
        }
        let cues = self.queue.iter().filter(|(_, item)| item.cue.is_some());
        let cues: BTreeSet<u64> = cues.map(|(number, _)| *number).collect();
        let gone = known.cues.difference(&cues).copied();
        let gone = gone.filter(|number| !landed.contains(number)).collect();
        let new = cues.difference(&known.cues).copied();
        let new: Vec<u64> = new.filter(|number| Some(*number) != asked).collect();
        known.cues = cues;
        for number in new {
            let cue = self.queue[&number].cue.as_ref().expect("it's a cue");
            let (title, acts) = (cue.title.clone(), cue.acts.clone());
            self.log.put(Noted {
                number,
                by: None,
                at,
                what: What::Cue { title, acts },
                landed: vec![],
                cues: vec![],
                did: vec![],
                took_out: vec![],
            });
        }
        self.notes_loops();
        self.notes_settings();
        (did, gone)
    }

    /// Lets go of what's older than ten minutes of playing, and of what takes too much room.
    fn log_lets_go(&mut self) {
        let played = self.played();
        let kept = (KEPT * self.clock.rate()) as i64;
        let is_old = |noted: &Noted| played - noted.at.sample > kept;
        let log = &mut self.log;
        while let Some((number, bytes)) = log.own.front().copied() {
            let found = log.all.binary_search_by_key(&number, |noted| noted.number);
            if log.bytes <= MOST_FACTS && !found.is_ok_and(|at| is_old(&log.all[at])) {
                break;
            }
            log.own.pop_front();
            log.bytes -= bytes;
            if let Ok(at) = found {
                log.loses_the_facts(at);
            }
        }
        log.since_tidied += 1;
        if log.since_tidied < TIDY {
            return;
        }
        log.since_tidied = 0;
        let others = log.all.iter().filter(|noted| noted.what != What::Edit);
        let mut over = others.count().saturating_sub(MOST);
        let (mut dropped, mut gone, mut from) = (log.dropped, log.gone, log.from);
        log.all.retain(|noted| {
            let is_edit = noted.what == What::Edit;
            let goes = is_old(noted) && (is_edit || over > 0);
            if goes {
                from = from.max(noted.at.running);
                gone = gone.max(noted.number);
            }
            if goes && !is_edit {
                over -= 1;
                dropped = noted.number;
            }
            !goes
        });
        (log.dropped, log.gone, log.from) = (dropped, gone, from);
    }

    /// Notes about once a second which running tick it is, to know how far back ten minutes are.
    pub(crate) fn log_plays_on(&mut self) {
        if self.log.is_looking {
            return;
        }
        let (now, rate) = (self.now(), self.clock.rate());
        let played = self.played();
        let marks = &mut self.log.marks;
        let last = marks.back().copied();
        if last.is_none_or(|(at, _): (i64, Ticks)| (played - at) as f64 >= rate) {
            // The first is where the log begins.
            let running = if last.is_none() {
                Ticks(0)
            } else {
                now.running
            };
            marks.push_back((played, running));
        }
        // One that's older than that stays, or it would reach back a little less far.
        while marks.len() > 1 && (played - marks[1].0) as f64 >= KEPT * rate {
            marks.pop_front();
        }
    }
}

impl Log {
    /// The numbers of one step are all newer than those before it, but don't always come in order.
    fn put(&mut self, noted: Noted) {
        let at = self.all.partition_point(|one| one.number < noted.number);
        self.all.insert(at, noted);
    }

    fn loses_the_facts(&mut self, at: usize) {
        let noted = &mut self.all[at];
        for one in &mut noted.landed {
            if matches!(one.facts, Facts::Own(_)) {
                one.facts = Facts::Gone;
            }
        }
        self.from = self.from.max(noted.at.running);
    }
}

impl Noted {
    fn adds(&mut self, more: Did) {
        for did in &mut self.did {
            match (did, &more) {
                (Did::Course { now, .. }, Did::Course { now: newer, .. }) => *now = *newer,
                (Did::Loop { now, .. }, Did::Loop { now: newer, .. }) => now.clone_from(newer),
                (Did::Solo { now, .. }, Did::Solo { now: newer, .. }) => now.clone_from(newer),
                (
                    Did::Track { track, now, .. },
                    Did::Track {
                        track: of,
                        now: newer,
                        ..
                    },
                ) if track == of => now.clone_from(newer),
                (
                    Did::Player { player, now, .. },
                    Did::Player {
                        player: of,
                        now: newer,
                        ..
                    },
                ) if player == of => now.clone_from(newer),
                _ => continue,
            }
            return;
        }
        self.did.push(more);
    }
}
