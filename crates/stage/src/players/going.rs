//! What happens to players: a loop begins, its notes come, one starts, stops or fails.
use super::{
    Asked, Came, EARLY, Ended, Finds, Is, Moved, Notes, Now, On, Round, Runs, Starts, Turned, Were,
};
use crate::log::What;
use crate::stage::Item;
use crate::{Landed, OnTrack, Place, Stage, Told};
use players::{Gave, Stopped};
use song::{Id, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::Ticks;
use translator::Note;

/// So many loops in a row that count as late, and it's stopped.
const IN_A_ROW: usize = 3;

/// Why a loop that begins has none of its player's notes.
enum Lacks {
    /// It counts as late, and whether that's for running out of its own time.
    Late { out_of_time: bool },
    /// The player did something wrong, in code that wasn't heard before this loop.
    Failed(String),
}

const LATE: Lacks = Lacks::Late { out_of_time: false };

/// The notes as a clip has them, in order.
pub(super) fn in_ticks(notes: &[players::Note], long: Ticks) -> Vec<Note> {
    let notes = notes.iter().map(|note| Note {
        // One that's right before the end can be rounded onto it.
        at: Ticks::from_quarters(note.at).min(Ticks(long.0 - 1)),
        long: Ticks::from_quarters(note.length).max(Ticks(1)),
        key: note.pitch as u8,
        velocity: note.velocity as u8,
    });
    let mut notes: Vec<Note> = notes.collect();
    notes.sort_by_key(|note| (note.at, note.key));
    notes
}

/// What it gave for tracks, for a loop of this length.
fn notes_of(came: &Came, long: Ticks) -> Notes {
    if let Some(notes) = &came.gave.notes {
        return Notes::Clip(in_ticks(notes, long).into());
    }
    if came.tracks.is_empty() {
        return Notes::None;
    }
    let all = came.tracks.iter();
    Notes::Tracks(
        all.map(|(track, n)| {
            let notes = in_ticks(&came.gave.tracks[*n].1, long);
            (*track, notes.into())
        })
        .collect(),
    )
}

/// What this loop does with settings.
fn moved(came: &Came, round: Round) -> Moved {
    Moved::new(came, Ticks(round.from.0 + round.apart), round.long)
}

impl Stage {
    /// A cue starts it. What its first run gives decides that, so what plays goes on until then.
    /// Says whether it's there.
    pub(crate) fn starts_player(&mut self, player: Id, item: &Item, number: u64) -> bool {
        if self.on(player).is_none() {
            return false;
        }
        let starts = Starts {
            by: item.who.clone(),
            number,
            start: self.players.counts_a_start(),
            since: self.now().running,
            waits: None,
        };
        // Started twice before the first is decided, it's the newer that counts.
        self.players.starting.insert(player, starts);
        true
    }

    /// A cue stops it, or gives back the setting it's on: `how` is which. Says whether there was anything to stop.
    pub(crate) fn stops_player(
        &mut self,
        player: Id,
        by: &Who,
        how: fn(Who) -> Ended,
        turned: &mut Turned,
    ) -> bool {
        let has = self.players.has(player);
        if has {
            let runs = self.players.runs.get(&player);
            let runs = runs.map(|runs| (runs.by.clone(), runs.number));
            let starts = self.players.starting.get(&player);
            let starts = starts.map(|starts| (starts.by.clone(), starts.number));
            // Whoever started it, and whoever is starting it again, once each.
            let all: BTreeMap<Who, u64> = runs.into_iter().chain(starts).collect();
            for (who, number) in all.into_iter().filter(|(who, _)| who != by) {
                let how = how(by.clone());
                self.tell(&who, number, Told::PlayerEnded { player, how });
            }
            self.ends(player, how(by.clone()), turned);
        }
        has
    }

    /// Ends every player that one of these started, also one that hasn't begun yet. If somebody else is starting it again, or had
    /// started it before, that's theirs and goes on. Gives each player with everyone of these who had it.
    pub(crate) fn ends_players_of(
        &mut self,
        is_one: impl Fn(&Who) -> bool,
        by: &Who,
        turned: &mut Turned,
    ) -> BTreeSet<(Id, Who)> {
        let players = &self.players;
        let all = players.runs.keys().chain(players.starting.keys());
        let all: BTreeSet<Id> = all.copied().collect();
        let mut ended = BTreeSet::new();
        for player in all {
            let runs = self.players.runs.get(&player).map(|runs| runs.by.clone());
            let starts = self.players.starting.remove(&player);
            let is_run = runs.as_ref().is_some_and(&is_one);
            let is_start = starts.as_ref().is_some_and(|starts| is_one(&starts.by));
            // Nothing of a person's is left of it, or it runs for them already.
            if is_run || is_start && runs.is_none() {
                self.ends(player, Ended::By(by.clone()), turned);
            }
            ended.extend(runs.filter(|_| is_run).map(|who| (player, who)));
            match starts {
                Some(starts) if is_start => drop(ended.insert((player, starts.by))),
                Some(starts) => drop(self.players.starting.insert(player, starts)),
                None => {}
            }
        }
        ended
    }

    /// It doesn't run any more. What it has sounding is let go, and what's written there plays the rest.
    fn ends(&mut self, player: Id, how: Ended, turned: &mut Turned) {
        let track = self.track_of_player(player);
        let on_song = self.heard_on(player);
        self.players.starting.remove(&player);
        self.players.forgets(player);
        self.players.names.remove(&player);
        if let Some(runs) = self.players.runs.remove(&player)
            && runs.now.is_some_and(|now| now.is.gives_notes())
        {
            self.begins_afresh(track, turned);
            if track.is_none() {
                for track in on_song {
                    self.begins_afresh(Some(track), turned);
                }
            }
        }
        self.players.ended.insert(player, (how, self.now()));
    }

    /// What sounds on this track is let go here, and what's held plays the rest. Whoever makes the plans has to know, and so does
    /// the log.
    pub(crate) fn begins_afresh(&mut self, track: Option<Id>, turned: &mut Turned) {
        turned.afresh.extend(track);
        if let Some(track) = track {
            self.notes_afresh(track);
        }
    }

    /// Nobody stopped it, so whoever started it is told.
    fn ends_by_itself(&mut self, player: Id, how: Ended, turned: &mut Turned) {
        if let Some(runs) = self.players.runs.get(&player) {
            let (who, number) = (runs.by.clone(), runs.number);
            let how = how.clone();
            self.tell(&who, number, Told::PlayerEnded { player, how });
        }
        self.ends(player, how, turned);
    }

    /// Goes by what's there now: which loops have begun, which starts are decided, and which players are gone. It comes after
    /// everything that can change one of these, and right where each loop begins. `were` is from before any of that.
    pub(crate) fn players_go_on(&mut self, were: &Were, turned: &mut Turned) {
        let at = self.now();
        self.players.seen = at.running;
        // Where the clock went back, everything was let go.
        for over in self.players.over.values_mut() {
            *over = (*over).min(at.running);
        }
        if self.players.is_idle() && self.players.sounding.is_empty() {
            return self.settings_go_on(were, turned);
        }
        // One that was taken out, or whose clip or setting was, is only gone: its undo doesn't start it again.
        let all = self.players.runs.keys().chain(self.players.starting.keys());
        let gone = all.copied().filter(|id| self.on(*id).is_none());
        for player in gone.collect::<Vec<_>>() {
            self.players.runs.remove(&player);
            self.players.starting.remove(&player);
            self.players.forgets(player);
            self.players.names.remove(&player);
        }
        self.one_runs_on_each(turned);
        // Those on the song first: a clip's own changes what's over on its track, and they note what it was.
        let mut all: Vec<Id> = self.players.runs.keys().copied().collect();
        all.sort_by_key(|player| self.on(*player) != Some(On::Song));
        for player in all {
            self.loop_goes_on(player, at, turned);
        }
        // While it's paused it waits for Play, as the cue does.
        if self.is_playing() {
            for player in self.players.starting.keys().copied().collect::<Vec<_>>() {
                self.start_goes_on(player, at, turned);
            }
        }
        self.compares_loops(turned);
        self.settings_go_on(were, turned);
    }

    /// An edit can put a player that runs on a clip or a setting where another does. The one that was started last goes on.
    fn one_runs_on_each(&mut self, turned: &mut Turned) {
        let runs = self.players.runs.iter();
        let mut all: Vec<(u64, Id)> = runs.map(|(id, runs)| (runs.number, *id)).collect();
        all.sort_unstable();
        let mut taken = BTreeMap::new();
        for (_, player) in all.into_iter().rev() {
            let Some(on) = self.on(player).filter(|on| *on != On::Song) else {
                continue; // any number can be on the song
            };
            let first = *taken.entry(on).or_insert(player);
            if first != player {
                self.ends(player, Ended::TookOver(first), turned);
            }
        }
    }

    /// If another of its loops plays now, that has just begun.
    fn loop_goes_on(&mut self, player: Id, at: Place, turned: &mut Turned) {
        let round = self.round_of(player, at.running);
        let track = self.track_of_player(player);
        let Some(mut runs) = self.players.runs.remove(&player) else {
            return;
        };
        if runs.now.as_ref().map(|now| now.round) == round {
            self.players.runs.insert(player, runs);
            return;
        }
        // Until its next loop is ready, what it does with settings stays as it is now. So does where it's heard.
        let is_on_song = self.on(player) == Some(On::Song);
        if runs.now.as_ref().is_some_and(|now| now.is.is_ready()) {
            runs.held = self.heard_on(player);
        }
        let stays = runs.now.as_ref().and_then(|now| now.moved.clone());
        let stays = stays.map(|moved| moved.stays(at.running));
        let stays = stays.map(|moved| match is_on_song {
            true => moved.only(|which| self.has_setting(player, which)),
            false => moved,
        });
        // Nobody heard anything of the one that plays: the clock went back over where it began, or it's paused there. So it's
        // still to come, or never was, and keeps its number.
        if let Some(now) = (runs.now).take_if(|now| now.began.running >= at.running) {
            runs.n = now.n - 1;
            self.comes_again(player, now);
            if let Some(before) = runs.before.take_if(|before| Some(before.round) == round) {
                self.comes_back(std::mem::take(&mut runs.over));
                runs.now = Some(before);
                self.players.runs.insert(player, runs);
                return;
            }
        }
        // The same for the end of its last one: that still plays.
        if runs.ended.take().is_some_and(|ended| ended > at.running)
            && let Some(before) = runs.before.take_if(|before| Some(before.round) == round)
        {
            self.comes_back(std::mem::take(&mut runs.over));
            runs.now = Some(before);
            self.players.runs.insert(player, runs);
            return;
        }
        // Its clip was taken away for a while, as by a keep and its undo, and this is still the same time round. So it's the same
        // loop, with the same number.
        let is_back = runs.now.is_none()
            && (runs.before.as_ref()).is_some_and(|before| Some(before.round) == round);
        match &runs.before {
            Some(before) if is_back => runs.n = before.n - 1,
            _ => runs.before = runs.now.take(),
        }
        let heard_on = match is_on_song {
            true => self.heard_on(player),
            false => track.into_iter().collect(),
        };
        let over = |track: Id| Some((track, *self.players.over.get(&track)?));
        runs.over = heard_on.into_iter().filter_map(over).collect();
        let was_given = (runs.before.as_ref()).is_some_and(|before| before.is.gives_notes());
        let Some(round) = round else {
            // What it gave ends with its loop. What's written goes on into the next clip, as it does without a player.
            // Only on the track where it sounded: an edit can have put the clip on another.
            let was = runs.before.as_ref().map(|before| before.round);
            if let Some(track) = track
                && let Some(sounded) = self.players.sounding.get(&track)
                && Some(sounded.round) == was
            {
                self.players.over.insert(track, at.running);
            }
            runs.ended = runs.before.as_ref().map(|_| at.running);
            self.players.runs.insert(player, runs);
            return;
        };
        runs.n += 1;
        let code = self.code_of(player);
        // What it gave then is still right, unless its code is new. If it was late, it stays late, and that has been counted.
        let same = (runs.before.as_ref()).filter(|before| is_back && before.code == code);
        let known = same.and_then(|before| match &before.is {
            Is::Given { came, .. } => Some(Is::given(came.clone(), notes_of(came, round.long))),
            Is::Written => Some(Is::Written),
            Is::Waits { .. } => None,
        });
        let (is, lacks) = match known {
            Some(is) => (is, None),
            None if self.log.is_looking => {
                self.expects(player, runs.n, Some(round), at);
                (Is::Written, None)
            }
            None => self.begins(player, &mut runs, round, at),
        };
        // From one loop with what's written to the next, nothing is another note than it was.
        let is_over = was_given || is.gives_notes();
        self.over_on(track, is_over.then_some(at.running));
        let moved = match &is {
            Is::Given { came, .. } => Some(moved(came, round)),
            Is::Waits { .. } | Is::Written => stays,
        };
        runs.now = Some(Now {
            round,
            n: runs.n,
            code,
            began: at,
            is,
            moved,
        });
        self.players.runs.insert(player, runs);
        match lacks {
            None => {}
            Some(Lacks::Late { out_of_time }) => self.is_late(player, out_of_time, turned),
            Some(Lacks::Failed(why)) => {
                let n = self.players.runs[&player].n;
                self.ends_by_itself(player, Ended::Failed { n, why }, turned);
            }
        }
    }

    /// What's over on this track, which is now what began before this running tick if there's one.
    pub(super) fn over_on(&mut self, track: Option<Id>, now: Option<Ticks>) {
        if let Some(track) = track {
            let never = Ticks(i64::MIN / 2);
            let over = self.players.over.entry(track).or_insert(never);
            *over = now.unwrap_or(*over);
        }
    }

    /// A loop plays again, because the clock went back into it. Where it was heard, that's over which was when it ended.
    fn comes_back(&mut self, over: BTreeMap<Id, Ticks>) {
        self.players.joined.extend(over.keys());
        self.players.over.extend(over);
    }

    /// What it gave is kept for when that loop begins after all.
    fn comes_again(&mut self, player: Id, now: Now) {
        let Is::Given { came, .. } = now.is else {
            return;
        };
        self.players.last_id += 1;
        let asked = Asked {
            id: self.players.last_id,
            player,
            n: now.n,
            round: Some(now.round),
            code: self.code_of(player),
            called: BTreeMap::new(), // they've been found
            early: true,
            went: Some(Ok(came)),
        };
        self.players.asked.push(asked);
    }

    /// What a loop plays that begins here, and what's wrong if that counts.
    ///
    /// **Only a loop that was asked for early enough counts,** and had that long without another player before it. One that
    /// doesn't leaves the row as it is. Running out of its own time always counts.
    fn begins(
        &mut self,
        player: Id,
        runs: &mut Runs,
        round: Round,
        at: Place,
    ) -> (Is, Option<Lacks>) {
        let id = self.asked_for(player, runs.n, Some(round));
        let Some(asked) = id.and_then(|id| self.players.take(id)) else {
            let id = self.asks(player, runs.n, Some(round), at);
            return (Is::Waits { id, behind: false }, None);
        };
        let early = asked.early;
        let own = EARLY * self.clock.rate();
        let behind = early && self.players.line.was_held_up(asked.id, at.sample, own);
        match &asked.went {
            Some(Ok(came)) => {
                if early {
                    runs.row.clear();
                }
                let notes = notes_of(came, round.long);
                (Is::given(came.clone(), notes), None)
            }
            Some(Err(Stopped::OutOfTime { .. })) => {
                (Is::Written, Some(Lacks::Late { out_of_time: true }))
            }
            Some(Err(Stopped::Late(_))) => (Is::Written, early.then_some(LATE)),
            Some(Err(why)) => (Is::Written, Some(Lacks::Failed(why.to_string()))),
            None if early && !behind => {
                self.players.line.settles(asked.id);
                (Is::Written, Some(LATE))
            }
            // It comes, and the track goes over to it then.
            None => {
                let id = asked.id;
                self.players.asked.push(asked);
                (Is::Waits { id, behind }, None)
            }
        }
    }

    /// One more loop in a row. The third is the last.
    fn is_late(&mut self, player: Id, out_of_time: bool, turned: &mut Turned) {
        let Some(runs) = self.players.runs.get_mut(&player) else {
            return;
        };
        runs.row.push(out_of_time);
        if runs.row.len() >= IN_A_ROW {
            let how = match runs.row.iter().all(|out_of_time| *out_of_time) {
                true => Ended::OutOfTime,
                false => Ended::Late,
            };
            self.ends_by_itself(player, how, turned);
        }
    }

    /// Whether its first run is there, and what comes of that.
    fn start_goes_on(&mut self, player: Id, at: Place, turned: &mut Turned) {
        let round = self.round_of(player, at.running);
        let Some(mut starts) = self.players.starting.remove(&player) else {
            return;
        };
        if self.log.is_looking {
            // As if that will work, so that the loops after it are known too.
            self.expects(player, 1, round, at);
            return self.has_started(player, starts, round, None, turned);
        }
        // If its code is new since then, that's what has to work.
        let code = self.code_of(player);
        let mut asked = self.players.asked.iter();
        let waits = asked.find(|one| Some(one.id) == starts.waits && one.code == code);
        let id = (waits.map(|one| one.id)).or_else(|| self.asked_for(player, 1, round));
        let id = id.unwrap_or_else(|| self.asks(player, 1, round, at));
        let asked = self.players.asked.iter().find(|asked| asked.id == id);
        if asked.is_none_or(|asked| asked.went.is_none()) {
            starts.waits = Some(id);
            self.players.starting.insert(player, starts);
            return;
        }
        let asked = self.players.take(id);
        let Some((was_for, went)) = asked.and_then(|one| Some((one.round, one.went?))) else {
            return;
        };
        match went {
            // If its loop is over by now, the next one is its second.
            Ok(came) => {
                let came = (was_for == round).then_some(came);
                self.has_started(player, starts, round, came, turned);
            }
            Err(why) => {
                let busy = matches!(why, Stopped::OutOfTime { .. } | Stopped::Late(_));
                let why = why.to_string();
                let told = Told::PlayerDidntStart {
                    player,
                    why: why.clone(),
                    goes_on: self.on_the_same_as(player),
                };
                self.tell(&starts.by, starts.number, told);
                // One that was running already goes on.
                if !self.players.runs.contains_key(&player) {
                    let by = starts.by;
                    let how = Ended::DidntStart { why, by, busy };
                    self.players.ended.insert(player, (how, at));
                }
            }
        }
    }

    /// The one that runs on the same clip or setting, which can be this one.
    pub fn on_the_same_as(&self, player: Id) -> Option<Id> {
        let on = self.on(player)?;
        if on == On::Song {
            return self.players.runs.contains_key(&player).then_some(player);
        }
        let mut all = self.players.runs.keys().copied();
        all.find(|other| self.on(*other).as_ref() == Some(&on))
    }

    /// It runs from here on, in the place of whichever ran on its clip or setting.
    fn has_started(
        &mut self,
        player: Id,
        starts: Starts,
        round: Option<Round>,
        came: Option<Arc<Came>>,
        turned: &mut Turned,
    ) {
        let (at, track) = (self.now(), self.track_of_player(player));
        let had = self.heard_on(player);
        let mut old = None;
        if let Some(other) = self.on_the_same_as(player) {
            let was = self.players.runs.remove(&other);
            self.players.forgets(other);
            if other != player {
                self.players.names.remove(&other);
                let how = Ended::TookOver(player);
                if let Some(was) = was.as_ref().filter(|was| was.by != starts.by) {
                    let (player, how) = (other, how.clone());
                    self.tell(&was.by, was.number, Told::PlayerEnded { player, how });
                }
                self.players.ended.insert(other, (how, at));
            }
            old = was.and_then(|was| was.now);
        }
        self.players.ended.remove(&player);
        let old = old.filter(|old| Some(old.round) == round);
        let old = old.and_then(|old| match old.is {
            Is::Given {
                notes: Notes::Clip(notes),
                ..
            } => Some(notes),
            _ => None,
        });
        let its = round.zip(came);
        let moved = its.as_ref().map(|(round, came)| moved(came, *round));
        let is = match its {
            Some((round, came)) if came.gave.notes.is_some() => {
                let gave = &came.gave;
                let notes = self.goes_over(player, round, gave, starts.since, old, turned);
                Is::given(came, Notes::Clip(notes.into()))
            }
            Some((round, came)) if !came.tracks.is_empty() => {
                let notes = notes_of(&came, round.long);
                Is::given(came, notes)
            }
            // The other one's notes don't play on without it.
            its => {
                self.begins_afresh(track.filter(|_| old.is_some()), turned);
                its.map_or(Is::Written, |(_, came)| Is::given(came, Notes::None))
            }
        };
        // What sounds now may belong to a loop that isn't over, so nothing more is than was before.
        self.over_on(track, None);
        let now = round.map(|round| Now {
            round,
            n: 1,
            code: self.code_of(player),
            began: at,
            is,
            moved,
        });
        let since = starts.since;
        let runs = Runs {
            by: starts.by,
            number: starts.number,
            start: starts.start,
            since: at.running,
            // While its clip doesn't play, its first loop is still to come.
            n: u64::from(now.is_some()),
            now,
            before: None,
            over: BTreeMap::new(),
            ended: None,
            row: vec![],
            held: BTreeSet::new(),
        };
        self.players.runs.insert(player, runs);
        self.joins_tracks(player, since, turned);
        // What it had on a track that it gives nothing for now doesn't play on.
        for track in had {
            let still = self.gives_notes(track);
            if still.is_none_or(|gives| gives.player != player) {
                self.begins_afresh(Some(track), turned);
            }
        }
    }

    /// The same as [`Stage::goes_over`] for a loop on the song that began before now, on each track where it's heard. Behind another
    /// player it keeps its own notes, or the other's would go on once that stops.
    fn joins_tracks(&mut self, player: Id, since: Ticks, turned: &mut Turned) {
        let now = self.now().running;
        let its = |stage: &Stage| {
            let now = stage.players.runs.get(&player)?.now.as_ref()?;
            match &now.is {
                Is::Given {
                    notes: Notes::Tracks(tracks),
                    ..
                } => Some((now.round, tracks.clone())),
                _ => None,
            }
        };
        let Some((round, mut tracks)) = its(self) else {
            return;
        };
        let begins = Ticks(round.from.0 + round.apart);
        if now <= begins {
            return; // nothing of it is joined, and what was there before is over
        }
        let into = |running: Ticks| Ticks(running.0 - begins.0);
        for (track, notes) in &mut tracks {
            let gives = self.gives_notes(*track);
            if gives.is_none_or(|gives| gives.player != player) {
                continue;
            }
            let sounds = self.sounds_on(*track, (begins, now));
            let (joined, is_afresh) = joins(&sounds, notes.to_vec(), into(now), into(since));
            *notes = joined.into();
            match is_afresh {
                true => self.begins_afresh(Some(*track), turned),
                false => drop(self.players.joined.insert(*track)),
            }
        }
        let runs = self.players.runs.get_mut(&player);
        if let Some(Now {
            is: Is::Given { notes, .. },
            ..
        }) = runs.and_then(|runs| runs.now.as_mut())
        {
            *notes = Notes::Tracks(tracks);
        }
    }

    /// What has been playing on a track between these running ticks, counted from the first: what a player gave, or what's written.
    fn sounds_on(&self, track: Id, (from, to): (Ticks, Ticks)) -> Vec<Note> {
        if let Some(one) = self.players.sounding.get(&track) {
            let begins = one.round.from.0 + one.round.apart;
            let notes = one.notes.iter().map(|note| Note {
                at: Ticks(note.at.0 + begins - from.0),
                ..*note
            });
            // Its loop can have begun before that.
            return notes.filter(|note| note.at >= Ticks(0)).collect();
        }
        let long = to.0 - from.0;
        let (plays, from) = match self.on_tracks.of(track) {
            OnTrack::Nothing { .. } => return vec![],
            OnTrack::Timeline => {
                let apart = self.course().pass_of(self.now().running).running;
                (translator::Plays::Timeline, from.0 - apart)
            }
            OnTrack::Clip { clip, since, .. } => {
                let (clip, since) = (*clip, *since);
                (translator::Plays::Clip { clip, since }, from.0)
            }
        };
        translator::notes_between(
            self.sound(),
            track,
            plays,
            (Ticks(from), Ticks(from + long)),
        )
    }

    /// The notes with which this loop goes on from here.
    ///
    /// If nothing has begun on the track since then, which is where the song came here or the player was started, its track begins
    /// afresh, and what's held here plays the rest. Otherwise what has begun plays to its written end, and the player's count from
    /// here on. So nothing is hit twice.
    fn goes_over(
        &mut self,
        player: Id,
        round: Round,
        gave: &Gave,
        since: Ticks,
        old: Option<Arc<[Note]>>,
        turned: &mut Turned,
    ) -> Vec<Note> {
        let its = in_ticks(gave.notes.as_deref().unwrap_or_default(), round.long);
        let into = |running: Ticks| Ticks(running.0 - round.apart - round.from.0);
        let (now, since) = (into(self.now().running), into(since));
        if now <= Ticks(0) {
            return its; // it begins right here
        }
        let track = self.track_of_player(player);
        let sounded = track.filter(|track| {
            let sounds = self.players.sounding.get(track);
            sounds.is_some_and(|one| one.clip.is_none())
        });
        let before = match (old, sounded) {
            (Some(old), _) => old.to_vec(),
            // A player on the song was heard there, and not what's written.
            (None, Some(track)) => {
                let begins = Ticks(round.from.0 + round.apart);
                self.sounds_on(track, (begins, self.now().running))
            }
            (None, None) => {
                let written = |clip| translator::notes(self.sound(), clip);
                let written = self.clip_of(player).and_then(written);
                written.map_or(vec![], |notes| notes.to_vec())
            }
        };
        let (notes, is_afresh) = joins(&before, its, now, since);
        match is_afresh {
            true => self.begins_afresh(track, turned),
            false => self.players.joined.extend(track),
        }
        notes
    }

    /// What a loop gave that was asked for. If its place in the song is here, the track goes over to it. If its player did
    /// something wrong, that's stopped at once. `finds` is for the settings it names. Says what sounds otherwise by it.
    pub fn loop_came(
        &mut self,
        id: u64,
        went: Result<Gave, Stopped>,
        finds: Finds,
    ) -> Option<Landed> {
        let played = self.played();
        let was = self.players.line.leaves(id, played);
        let is_late = was.and_then(|was| Some((was.player, was.is_late(&went)?)));
        if self.players.is_stale {
            self.looks_ahead(); // so that it's known what's still wanted
        }
        let were = self.settings_were();
        let Some(place) = self.players.asked.iter().position(|asked| asked.id == id) else {
            // Nobody wants it any more: the song went elsewhere, its loop is over, or its player is gone. But it can have held up
            // the others.
            let (player, out_of_time) = is_late?;
            self.step_begins();
            let mut turned = Turned::default();
            self.is_late(player, out_of_time, &mut turned);
            self.players_go_on(&were, &mut turned);
            self.notes(None, None, What::Itself);
            return self.lands_loops(turned);
        };
        self.step_begins();
        let asked = &self.players.asked[place];
        let (player, n, code) = (asked.player, asked.n, asked.code.clone());
        let called = asked.called.clone();
        if n == 1 && self.is_to_start_again(player) {
            self.players.names.remove(&player); // a new start goes by the names of now
        }
        let went = went.and_then(|gave| self.reads(player, (&code, &called), gave, finds));
        let went = went.map(Arc::new);
        self.players.asked[place].went = Some(went.clone());
        // New code can still wait for its moment. Until then the player plays what it had.
        let is_heard = code == self.code_of(player);
        let mut turned = Turned::default();
        let is_first = self.players.starting.contains_key(&player) && n == 1;
        let now = self
            .players
            .runs
            .get(&player)
            .and_then(|runs| runs.now.clone());
        let now = now.filter(|now| matches!(now.is, Is::Waits { id: of, .. } if of == id));
        match went {
            _ if is_first => {}
            Err(why @ (Stopped::Failed { .. } | Stopped::TooManyNotes(_)))
                if is_heard
                    && self.players.runs.contains_key(&player)
                    && (now.is_some() || !self.is_to_start_again(player)) =>
            {
                let why = why.to_string();
                self.ends_by_itself(player, Ended::Failed { n, why }, &mut turned);
            }
            // The rest is looked at when its loop begins, and this one has.
            went => {
                if let Some(now) = now {
                    self.players.take(id);
                    self.comes_late(player, now, went, &mut turned);
                    if let Some((_, out_of_time)) = is_late {
                        self.is_late(player, out_of_time, &mut turned);
                    }
                }
            }
        }
        self.players_go_on(&were, &mut turned);
        self.notes(None, None, What::Itself);
        self.lands_loops(turned)
    }

    /// Whether somebody has it start once more. Then what comes can be a loop of that, and says nothing about the one that runs,
    /// unless the track waits for it already. If it's wrong, that's looked at when it's decided or begins.
    fn is_to_start_again(&self, player: Id) -> bool {
        let mut cues = self.queue.values();
        self.players.starting.contains_key(&player) || cues.any(|cue| cue.starts_player(player))
    }

    fn lands_loops(&self, turned: Turned) -> Option<Landed> {
        (!turned.is_nothing()).then(|| Landed {
            loops: turned.loops.into_iter().collect(),
            afresh: turned.afresh.into_iter().collect(),
            settings: turned.settings.into_iter().collect(),
            ..Landed::nothing(self.now())
        })
    }

    /// Somebody's Play begins these tracks afresh. It isn't a player's doing, so the log knows it by what the tracks play.
    pub(crate) fn afresh_by_hand(&mut self, tracks: Vec<Id>) {
        self.players.by_hand.afresh.extend(tracks);
    }

    /// The song was started, stopped or moved by hand, and that began or ended loops.
    pub(crate) fn players_were_moved(&mut self) {
        self.players.is_stale = true;
        let were = self.settings_were();
        let mut turned = std::mem::take(&mut self.players.by_hand);
        turned.settings.extend(self.recording_goes_on(&[]));
        self.players_go_on(&were, &mut turned);
        self.players.by_hand = turned;
    }

    /// What sounds otherwise because the song was started, stopped or moved by hand since this was last asked.
    pub fn loops_moved(&mut self) -> Option<Landed> {
        let turned = std::mem::take(&mut self.players.by_hand);
        self.lands_loops(turned)
    }

    /// The loop that plays couldn't be asked for in time, and here it is.
    fn comes_late(
        &mut self,
        player: Id,
        mut now: Now,
        went: Result<Arc<Came>, Stopped>,
        turned: &mut Turned,
    ) {
        if let Ok(came) = &went {
            now.moved = Some(moved(came, now.round));
        }
        let since = now.began.running;
        now.is = match went {
            Ok(came) if came.gave.notes.is_some() => {
                let notes = self.goes_over(player, now.round, &came.gave, since, None, turned);
                Is::given(came, Notes::Clip(notes.into()))
            }
            Ok(came) if !came.tracks.is_empty() => {
                let notes = notes_of(&came, now.round.long);
                Is::given(came, notes)
            }
            Ok(came) => Is::given(came, Notes::None),
            Err(_) => Is::Written,
        };
        if let Some(runs) = self.players.runs.get_mut(&player) {
            runs.now = Some(now);
        }
        self.joins_tracks(player, since, turned);
    }
}

/// The notes with which a loop goes on from `now`, counted as they are, and whether its track begins afresh for that. `before` is
/// what has been playing. See [`Stage::goes_over`].
fn joins(before: &[Note], its: Vec<Note>, now: Ticks, since: Ticks) -> (Vec<Note>, bool) {
    if !before.iter().any(|note| (since..now).contains(&note.at)) {
        return (its, true);
    }
    let played = before.iter().filter(|note| note.at < now);
    let rest = its.iter().filter(|note| note.at >= now);
    (played.chain(rest).copied().collect(), false)
}

impl Is {
    fn given(came: Arc<Came>, notes: Notes) -> Is {
        Is::Given { came, notes }
    }

    fn is_ready(&self) -> bool {
        matches!(self, Is::Given { .. })
    }

    /// While a player only gives settings, what's written plays as if there were none.
    fn gives_notes(&self) -> bool {
        matches!(self, Is::Given { notes, .. } if !notes.is_none())
    }
}
