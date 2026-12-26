//! The settings that players move: what a loop gives for each, and who has one. "Performing" in plan/core.md has the rules.
//!
//! What a player gives is kept with its loop, and [`Stage::player_for`] works out who's heard from that. The line in `taken` only
//! says that a player has the setting, so nothing has to be kept in step.
use super::{Ended, On, Players, Turned};
use crate::Stage;
use crate::taken::{Line, Means, Taker, setting};
use players::{Gave, Moves, Setting as Given, Stopped};
use song::{Hold, Id, Records, Said, Setting, Value, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::Ticks;
use translator::{IsSet, Then, Translator};

/// A node and which of its settings.
pub(crate) type Which = (Id, String);

/// Finds settings by the names a player gives, in one copy of the song: each one's node and setting, or why there's none.
pub type Finds<'a> = &'a dyn Fn(&Records, &[&str]) -> Vec<Result<(Id, String), String>>;

/// Where a value goes in a loop.
pub type Points = Arc<[(Ticks, Value, Then)]>;

/// A value that a player gave and that its setting can't have, so it has the nearest it can.
#[derive(Clone, Debug, PartialEq)]
pub struct PutRight {
    pub node: Id,
    pub setting: String,
    /// As the player gave it.
    pub gave: String,
    pub is: Value,
}

/// What a loop gave, with its settings found and its values read.
#[derive(Clone, Debug)]
pub(super) struct Came {
    pub gave: Arc<Gave>,
    /// The tracks it gave notes for, each with its place in what it gave.
    pub tracks: BTreeMap<Id, usize>,
    pub sets: BTreeMap<Which, Read>,
    pub put_right: Vec<PutRight>,
}

/// What a loop gave for one setting.
#[derive(Clone, Debug)]
pub(super) struct Read {
    /// Counted from where the loop begins.
    points: Points,
    /// What the setting was that they were read for.
    means: Means,
}

impl Read {
    /// Whether it means something for this setting.
    fn is_for(&self, of: &Setting) -> bool {
        self.means.is_like(Means::of(of))
    }
}

/// What a player does with settings: what its last loop gave that was ready. While a later one is late, or is still to come after a
/// jump, that goes on, but no further than where its own loop was over. So each setting stays where it was then.
#[derive(Clone, Debug)]
pub(super) struct Moved {
    /// On the running clock.
    from: Ticks,
    /// It ends earlier if the song went elsewhere.
    long: Ticks,
    sets: BTreeMap<Which, Set>,
}

#[derive(Clone, Debug)]
struct Set {
    read: Read,
    /// Where the setting was when the player got it, or this loop began. Nothing while it isn't heard.
    before: Option<Value>,
}

impl Moved {
    pub fn new(came: &Came, from: Ticks, long: Ticks) -> Moved {
        let set = |read: &Read| Set {
            read: read.clone(),
            before: None,
        };
        let sets = came.sets.iter();
        Moved {
            from,
            long,
            sets: sets
                .map(|(which, read)| (which.clone(), set(read)))
                .collect(),
        }
    }

    /// The same for as long as nothing newer is ready, from this running tick on.
    pub fn stays(mut self, now: Ticks) -> Moved {
        self.long = self.long.min(Ticks(now.0 - self.from.0));
        self
    }

    pub fn only(mut self, keeps: impl Fn(&Which) -> bool) -> Moved {
        self.sets.retain(|which, _| keeps(which));
        self
    }
}

/// Where settings were heard just before a moment, and what they were.
#[derive(Default)]
pub(crate) struct Were(BTreeMap<Which, (Means, Value)>);

/// The names that some code of a player has used, and what each stands for. A new name for a track or a node doesn't change that.
#[derive(Clone, Debug)]
pub(super) struct Names {
    code: String,
    found: BTreeMap<String, Which>,
    /// What each setting was when the code first used it, so that it goes on meaning what it did. Its own setting is here too.
    meant: BTreeMap<Which, Means>,
}

/// A setting was given back, so the players that ran then leave it alone.
#[derive(Clone, Debug)]
pub(super) struct GivenBack {
    /// How many times a player had been started.
    starts: u64,
    by: Who,
}

/// How it is with a setting that a running player gives a value for.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayersSetting {
    Heard,
    /// Somebody gave it back, so the player leaves it alone until it's started again.
    GivenBack {
        by: Who,
    },
    /// A hand or a ramp has it, and whose that is.
    Held {
        by: Who,
    },
    /// This player is heard there.
    Other(Id),
    /// The node that sounds has no such setting, or it's another kind of setting than when the player's code first used it. The player
    /// leaves it alone until it has new code or is started again.
    IsGone,
}

/// What a loop that was tried gave for settings, by the song as it would be.
#[derive(Clone, Debug, Default)]
pub struct SetsTried {
    /// Each setting, with where its value goes, counted from where the loop begins.
    pub sets: Vec<(Id, String, Points)>,
    pub put_right: Vec<PutRight>,
}

/// Whatever a running player's loop would be stopped for is an error here too, so code that a try lets through can run.
pub fn sets_tried(
    song: &Records,
    player: Id,
    gave: &Gave,
    finds: Finds,
) -> Result<SetsTried, Stopped> {
    let mut all: Vec<(String, Which, &Moves)> = vec![];
    if let (Some(moves), Some(On::Setting(which))) = (&gave.value, On::of(song, player)) {
        all.push((ITS_OWN.into(), which, moves));
    }
    if !gave.set.is_empty() {
        let names: Vec<&str> = gave.set.iter().map(|(name, _)| name.as_str()).collect();
        let mut found = BTreeMap::new();
        for (name, one) in names.iter().zip(finds(song, &names)) {
            match one {
                Ok(which) => drop(found.insert(name.to_string(), which)),
                Err(why) => return failed(why),
            }
        }
        all.extend(each_once(gave, &found)?);
    }
    let mut tried = SetsTried::default();
    for (called, which, moves) in all {
        let Some(of) = setting(song, which.0, &which.1) else {
            continue;
        };
        let points = reads_moves((&called, &which), of, moves, &mut tried.put_right)?;
        tried.sets.push((which.0, which.1, points));
    }
    Ok(tried)
}

/// What an error calls the setting that a player is on.
const ITS_OWN: &str = "Its setting";

/// The settings that a loop names, with what each is to do. None may be there twice.
fn each_once<'a>(
    gave: &'a Gave,
    found: &BTreeMap<String, Which>,
) -> Result<Vec<(String, Which, &'a Moves)>, Stopped> {
    let mut called = BTreeMap::<&Which, &str>::new();
    let mut all = vec![];
    for (name, moves) in &gave.set {
        let which = &found[name.as_str()];
        if let Some(other) = called.insert(which, name) {
            return failed(format!(
                "\"{other}\" and \"{name}\" are the same setting, and it can only have one value"
            ));
        }
        all.push((format!("\"{name}\""), which.clone(), moves));
    }
    Ok(all)
}

/// Reads what a loop gave for one setting. Where the setting can't have a value it's the nearest one that it can, and that's put in
/// `put_right`.
fn reads_moves(
    (called, which): (&str, &Which),
    of: &Setting,
    moves: &Moves,
    put_right: &mut Vec<PutRight>,
) -> Result<Points, Stopped> {
    if !of.can_be_automated() {
        return failed(format!("{called} can't be moved while it plays"));
    }
    let (node, id) = which;
    let mut read = |value: &Given| {
        let (said, words) = match value {
            Given::Number(x) => (Said::Number(*x), x.to_string()),
            Given::Text(text) => (Said::Text(text), text.clone()),
        };
        let (is, is_other) = of
            .read_near(said)
            .map_err(|may_be| format!("{called} can't be \"{words}\". {may_be}"))?;
        let is_told = |one: &PutRight| (one.node, &one.setting) == (*node, id);
        // One line for each setting is enough.
        if is_other && !put_right.iter().any(is_told) {
            put_right.push(PutRight {
                node: *node,
                setting: id.clone(),
                gave: words,
                is: is.clone(),
            });
        }
        Ok(is)
    };
    let points: Result<Points, String> = match moves {
        Moves::To(value) => read(value).map(|is| Arc::from([(Ticks(0), is, Then::Hold)])),
        Moves::Along(points) => points
            .iter()
            .map(|point| {
                let then = match point.then {
                    players::Then::Hold => Then::Hold,
                    players::Then::Line => Then::Line,
                };
                Ok((Ticks::from_quarters(point.at), read(&point.value)?, then))
            })
            .collect(),
    };
    points.or_else(failed)
}

fn failed<T>(message: String) -> Result<T, Stopped> {
    let line = None;
    Err(Stopped::Failed { message, line })
}

/// A setting's number as the sound has it, as the song would store it.
fn as_stored(holds: Hold, x: f32) -> Option<Value> {
    Some(match holds {
        Hold::Switch => Value::Switch(x >= 0.5),
        Hold::Choice(all) => Value::from(*all.get(x.round() as usize)?),
        Hold::Whole { .. } => Value::Whole(x.round() as i64),
        _ => Value::Number(x.into()),
    })
}

impl Players {
    /// So many starts there have been, with this one.
    pub(super) fn counts_a_start(&mut self) -> u64 {
        self.starts += 1;
        self.starts
    }

    /// The names that this code of a player has used. Those of the code that plays are kept beside it: new code can be taken back
    /// before it's heard, and then nothing is to be different.
    fn names_in(&mut self, player: Id, code: &str, plays: &str) -> &mut Names {
        let all = self.names.entry(player).or_default();
        all.retain(|names| names.code == code || names.code == plays);
        let at = all.iter().position(|names| names.code == code);
        let at = at.unwrap_or_else(|| {
            all.push(Names {
                code: code.into(),
                found: BTreeMap::new(),
                meant: BTreeMap::new(),
            });
            all.len() - 1
        });
        &mut all[at]
    }

    /// Those that run now leave this setting alone from here on.
    fn leave(&mut self, which: &Which, by: &Who) {
        let (starts, by) = (self.starts, by.clone());
        self.given_back
            .insert(which.clone(), GivenBack { starts, by });
    }

    /// Whether this player may have it. One that was started before somebody gave it back may not.
    fn may_have(&self, start: u64, which: &Which) -> bool {
        let given_back = self.given_back.get(which);
        given_back.is_none_or(|given_back| given_back.starts < start)
    }

    /// What a player gives for a setting, on the running clock.
    pub(crate) fn sets(&self, player: Id, which: &Which) -> Option<IsSet> {
        let moved = self.runs.get(&player)?.now.as_ref()?.moved.as_ref()?;
        let set = moved.sets.get(which)?;
        Some(IsSet::Loop {
            from: moved.from,
            long: moved.long,
            before: set.before.clone()?,
            points: set.read.points.clone(),
        })
    }

    fn gives(&self) -> impl Iterator<Item = (Id, &Moved)> {
        let runs = self.runs.iter();
        runs.filter_map(|(player, runs)| Some((*player, runs.now.as_ref()?.moved.as_ref()?)))
    }
}

impl Stage {
    /// Finds the settings that a loop gave values for, and reads those. An error is the player's. `called` is which track each name
    /// was when it was asked.
    pub(super) fn reads(
        &mut self,
        player: Id,
        (code, called): (&str, &BTreeMap<String, Id>),
        gave: Gave,
        finds: Finds,
    ) -> Result<Came, Stopped> {
        let tracks = gave.tracks.iter().enumerate();
        let tracks = tracks.filter_map(|(n, (name, _))| Some((*called.get(name)?, n)));
        let mut came = Came {
            tracks: tracks.collect(),
            gave: Arc::new(gave),
            sets: BTreeMap::new(),
            put_right: vec![],
        };
        // What each is called in an error, which setting it is, and what it's to do.
        let gave = came.gave.clone();
        let mut all: Vec<(String, Which, &Moves)> = vec![];
        if let Some(moves) = &gave.value {
            let on = self.songs_for(player, code);
            let on = on.iter().find_map(|song| On::of(song, player));
            if let Some(On::Setting(which)) = on {
                all.push((ITS_OWN.into(), which, moves));
            }
        }
        if !gave.set.is_empty() {
            let named = self.finds_names(player, code, &gave, finds)?;
            all.extend(named);
        }
        let mut meant_now = vec![];
        for (called, which, moves) in &all {
            let (node, id) = which;
            let all = self.songs_for(player, code);
            let all = all.iter().filter_map(|song| setting(song, *node, id));
            let all: Vec<&Setting> = all.collect();
            let names = self.players.names.get(&player).into_iter().flatten();
            let mut names = names.filter(|names| names.code == code);
            let meant = names.find_map(|names| names.meant.get(which));
            let of = match meant {
                None => all.first(),
                Some(meant) => {
                    let of = all.iter().find(|of| meant.is_like(Means::of(of)));
                    if of.is_none() && !all.is_empty() {
                        // Its node was swapped, so the code says nothing of what's there now.
                        let (points, means) = (Arc::from([]), *meant);
                        came.sets.insert(which.clone(), Read { points, means });
                    }
                    of
                }
            };
            // It was there once, so if it isn't now, somebody took it out. The rest plays on.
            let Some(of) = of else {
                continue;
            };
            let means = Means::of(of);
            let points = reads_moves((called, which), of, moves, &mut came.put_right)?;
            meant_now.push((which.clone(), means));
            came.sets.insert(which.clone(), Read { points, means });
        }
        if !meant_now.is_empty() {
            let plays = self.code_of(player);
            let meant = &mut self.players.names_in(player, code, &plays).meant;
            for (which, means) in meant_now {
                meant.entry(which).or_insert(means);
            }
        }
        Ok(came)
    }

    /// The copies of the song in which what a player's code names is looked for, in order. Code that plays is about what sounds, and
    /// new code about the song that it was written for: a swap or a new node can come with it, and that hasn't landed yet either.
    fn songs_for(&self, player: Id, code: &str) -> [&Records; 2] {
        let (sound, song) = (self.sound(), self.song.records());
        match self.code_of(player) == code {
            true => [sound, song],
            false => [song, sound],
        }
    }

    /// The settings that a loop names, each once.
    fn finds_names<'a>(
        &mut self,
        player: Id,
        code: &str,
        gave: &'a Gave,
        finds: Finds,
    ) -> Result<Vec<(String, Which, &'a Moves)>, Stopped> {
        let plays = self.code_of(player);
        let mut found = std::mem::take(&mut self.players.names_in(player, code, &plays).found);
        let names = gave.set.iter().map(|(name, _)| name.as_str());
        let new: Vec<&str> = names.filter(|name| !found.contains_key(*name)).collect();
        let [first, second] = self.songs_for(player, code);
        let mut wrong = vec![];
        for (name, one) in new.iter().zip(finds(first, &new)) {
            match one {
                Ok(which) => drop(found.insert(name.to_string(), which)),
                Err(_) => wrong.push(*name),
            }
        }
        if !wrong.is_empty() {
            for (name, one) in wrong.iter().zip(finds(second, &wrong)) {
                match one {
                    Ok(which) => drop(found.insert(name.to_string(), which)),
                    Err(why) => return failed(why),
                }
            }
        }
        let all = each_once(gave, &found)?;
        self.players.names_in(player, code, &plays).found = found;
        Ok(all)
    }

    /// Where every setting is that a player moves or is about to, just before whatever happens now. So ask before anything does.
    pub(crate) fn settings_were(&self) -> Were {
        if self.log.is_looking {
            return Were::default();
        }
        let gives = self
            .players
            .gives()
            .flat_map(|(_, moved)| moved.sets.keys());
        let asked = self.players.asked.iter();
        let ready = asked.filter_map(|asked| asked.went.as_ref()?.as_ref().ok());
        let ready = ready.flat_map(|came| came.sets.keys());
        let has = self.taken.of_players().map(|(which, _)| which);
        let all: BTreeSet<&Which> = gives.chain(ready).chain(has).collect();
        if all.is_empty() {
            return Were::default();
        }
        let performed = self.performed(Ticks(0));
        let settings = all.iter().map(|(node, id)| (*node, id.as_str()));
        let mut translator = Translator::default();
        let values =
            translator.values_before(self.sound(), &performed, settings, self.just_before());
        let were = all.iter().zip(values).filter_map(|(which, is)| {
            let of = setting(self.sound(), which.0, &which.1)?;
            Some(((*which).clone(), (Means::of(of), as_stored(of.holds, is?)?)))
        });
        Were(were.collect())
    }

    /// Where a setting is just before now, as the song would store it. See [`Stage::is_at`].
    pub fn is_stored_at(&self, node: Id, id: &str) -> Option<Value> {
        let of = setting(self.sound(), node, id)?;
        as_stored(of.holds, self.is_at(node, id)?)
    }

    /// The same for one that meant this. What has only just come into the song was nowhere before. If nobody can say where it is, as
    /// with a node that can't sound, it's what the song has, so that whoever is said to have a setting always does.
    fn was_at(&self, were: &Were, which: &Which, means: Means) -> Option<Value> {
        let was = were.0.get(which).filter(|(meant, _)| meant.is_like(means));
        if let Some((_, was)) = was {
            return Some(was.clone());
        }
        let (node, id) = which;
        setting(self.sound(), *node, id).filter(|of| means.is_like(Means::of(of)))?;
        let stored = || self.sound().value(*node, &format!("set.{id}"));
        self.is_stored_at(*node, id).or_else(stored)
    }

    /// The running player that's heard on a setting, if no hand and no ramp has it. **Nothing else decides that.** Of those that give
    /// it a value that means something there and may have it, it's the setting's own, then one on a clip, then one on the song, and among
    /// those the one that was started last.
    pub(crate) fn player_for(&self, which: &Which) -> Option<Id> {
        let of = setting(self.sound(), which.0, &which.1).filter(|of| of.can_be_automated())?;
        let runs = self.players.runs.iter().filter(|(_, runs)| {
            let moved = runs.now.as_ref().and_then(|now| now.moved.as_ref());
            let set = moved.and_then(|moved| moved.sets.get(which));
            set.is_some_and(|set| set.read.is_for(of)) && self.players.may_have(runs.start, which)
        });
        let ranks = runs.filter_map(|(player, runs)| {
            let rank = self.may_move(*player, which)?;
            Some(((rank, runs.start), *player))
        });
        ranks.max().map(|(_, player)| player)
    }

    /// How far ahead of others it is on this setting. Nothing for one that's on another setting: an edit can have put it there since,
    /// and what it gave for this one is over.
    fn may_move(&self, player: Id, which: &Which) -> Option<u8> {
        match self.on(player)? {
            On::Song => Some(0),
            On::Clip(_) => Some(1),
            On::Setting(own) => (own == *which).then_some(2),
        }
    }

    /// Whether this player is the one that has it, also under a hand.
    pub(super) fn has_setting(&self, player: Id, which: &Which) -> bool {
        let line = self.taken.line_of_a_player(which);
        line.is_some_and(|line| line.by == Taker::Player { player })
    }

    /// Whether a hand or a ramp has it, also one that's done. A hand doesn't any more once all of its turns are undone.
    fn is_held(&self, which: &Which) -> Option<&Line> {
        let line = self.in_force(self.taken.0.get(which)?);
        let is_theirs = matches!(line.by, Taker::Hand { .. } | Taker::Ramp { .. });
        (is_theirs && self.is_set((which.0, &which.1), line).is_some()).then_some(line)
    }

    /// Goes by which players run and what they give now, and says who has each setting. It comes after everything that can change
    /// one of these.
    pub(crate) fn settings_go_on(&mut self, were: &Were, turned: &mut Turned) {
        if self.log.is_looking {
            return;
        }
        let mut all: BTreeSet<Which> = self
            .taken
            .of_players()
            .map(|(which, _)| which.clone())
            .collect();
        for (_, moved) in self.players.gives() {
            all.extend(moved.sets.keys().cloned());
        }
        for which in &all {
            self.setting_goes_on(which, were);
        }
        let now = all.into_iter().filter_map(|which| {
            let line = self.in_force(self.taken.0.get(&which)?);
            let Taker::Player { .. } = line.by else {
                return None;
            };
            let is = self.is_set((which.0, &which.1), line)?;
            Some((which, is))
        });
        let now: BTreeMap<Which, IsSet> = now.collect();
        let had = &self.players.moving;
        for which in had.keys().chain(now.keys()) {
            if had.get(which) != now.get(which) {
                turned.settings.insert(which.clone());
            }
        }
        self.players.moving = now;
        // Nobody is left who'd have to leave it alone.
        let Players {
            runs,
            starting,
            given_back,
            ..
        } = &mut self.players;
        let runs = runs.values().map(|runs| runs.start);
        let oldest = runs.chain(starting.values().map(|one| one.start)).min();
        given_back.retain(|_, one| oldest.is_some_and(|oldest| oldest <= one.starts));
    }

    /// A hand took one, or what it did is undone. That counts at once if the edit had still been waiting, and then nothing lands.
    pub(crate) fn settings_moved_by_hand(&mut self, were: &Were) {
        let mut turned = std::mem::take(&mut self.players.by_hand);
        turned.settings.extend(self.recording_goes_on(&[]));
        self.settings_go_on(were, &mut turned);
        self.players.by_hand = turned;
    }

    fn setting_goes_on(&mut self, which: &Which, were: &Were) {
        let is_held = self.is_held(which).is_some();
        let has = self.taken.line_of_a_player(which);
        let next = self.player_for(which).filter(|_| !is_held);
        let has_line = has.is_some();
        match next {
            Some(player) => {
                let Some(means) = setting(self.sound(), which.0, &which.1).map(Means::of) else {
                    return;
                };
                // Somebody else can have started it again, or its node was swapped where this loop began.
                let is_same = |who: &Who| {
                    has.is_some_and(|line| {
                        line.by == Taker::Player { player }
                            && line.who == *who
                            && line.is_for(means)
                    })
                };
                let started_by = self.players.runs.get(&player).map(|runs| runs.by.clone());
                let is_new = !started_by.is_some_and(|who| is_same(&who));
                let was = self.was_at(were, which, means);
                let runs = self.players.runs.get_mut(&player);
                let Some((runs, was)) = runs.zip(was) else {
                    return;
                };
                let who = runs.by.clone();
                let moved = runs.now.as_mut().and_then(|now| now.moved.as_mut());
                if let Some(set) = moved.and_then(|moved| moved.sets.get_mut(which))
                    && (is_new || set.before.is_none())
                {
                    set.before = Some(was);
                }
                if is_new {
                    self.a_player_took(which, Taker::Player { player }, &who, means);
                }
            }
            // It stays where it is right then, also under a hand.
            None if has_line => {
                let means = self.taken.meant_by_player(which);
                if let Some(value) = means.and_then(|means| self.was_at(were, which, means)) {
                    self.taken.player_leaves(which, value);
                }
            }
            None => {}
        }
    }

    /// Some settings are given back, whether or not anything had them: the players that run leave them alone. A setting's own has
    /// nothing else to do, so it stops. Gives the settings where one did, and whose each was.
    pub(crate) fn players_leave(
        &mut self,
        settings: &[Which],
        by: &Who,
    ) -> BTreeMap<Which, Vec<Who>> {
        let mut stopped = BTreeMap::<Which, Vec<Who>>::new();
        for which in settings {
            self.players.leave(which, by);
            let all = self.players.runs.keys().chain(self.players.starting.keys());
            let is_its_own = |id: &Id| self.on(*id) == Some(On::Setting(which.clone()));
            let own = all.copied().filter(is_its_own);
            for player in own.collect::<BTreeSet<_>>() {
                let Players { runs, starting, .. } = &self.players;
                let starts = starting.get(&player).map(|starts| starts.by.clone());
                let whose = starts.or_else(|| runs.get(&player).map(|runs| runs.by.clone()));
                // It gives no notes, so no track sounds otherwise by it.
                self.stops_player(player, by, Ended::TookBack, &mut Turned::default());
                stopped.entry(which.clone()).or_default().extend(whose);
            }
        }
        stopped
    }

    /// Its clip was launched, so its own player counts as starting with it.
    pub(crate) fn starts_with_its_clip(&mut self, clip: Id) {
        let its = |stage: &Stage, player: &Id| stage.clip_of(*player) == Some(clip);
        let players = &self.players;
        let all = players.runs.keys().chain(players.starting.keys());
        let all: BTreeSet<Id> = all.filter(|player| its(self, player)).copied().collect();
        for player in all {
            let start = self.players.counts_a_start();
            if let Some(runs) = self.players.runs.get_mut(&player) {
                runs.start = start;
            }
            if let Some(starts) = self.players.starting.get_mut(&player) {
                starts.start = start;
            }
        }
    }

    /// The settings that a running player gives a value for, and how it is with each. Nothing for one that doesn't run.
    pub fn settings_of(&self, player: Id) -> Vec<(Id, String, PlayersSetting)> {
        let Some(runs) = self.players.runs.get(&player) else {
            return vec![];
        };
        let moved = runs.now.as_ref().and_then(|now| now.moved.as_ref());
        let all = moved.into_iter().flat_map(|moved| moved.sets.keys());
        let all = all.filter(|which| self.may_move(player, which).is_some());
        let each = all.map(|which| {
            let heard = self.player_for(which);
            let of = setting(self.sound(), which.0, &which.1);
            let set = moved.and_then(|moved| moved.sets.get(which));
            let means_something = of.zip(set).is_some_and(|(of, set)| set.read.is_for(of));
            let is = if !means_something {
                PlayersSetting::IsGone
            } else if let Some(line) = self.is_held(which) {
                let by = line.who.clone();
                PlayersSetting::Held { by }
            } else if let (false, Some(given_back)) = (
                self.players.may_have(runs.start, which),
                self.players.given_back.get(which),
            ) {
                let by = given_back.by.clone();
                PlayersSetting::GivenBack { by }
            } else {
                match heard {
                    Some(other) if other != player => PlayersSetting::Other(other),
                    _ => PlayersSetting::Heard,
                }
            };
            (which.0, which.1.clone(), is)
        });
        each.collect()
    }
}
