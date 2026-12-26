//! Which loops begin soon, and what their players are given. The stage looks by playing on a little and taking all of it back, so
//! what waits to land is in it: a jump, a launch, a start, or new code.
use super::going::in_ticks;
use super::{Asked, EARLY, On, Players, Round, Runs, Tracks, is_too_short};
use crate::{Act, OnTrack, Place, Stage};
use players::{Ask, Gave, Note, To};
use song::{Id, Kind, Records, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::{Line, Ticks};
use translator::Given;

/// How far it looks, in seconds. It looks again after `AGAIN`, so what counts is always seen more than `EARLY` ahead.
const LOOKS: f64 = 0.7;
const AGAIN: f64 = 0.1;
/// The most loops of one player that are asked for at once. At a fast tempo short ones come in hundreds.
const MOST_AT_ONCE: usize = 32;

/// So many loops are measured before anybody hears them.
const MOST_FIRST: i64 = 4;

/// A loop it came across while it looked.
#[derive(Clone, Debug)]
pub(crate) struct Expected {
    player: Id,
    n: u64,
    round: Option<Round>,
    began: Place,
    code: String,
    /// Nothing if it was asked for before.
    ask: Option<Asks>,
}

/// What a loop is given, and which track each name in it is. By the time it comes, or once the looking ahead is taken back, that can
/// be another.
#[derive(Clone, Debug)]
struct Asks {
    ask: Ask,
    called: BTreeMap<String, Id>,
}

/// A player is given what's on the other tracks for this much of its loop at most: 256 beats. A clip's loop can be millions of beats
/// long, and beside it another can come round many times in each.
const TRACKS_FOR: i64 = 256 * time::TICKS_PER_QUARTER;

fn given(notes: &[translator::Note]) -> Vec<Note> {
    let note = |note: &translator::Note| Note {
        at: note.at.quarters(),
        pitch: note.key.into(),
        length: note.long.quarters(),
        velocity: note.velocity.into(),
    };
    notes.iter().map(note).collect()
}

/// How long this loop is. While its clip isn't playing, that's what the clip has.
fn long_of(song: &Records, player: Id, round: Option<Round>) -> Ticks {
    if let Some(round) = round {
        return round.long;
    }
    let clip = song.value(player, "on").and_then(|on| on.id());
    let long = clip.and_then(|clip| song.value(clip, "loop")?.time());
    long.unwrap_or(Ticks(time::TICKS_PER_QUARTER))
}

/// Where a loop begins that's first heard here, by the running clock and in the song. Without a round its clip isn't playing, and
/// it's as if it began here.
fn begins(round: Option<Round>, at: Place) -> (i64, Ticks) {
    // How far into it that is.
    let gone = round.map_or(0, |round| at.running.0 - round.apart - round.from.0);
    (at.running.0 - gone, Ticks((at.song.0 - gone).max(0)))
}

impl Players {
    /// The stage begins to look ahead.
    pub(crate) fn begins_to_look(&mut self) {
        self.expected.clear();
        self.shared = Some(vec![]);
    }

    /// Something landed or was performed. A loop that's come across after it can have the same beginning as one before, and other
    /// notes on the tracks.
    pub(crate) fn something_landed(&mut self) {
        if let Some(shared) = &mut self.shared {
            shared.clear();
        }
    }
}

impl Stage {
    /// The loops to run now, each with its number for [`Stage::loop_came`]. Ask after everything that was done, and every few
    /// hundredths of a second while the song plays. The runner takes them in this order.
    pub fn loops_to_run(&mut self) -> Vec<(u64, Ask)> {
        self.looks_ahead();
        std::mem::take(&mut self.players.to_run)
    }

    /// The loops that nobody wants any more, since this was last asked: each is over, or won't come. The runner takes them out of
    /// its line, or it would get longer and longer. For each it still says how that went.
    pub fn loops_let_go(&mut self) -> Vec<u64> {
        let Players { asked, line, .. } = &mut self.players;
        line.lets_go(|id| asked.iter().any(|asked| asked.id == id))
    }

    pub(super) fn looks_ahead(&mut self) {
        let starts = |act: &Act| matches!(act, Act::StartPlayer { .. });
        let waits = self.queue.values().any(|item| item.acts().any(starts));
        if self.players.is_idle() && !waits {
            self.players.asked.clear();
            return;
        }
        let (played, rate) = (self.played(), self.clock.rate());
        let is_soon = ((played - self.players.looked) as f64) < AGAIN * rate;
        if !self.players.is_stale && is_soon {
            return;
        }
        (self.players.is_stale, self.players.looked) = (false, played);
        let expected = self.loops_coming(played + (LOOKS * rate) as i64);
        // Those that somebody waits for stay too.
        let runs = self.players.runs.values().filter_map(Runs::waits);
        let starting = self.players.starting.values();
        let mut wanted: BTreeSet<u64> = runs.chain(starting.filter_map(|one| one.waits)).collect();
        for one in expected {
            let has = self.players.asked.iter().find(|asked| one.is(asked));
            let id = match (has, one.ask) {
                (Some(asked), _) => asked.id,
                (None, Some(ask)) => {
                    let early = (one.began.sample - played) as f64 >= EARLY * rate;
                    self.puts(one.player, one.n, one.round, early, ask)
                }
                (None, None) => continue,
            };
            wanted.insert(id);
        }
        self.players
            .asked
            .retain(|asked| wanted.contains(&asked.id));
    }

    /// Asks for one that couldn't be asked for in time.
    pub(super) fn asks(&mut self, player: Id, n: u64, round: Option<Round>, at: Place) -> u64 {
        let ask = self.ask_of(player, n, round, at);
        let ask = self.with_names(ask);
        self.puts(player, n, round, false, ask)
    }

    fn puts(&mut self, player: Id, n: u64, round: Option<Round>, early: bool, asks: Asks) -> u64 {
        let Asks { ask, called } = asks;
        self.players.last_id += 1;
        let id = self.players.last_id;
        self.players.asked.push(Asked {
            id,
            player,
            n,
            round,
            code: ask.code.clone(),
            called,
            early,
            went: None,
        });
        self.players.to_run.push((id, ask));
        let played = self.played();
        self.players.line.joins(id, player, early, played);
        id
    }

    /// It comes across this loop while it looks ahead.
    pub(super) fn expects(&mut self, player: Id, n: u64, round: Option<Round>, began: Place) {
        let of_it = self
            .players
            .expected
            .iter()
            .filter(|one| one.player == player);
        if of_it.count() >= MOST_AT_ONCE {
            return;
        }
        let ask = match self.asked_for(player, n, round) {
            Some(_) => None,
            None => {
                let long = long_of(self.sound(), player, round);
                let begins = begins(round, began);
                let tracks = self.shares_tracks(begins, long);
                let ask = self.ask_in(self.sound(), player, n, (begins, long), tracks);
                Some(self.with_names(ask))
            }
        };
        self.players.expected.push(Expected {
            player,
            n,
            round,
            began,
            code: self.code_of(player),
            ask,
        });
    }

    fn with_names(&self, ask: Ask) -> Asks {
        let called = match ask.to {
            To::Song => self.called(),
            To::Clip(_) | To::Setting => BTreeMap::new(),
        };
        Asks { ask, called }
    }

    /// Reading every track's notes is most of what an ask costs. Many players can have loops that begin and end together.
    fn shares_tracks(&mut self, begins: (i64, Ticks), long: Ticks) -> Tracks {
        let stretch = (begins.0, begins.1, long.0.min(TRACKS_FOR));
        let mut shared = self.players.shared.iter().flatten();
        if let Some((_, tracks)) = shared.find(|(one, _)| *one == stretch) {
            return tracks.clone();
        }
        let tracks = self.notes_of_tracks(self.sound(), begins, long);
        if let Some(shared) = &mut self.players.shared {
            shared.push((stretch, tracks.clone()));
        }
        tracks
    }

    pub(super) fn code_of(&self, player: Id) -> String {
        let code = self.sound().value(player, "code");
        let code = code.as_ref().and_then(Value::text);
        code.unwrap_or_default().into()
    }

    /// The loop that was asked for already, if its code is still the same.
    pub(super) fn asked_for(&self, player: Id, n: u64, round: Option<Round>) -> Option<u64> {
        let code = self.code_of(player);
        let mut all = self.players.asked.iter();
        let found = all.find(|asked| {
            (asked.player, asked.n, asked.round) == (player, n, round) && asked.code == code
        });
        found.map(|asked| asked.id)
    }

    /// What it's given for a loop that's first heard here.
    fn ask_of(&self, player: Id, n: u64, round: Option<Round>, at: Place) -> Ask {
        let (song, begins) = (self.sound(), begins(round, at));
        let long = long_of(song, player, round);
        let tracks = self.notes_of_tracks(song, begins, long);
        self.ask_in(song, player, n, (begins, long), tracks)
    }

    /// The same by any copy of the song. `begins` is where the loop does, by the running clock and in the song, and how long it is.
    fn ask_in(
        &self,
        song: &Records,
        player: Id,
        n: u64,
        (begins, long): ((i64, Ticks), Ticks),
        tracks: Tracks,
    ) -> Ask {
        let text = |id, field| {
            let value = song.value(id, field);
            value
                .as_ref()
                .and_then(Value::text)
                .unwrap_or_default()
                .to_string()
        };
        let to = match On::of(song, player) {
            Some(On::Setting(_)) => To::Setting,
            Some(On::Song) => To::Song,
            Some(On::Clip(clip)) => {
                let written = translator::notes(song, clip);
                To::Clip(written.map_or(vec![], |notes| given(&notes)))
            }
            None => To::Clip(vec![]),
        };
        let seed = song.value(player, "seed").and_then(|seed| seed.whole());
        Ask {
            to,
            code: text(player, "code"),
            seed: seed.unwrap_or(0) as u64,
            n,
            bar: self.time_map().bar_beat(begins.1).bar,
            beats: long.quarters(),
            key: text(Id::SONG, "key"),
            tracks,
        }
    }

    /// The next two loops of a player as this copy of the song has it, to see how they go before anybody hears it. If it doesn't
    /// run, they're its first two, where they'd begin if it was started now.
    pub fn loops_to_try(&self, song: &Records, player: Id) -> Vec<Ask> {
        let now = self.now();
        let runs = self.players.runs.get(&player);
        let n = runs.map_or(0, |runs| runs.n);
        let tries = |more: u64, begins, long| {
            let tracks = self.notes_of_tracks(song, begins, long);
            self.ask_in(song, player, n + 1 + more, (begins, long), tracks)
        };
        let clip = match On::of(song, player) {
            Some(On::Setting(_) | On::Song) => {
                let first = match runs {
                    None => now,
                    Some(_) => self.clock.place(self.next_fours(now.running)),
                };
                let (from, to) = self.fours_in_the_song(first.song);
                let begins = first.running.0 - (first.song.0 - from.0);
                let long = Ticks(to.0 - from.0);
                let (_, end) = self.fours_in_the_song(to);
                let second = (begins + long.0, to);
                return vec![
                    tries(0, (begins, from), long),
                    tries(1, second, Ticks(end.0 - to.0)),
                ];
            }
            Some(On::Clip(clip)) => Some(clip),
            None => None,
        };
        let long = long_of(song, player, None);
        let begins = match clip.and_then(|clip| self.round_at(clip, now.running)) {
            // It would begin in the loop that plays now.
            Some(round) if runs.is_none() => {
                let gone = now.running.0 - round.apart - round.from.0;
                (now.running.0 - gone, Ticks((now.song.0 - gone).max(0)))
            }
            Some(round) => {
                let next = Ticks(round.apart + round.from.0 + round.long.0);
                (next.0, self.clock.place(next).song)
            }
            None => {
                let at = clip.and_then(|clip| song.value(clip, "at")?.time());
                let at = at.unwrap_or_else(|| self.time_map().next(Line::Bar, now.song));
                (now.running.0 - now.song.0 + at.0, at)
            }
        };
        let each = [0, 1].map(|more| {
            let gone = more as i64 * long.0;
            tries(more, (begins.0 + gone, Ticks(begins.1.0 + gone)), long)
        });
        each.into()
    }

    /// The first loops of a player on a clip, counted from the clip's start, wherever the song is and whether or not it runs. A clip
    /// of the grid begins at the song's start. On the timeline it's as many whole loops as fit in the clip, or the one that's cut
    /// off. The other tracks have what's written on the timeline. Nothing if it isn't on a clip, or if the loop is too short.
    pub fn first_loops(&self, song: &Records, player: Id) -> Option<FirstLoops> {
        let Some(On::Clip(clip)) = On::of(song, player) else {
            return None;
        };
        let record = song.get(clip).filter(|_| !is_too_short(song, clip))?;
        let time = |field| record.get(field).and_then(Value::time);
        let long = time("loop")?;
        let into = time("from").map_or(0, |from| from.0.rem_euclid(long.0));
        let from = time("at").unwrap_or(Ticks(0));
        let first = from.0 - into;
        let whole = match time("for") {
            Some(lasts) => (lasts.0 + into) / long.0,
            None => MOST_FIRST,
        };
        let count = whole.clamp(1, MOST_FIRST);
        let end = first + count * long.0;
        let to = Ticks(time("for").map_or(end, |lasts| end.min(from.0 + lasts.0)));
        let map = crate::time_map(song);
        let asks = (0..count).map(|nth| {
            // In the grid it can have begun before the song.
            let at = Ticks((first + nth * long.0).max(0));
            let tracks = by_track(song, long, |_| Some((translator::Plays::Timeline, at)));
            let ask = self.ask_in(song, player, nth as u64 + 1, ((at.0, at), long), tracks);
            Ask {
                // Its own signatures count, also those that are only tried.
                bar: map.bar_beat(at).bar,
                ..ask
            }
        });
        Some(FirstLoops {
            clip,
            track: record.owner()?,
            from,
            to,
            asks: asks.collect(),
            first,
            long,
        })
    }

    /// What's written on each track from one place on, by the running clock and in the song, in the song's order.
    fn notes_of_tracks(
        &self,
        sound: &Records,
        (running, song): (i64, Ticks),
        long: Ticks,
    ) -> Tracks {
        by_track(sound, long, |track| match self.on_tracks.of(track) {
            OnTrack::Timeline => Some((translator::Plays::Timeline, song)),
            OnTrack::Nothing { .. } => None,
            OnTrack::Clip { clip, since, .. } => {
                let (clip, since) = (*clip, *since);
                Some((translator::Plays::Clip { clip, since }, Ticks(running)))
            }
        })
    }
}

/// What's written on each track for a loop of this length, in the song's order. `plays` says what a track plays and where in
/// that the loop begins, or that it plays nothing.
fn by_track(
    sound: &Records,
    long: Ticks,
    plays: impl Fn(Id) -> Option<(translator::Plays, Ticks)>,
) -> Tracks {
    let mut tracks: Vec<(f64, Id, String)> = sound
        .of(Kind::Track)
        .filter(|(id, _)| *id != Id::MAIN)
        .map(|(id, track)| {
            let order = track.get("order").and_then(Value::number);
            let name = sound.name(id).unwrap_or_default();
            (order.unwrap_or(0.0), id, name.to_string())
        })
        .collect();
    tracks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let notes = |track: Id| {
        let Some((plays, from)) = plays(track) else {
            return vec![];
        };
        let part = (from, Ticks(from.0 + long.0.min(TRACKS_FOR)));
        given(&translator::notes_between(sound, track, plays, part))
    };
    let each = tracks.into_iter();
    Arc::new(each.map(|(_, id, name)| (name, notes(id))).collect())
}

/// See [`Stage::first_loops`].
#[derive(Clone, Debug)]
pub struct FirstLoops {
    pub clip: Id,
    pub track: Id,
    /// Where the clip begins, and where the last of these loops ends.
    pub from: Ticks,
    pub to: Ticks,
    pub asks: Vec<Ask>,
    /// Where the first loop would begin. That's before the clip if that starts partway in its loop.
    first: i64,
    long: Ticks,
}

impl FirstLoops {
    /// What its track plays with what these loops gave, one after the other. Before the clip it's silent. A loop that gave no notes
    /// has what's written. A note ends with its loop, as when a clip goes round.
    pub fn notes(&self, song: &Records, gave: &[Gave]) -> Given {
        // From the song's start on, so that nothing before the clip rings into it.
        let from = self.first.min(0);
        let mut all = vec![];
        for (nth, gave) in gave.iter().enumerate() {
            let began = self.first + nth as i64 * self.long.0;
            let notes = match &gave.notes {
                Some(notes) => in_ticks(notes, self.long),
                None => translator::notes(song, self.clip).map_or(vec![], |notes| notes.to_vec()),
            };
            for note in notes {
                let long = Ticks(note.long.0.min(self.long.0 - note.at.0));
                let at = began + note.at.0;
                if at + long.0 > self.from.0 && at < self.to.0 {
                    let at = Ticks(at - from);
                    all.push(translator::Note { at, long, ..note });
                }
            }
        }
        all.sort_by_key(|note| (note.at, note.key));
        Given {
            clip: None,
            from: Ticks(from),
            long: Ticks(self.to.0 - from),
            begins: self.from,
            notes: all.into(),
        }
    }
}

impl Expected {
    fn is(&self, asked: &Asked) -> bool {
        (self.player, self.n, self.round) == (asked.player, asked.n, asked.round)
            && self.code == asked.code
    }
}

impl Runs {
    /// The loop it waits for, partway through it.
    fn waits(&self) -> Option<u64> {
        match self.now.as_ref()?.is {
            super::Is::Waits { id, .. } => Some(id),
            _ => None,
        }
    }
}
