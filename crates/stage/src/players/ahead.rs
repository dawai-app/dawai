//! Which loops begin soon, and what their players are given. The stage looks by playing on a little and taking all of it back, so
//! what waits to land is in it: a jump, a launch, a start, or new code.
use super::{Asked, EARLY, Players, Round, Runs};
use crate::{Act, OnTrack, Place, Stage};
use players::{Ask, Note, To};
use song::{Id, Kind, Value};
use std::collections::BTreeSet;
use time::Ticks;

/// How far it looks, in seconds. It looks again after `AGAIN`, so what counts is always seen more than `EARLY` ahead.
const LOOKS: f64 = 0.7;
const AGAIN: f64 = 0.1;
/// The most loops of one player that are asked for at once. At a fast tempo short ones come in hundreds.
const MOST_AT_ONCE: usize = 32;

/// A loop it came across while it looked.
#[derive(Clone, Debug)]
pub(crate) struct Expected {
    player: Id,
    n: u64,
    round: Option<Round>,
    began: Place,
    code: String,
    /// Nothing if it was asked for before.
    ask: Option<Ask>,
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
        self.puts(player, n, round, false, ask)
    }

    fn puts(&mut self, player: Id, n: u64, round: Option<Round>, early: bool, ask: Ask) -> u64 {
        self.players.last_id += 1;
        let id = self.players.last_id;
        self.players.asked.push(Asked {
            id,
            player,
            n,
            round,
            code: ask.code.clone(),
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
            None => Some(self.ask_of(player, n, round, began)),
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

    /// What it's given for a loop that's first heard here. Without a round its clip isn't playing, and it's as if it began here.
    fn ask_of(&self, player: Id, n: u64, round: Option<Round>, at: Place) -> Ask {
        let sound = self.sound();
        let clip = self.clip_of(player);
        let long = clip.and_then(|clip| sound.value(clip, "loop")?.time());
        let long = long.unwrap_or(Ticks(time::TICKS_PER_QUARTER));
        // How far into it that is.
        let gone = round.map_or(0, |round| at.running.0 - round.apart - round.from.0);
        let begins = Ticks((at.song.0 - gone).max(0));
        let whole = |field| sound.value(player, field).and_then(|value| value.whole());
        let key = sound.value(Id::SONG, "key");
        let key = key.as_ref().and_then(Value::text);
        Ask {
            to: To::Clip(
                clip.and_then(|clip| translator::notes(sound, clip))
                    .map_or(vec![], |notes| given(&notes)),
            ),
            code: self.code_of(player),
            seed: whole("seed").unwrap_or(0) as u64,
            n,
            bar: self.time_map().bar_beat(begins).bar,
            beats: long.quarters(),
            key: key.unwrap_or_default().into(),
            tracks: self.notes_of_tracks((at.running.0 - gone, begins), long),
        }
    }

    /// What's written on each track from one place on, by the running clock and in the song, in the song's order.
    fn notes_of_tracks(
        &self,
        (running, song): (i64, Ticks),
        long: Ticks,
    ) -> Vec<(String, Vec<Note>)> {
        let sound = self.sound();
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
            let (plays, from) = match self.on_tracks.of(track) {
                OnTrack::Timeline => (translator::Plays::Timeline, song.0),
                OnTrack::Nothing { .. } => return vec![],
                OnTrack::Clip { clip, since, .. } => {
                    let (clip, since) = (*clip, *since);
                    (translator::Plays::Clip { clip, since }, running)
                }
            };
            let part = (Ticks(from), Ticks(from + long.0.min(TRACKS_FOR)));
            given(&translator::notes_between(sound, track, plays, part))
        };
        let each = tracks.into_iter();
        each.map(|(_, id, name)| (name, notes(id))).collect()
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
