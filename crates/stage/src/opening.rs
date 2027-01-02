//! Opening a version: the whole song becomes another state of itself in one change, while it plays. What agents have waiting is
//! taken out first. Undoing it and bringing it back go by the same rule for what sounds. "When changes land" in plan/core.md has
//! the rules.
use crate::log::What;
use crate::stage::Item;
use crate::{Ask, Landed, Place, Refused, Stage, Told, Waiting};
use song::{By, Id, Kind, Records, Who};
use std::collections::{BTreeMap, BTreeSet};
use translator::{Held, held};

/// What opening a version did.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The change that did it.
    pub number: u64,
    /// What landed, in this order.
    pub landed: Vec<Landed>,
    /// If it waits: an agent's for its bar, and anybody's for a recording.
    pub waiting: Option<Waiting>,
    /// The edits of whoever opened it that still waited, and are out now. They're told here, and everybody else in the news.
    pub own: Vec<u64>,
}

/// Which version comes, and what's told of it.
#[derive(Clone, Copy, Debug)]
pub struct Opens<'a> {
    /// The song in it.
    pub song: &'a Records,
    /// What the change is called.
    pub title: &'a str,
    /// The version that has what agents have waiting.
    pub kept_in: u64,
}

impl Stage {
    /// The song becomes what's in this version, all but its name, in one change. Before that the edits that agents have waiting are
    /// taken out, in a change that's `dawais`: so whoever undoes the opening doesn't bring them back. Their cues stay. Nothing at all
    /// happens if it's refused. `None` if the song is the same already.
    ///
    /// If it's only different by what was taken out, that's the change it gives.
    pub fn opens_version(
        &mut self,
        opens: Opens,
        ask: Ask,
        dawais: By,
    ) -> Result<Option<Opening>, Refused> {
        let agents = self.queue.iter();
        let agents = agents.filter(|(_, item)| item.cue.is_none() && item.is_an_agents());
        let whose: BTreeMap<u64, Who> = agents.map(|(n, item)| (*n, item.who.clone())).collect();
        if whose.is_empty() {
            return self.becomes(opens, ask);
        }
        // The song is as in that version already, once all that waits has landed. An agent's opening would be heard no sooner.
        if !ask.person {
            let (by, mut song) = (ask.by.clone(), self.song.clone());
            if song.becomes(opens.song, opens.title, by)?.is_none() {
                return Ok(None);
            }
        }
        let mut tried = self.clone();
        let taken = tried.takes_out_edits(&whose, &ask.by.who, opens.kept_in, dawais)?;
        let became = tried.becomes(opens, ask)?;
        let Some(number) = became.as_ref().map(|one| one.number).or(taken.number) else {
            return Ok(None);
        };
        *self = tried;
        if became.is_none() {
            self.openings.insert(number);
        }
        let landed = taken.landed.into_iter();
        let (waiting, more) = became.map_or((None, vec![]), |one| (one.waiting, one.landed));
        Ok(Some(Opening {
            number,
            landed: landed.chain(more).collect(),
            waiting,
            own: taken.own,
        }))
    }

    /// These changes opened a version, before the song was last closed.
    pub fn has_opened_versions(&mut self, changes: impl IntoIterator<Item = u64>) {
        self.openings.extend(changes);
    }

    fn becomes(&mut self, opens: Opens, ask: Ask) -> Result<Option<Opening>, Refused> {
        let moment = self.moment_of_edit(ask.moment())?;
        self.step_begins();
        let were = self.settings_were();
        let became = self.song.becomes(opens.song, opens.title, ask.by.clone())?;
        let Some(number) = became else {
            return Ok(None);
        };
        self.openings.insert(number);
        let asked = self.add_edit(number, &ask, moment);
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&ask.by.who);
        self.notes(Some(number), None, What::Edit);
        Ok(Some(Opening {
            number,
            landed: asked.landed.into_iter().collect(),
            waiting: asked.waiting,
            own: vec![],
        }))
    }

    /// Takes out these edits, each with whose it is, and tells the others. `who` opens the version.
    fn takes_out_edits(
        &mut self,
        whose: &BTreeMap<u64, Who>,
        who: &Who,
        kept_in: u64,
        dawais: By,
    ) -> Result<Taken, Refused> {
        self.step_begins();
        let were = self.settings_were();
        let edits: Vec<u64> = whose.keys().copied().collect();
        let its = dawais.who.clone();
        let all = self.song.cancel_all(&edits, dawais)?;
        if let Some(undo) = all.undo {
            self.take_out(&all.cancelled, undo, &its);
        }
        self.lands_what_does_nothing(whose.keys().copied());
        let landed = self.settle_what_is_due(true);
        self.goes_there_soon();
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&its);
        if all.undo.is_some() {
            self.notes(all.undo, None, What::Edit);
        }
        let mut own = vec![];
        for number in self.those_that_counted(&all.cancelled.into_iter().collect()) {
            if whose[&number] == *who {
                own.push(number);
                continue;
            }
            let by = who.clone();
            let told = Told::VersionOpened { by, kept_in };
            self.tell(&whose[&number], number, told);
        }
        Ok(Taken {
            number: all.undo,
            landed,
            own,
        })
    }

    /// Whether this change opened a version, undid that or brought it back.
    pub(crate) fn is_an_opening(&self, number: u64) -> bool {
        let mut look = vec![number];
        while let Some(number) = look.pop() {
            if self.openings.contains(&number) {
                return true;
            }
            let change = self.song.change(number);
            look.extend(change.into_iter().flat_map(|change| &change.undoes));
        }
        false
    }

    /// What every track has sounding, if one of these is due, or an agent's still waits and something of a person's is due: that
    /// can bring it forward. It's for [`begins_the_others`](Self::begins_the_others), if that
    /// lands.
    pub(crate) fn holds_before_an_opening(&self, at: Place) -> Option<BTreeMap<Id, Held>> {
        if self.openings.is_empty() || !self.is_playing() {
            return None;
        }
        let of_a_person = |item: &Item| item.due && item.person && item.cue.is_none();
        let can_come = self.queue.values().any(of_a_person);
        let mut due = { self.queue.iter() }.filter(|(_, item)| item.due || can_come);
        due.any(|(number, _)| self.is_an_opening(*number))
            .then(|| self.sounds_on_each(at))
    }

    fn sounds_on_each(&self, at: Place) -> BTreeMap<Id, Held> {
        // Counted as the stage does, and not as a player.
        let performed = self.performed(time::Ticks(0));
        let sound = self.sound();
        let tracks = sound.of(Kind::Track).map(|(track, _)| track);
        let moment = (at.song, at.running);
        tracks
            .map(|track| (track, held(sound, &performed, track, moment)))
            .collect()
    }

    /// The tracks that have to begin afresh to sound like what landed: where a note that was held is gone or another, and where one
    /// is held now that didn't sound. All others play on. An edit never does this, because there it would hit notes again that
    /// nobody touched.
    pub(crate) fn begins_the_others(&self, were: &BTreeMap<Id, Held>, at: Place) -> Vec<Id> {
        let none = Held::default();
        let now = self.sounds_on_each(at).into_iter();
        let others = now.filter(|(track, now)| {
            let was = were.get(track).unwrap_or(&none);
            was.is_other_than(now)
        });
        others.map(|(track, _)| track).collect()
    }
}

/// What agents had waiting, once it's out.
struct Taken {
    /// The change that undid it.
    number: Option<u64>,
    landed: Option<Landed>,
    /// Those of whoever opens the version.
    own: Vec<u64>,
}

/// The changes that opened a version, as far as anybody has said. In memory: the song's lines beside its history have them too.
pub(crate) type Openings = BTreeSet<u64>;
