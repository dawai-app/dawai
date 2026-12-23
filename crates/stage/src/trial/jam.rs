//! A stage that's really played, with launching and players stood in for, the log written beside it, and the judge.
use super::heard::{Heard, State, notes_of, part, ticks, timeline};
use super::keep::{Answer, No, Odd, Wish, work_out};
use super::log::*;
use super::steps::{Keeps, steps};
use crate::clock::Clock;
use crate::*;
use song::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use time::Ticks;

pub const RATE: f64 = 48_000.0;

pub fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

pub fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

#[derive(Clone, Copy, Debug)]
pub enum Cue {
    Launch(Id),
    Stop,
    Back,
}

pub struct Jam {
    pub stage: Stage,
    pub log: Vec<Entry>,
    plays: BTreeMap<Id, Plays>,
    given: BTreeMap<Id, Arc<Given>>,
    /// The tracks with a player running.
    pub players: BTreeSet<Id>,
    cues: BTreeMap<u64, Vec<(Id, Cue)>>,
    /// As it was after the last thing that was logged.
    clock: Clock,
    pub judge: Judge,
    made_up: u64,
    /// Everything that landed, for the real engine to play afterwards.
    pub tape: Vec<Moment>,
    /// The tracks that the landing that's being looked at makes begin afresh.
    afresh: Vec<Id>,
}

/// What there is to play from one sample on.
#[derive(Clone)]
pub struct Moment {
    pub at: Place,
    pub sound: Records,
    pub plays: BTreeMap<Id, Plays>,
    pub afresh: Vec<Id>,
}

impl Jam {
    pub fn new(song: Song, odd: Odd) -> Jam {
        let stage = Stage::new(song, RATE);
        Jam {
            clock: stage.clock.clone(),
            stage,
            log: vec![],
            plays: BTreeMap::new(),
            given: BTreeMap::new(),
            players: BTreeSet::new(),
            cues: BTreeMap::new(),
            judge: Judge {
                partway: odd.partway,
                carry: odd.carry,
                ..Judge::default()
            },
            made_up: 0,
            tape: vec![],
            afresh: vec![],
        }
    }

    fn note(&mut self, at: Place, what: What) {
        self.log.push(Entry { at, what });
    }

    fn landed(&mut self, landed: Option<Landed>) {
        let Some(landed) = landed else { return };
        self.judge.changed();
        let of_time = |f: &Fact| matches!(f.id().kind(), Kind::Tempo | Kind::Signature);
        let of_time = landed.facts.iter().any(of_time);
        if !landed.facts.is_empty() {
            self.note(landed.at, What::Landed(landed.facts));
        }
        if of_time {
            self.course(landed.at, false);
        }
        for cue in landed.cues {
            for (track, cue) in self.cues.remove(&cue).unwrap_or_default() {
                let now = match cue {
                    Cue::Launch(clip) => Plays::Clip(clip, landed.at.running.0),
                    Cue::Stop => Plays::Nothing,
                    Cue::Back => Plays::Song,
                };
                self.plays_now(landed.at, track, now);
            }
        }
        let moment = Moment {
            at: landed.at,
            sound: self.stage.sound().clone(),
            plays: self.plays.clone(),
            afresh: std::mem::take(&mut self.afresh),
        };
        // What lands together is one moment.
        match self.tape.last_mut() {
            Some(last) if last.at.sample == moment.at.sample => {
                let afresh = std::mem::take(&mut last.afresh);
                *last = moment;
                last.afresh.extend(afresh);
            }
            _ => self.tape.push(moment),
        }
    }

    fn plays_now(&mut self, at: Place, track: Id, now: Plays) {
        let was = self.plays.get(&track).copied().unwrap_or(Plays::Song);
        if was == now {
            return;
        }
        self.plays.insert(track, now);
        self.afresh.push(track);
        self.note(at, What::Plays { track, was, now });
        let grid = match now {
            Plays::Clip(clip, began) => Some((clip, Ticks(began))),
            _ => None,
        };
        self.stage.plays_from_grid(track, grid);
    }

    fn course(&mut self, at: Place, jumped: bool) {
        let now = self.stage.clock.clone();
        let was = std::mem::replace(&mut self.clock, now.clone());
        self.note(at, What::Course { was, now, jumped });
    }

    pub fn play(&mut self) {
        if !self.stage.is_playing() {
            self.stage.play();
            self.judge.resumed = true;
            self.note(self.stage.now(), What::Resumed);
        }
    }

    pub fn pause(&mut self) {
        self.stage.pause();
    }

    pub fn jump(&mut self, to: Ticks) {
        self.stage.jump(to);
        self.judge.jumped = true;
        self.course(self.stage.now(), true);
    }

    pub fn go_round(&mut self, round: Option<(Ticks, Ticks)>) {
        self.stage.go_round(round);
        self.course(self.stage.now(), false);
    }

    pub fn cue(&mut self, what: Vec<(Id, Cue)>, ask: Ask) {
        let about: Vec<Id> = what.iter().map(|(track, _)| *track).collect();
        let Ok(asked) = self.stage.cue("cue", &about, ask) else {
            return;
        };
        self.cues.insert(asked.number, what);
        self.landed(asked.landed);
    }

    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Option<u64> {
        let asked = self.stage.edit(steps, ask).ok()??;
        self.landed(asked.landed);
        Some(asked.number)
    }

    pub fn undo(&mut self, number: u64, ask: Ask) {
        if let Ok(asked) = self.stage.undo(number, ask) {
            self.landed(asked.landed);
        }
    }

    pub fn cancel(&mut self, number: u64, by: By) {
        if let Ok(done) = self.stage.cancel(number, by) {
            self.cues.remove(&number);
            self.landed(done.landed);
        }
    }

    /// Plays this many ticks, one at a time, with the judge listening.
    pub fn go(&mut self, much: i64) {
        for _ in 0..much {
            if !self.stage.is_playing() {
                return;
            }
            let here = self.stage.now();
            let next = self.stage.clock.place(Ticks(here.running.0 + 1));
            for landed in self.stage.play_to(next.sample) {
                assert_eq!(landed.at.running, here.running);
                self.landed(Some(landed));
            }
            assert_eq!(self.stage.now().running.0, here.running.0 + 1);
            self.players(here);
            let judge = &mut self.judge;
            judge.tick(here, self.stage.sound(), &self.plays, &self.given);
        }
    }

    /// Plays without the judge. Players still get their turn, four bars at a time.
    pub fn far(&mut self, much: i64) {
        let end = self.stage.now().running.0 + much;
        while self.stage.now().running.0 < end {
            let here = self.stage.now();
            let next = (here.running.0 + 3840).min(end);
            self.players(here);
            let to = self.stage.clock.place(Ticks(next)).sample;
            for landed in self.stage.play_to(to) {
                self.landed(Some(landed));
            }
        }
    }

    /// Gives each player's notes for the loop that begins here, and takes them away once that's over.
    fn players(&mut self, here: Place) {
        let r = here.running.0;
        let tracks: Vec<Id> = self
            .players
            .iter()
            .chain(self.given.keys())
            .copied()
            .collect();
        for track in tracks.into_iter().collect::<BTreeSet<_>>() {
            let now = playing(self.stage.sound(), &self.plays, track, r, here.song.0);
            let begins = now.filter(|(_, zero, long)| (r - zero).rem_euclid(*long) == 0);
            let was = self.given.get(&track).cloned();
            let new = match begins {
                Some((clip, _, long)) if self.players.contains(&track) => {
                    self.made_up += 1;
                    let n = self.made_up;
                    // One loop in five it's late, and what's written plays.
                    (n % 5 != 0).then(|| Arc::new(self.some_notes(clip, r, long, n)))
                }
                _ => was.clone().filter(|g| {
                    self.players.contains(&track)
                        && now.is_some_and(|(clip, zero, long)| {
                            let from = r - (r - zero).rem_euclid(long);
                            (g.clip, g.from, g.long) == (clip, from, long)
                        })
                }),
            };
            let same = match (&was, &new) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if !same {
                match &new {
                    Some(new) => drop(self.given.insert(track, new.clone())),
                    None => drop(self.given.remove(&track)),
                }
                let what = What::Given {
                    track,
                    was,
                    now: new,
                };
                self.note(here, what);
            }
        }
    }

    /// The players go with the part of a cut clip that's playing now, with this loop's notes. In dawai the edit says so
    /// itself, by the player's `on`. Here a player only knows its track, so it's put right once the edit has landed.
    pub fn players_go_along(&mut self) {
        let here = self.stage.now();
        let r = here.running.0;
        for (track, was) in self.given.clone() {
            let now = playing(self.stage.sound(), &self.plays, track, r, here.song.0);
            let Some((clip, zero, long)) = now else {
                continue;
            };
            let from = r - (r - zero).rem_euclid(long);
            if was.clip == clip || (was.from, was.long) != (from, long) {
                continue;
            }
            let notes = was.notes.clone();
            let now = Arc::new(Given {
                clip,
                from,
                long,
                notes,
            });
            self.given.insert(track, now.clone());
            let (was, now) = (Some(was), Some(now));
            self.note(here, What::Given { track, was, now });
        }
    }

    fn some_notes(&self, clip: Id, from: i64, long: i64, n: u64) -> Given {
        let made_up = |k: u64| Id::new(Kind::Note, (1 << 40) + n * 1000 + k);
        let step = 240.min(long);
        let note = |k: i64| N {
            id: made_up(k as u64),
            at: k * step,
            len: 100 + (n as i64 * 37 + k * 91) % 500,
            pitch: 70 + (n as i64 + k) % 11,
            vel: 1 + (n as i64 * 13 + k) % 127,
        };
        Given {
            clip,
            from,
            long,
            notes: Arc::new((0..long / step).map(note).collect()),
        }
    }

    pub fn state(&self) -> State {
        State {
            sound: self.stage.sound().clone(),
            clock: self.stage.clock.clone(),
            plays: self.plays.clone(),
            given: self.given.clone(),
        }
    }

    pub fn work_out(&self, wish: &Wish, odd: Odd) -> Result<Answer, No> {
        self.work_out_on(self.stage.song().records(), wish, odd)
    }

    pub fn work_out_on(&self, song: &Records, wish: &Wish, odd: Odd) -> Result<Answer, No> {
        work_out(
            &self.log,
            self.state(),
            self.stage.now(),
            RATE,
            song,
            wish,
            odd,
        )
    }

    pub fn press(&mut self, answer: &Answer) -> u64 {
        self.press_so(answer, Keeps::First);
        let last = self.stage.song().since(0).next_back();
        last.unwrap().number
    }

    pub fn press_so(&mut self, answer: &Answer, keeps: Keeps) {
        let records = self.stage.song().records().clone();
        let steps = self
            .stage
            .make_steps(|song| steps(song, &records, answer, keeps));
        let asked = self.stage.edit(steps, Ask::person(by("anna"))).unwrap();
        self.landed(asked.unwrap().landed);
    }
}

/// The clip a track plays at a tick, where its loop would have been at 0, and how long that is.
fn playing(
    sound: &Records,
    plays: &BTreeMap<Id, Plays>,
    track: Id,
    r: i64,
    song: i64,
) -> Option<(Id, i64, i64)> {
    match plays.get(&track).unwrap_or(&Plays::Song) {
        Plays::Nothing => None,
        Plays::Clip(clip, began) => {
            let record = sound.get(*clip)?;
            if record.owner() != Some(track) {
                return None;
            }
            Some((
                *clip,
                began - ticks(record, "from")?,
                ticks(record, "loop")?,
            ))
        }
        Plays::Song => {
            let clips = timeline(sound, track);
            let clip = clips
                .iter()
                .find(|c| c.at <= song && song < c.at + c.much)?;
            Some((clip.id, r - song + clip.at - clip.into, clip.long))
        }
    }
}

/// Listens tick by tick. Which notes are written as held right now is looked up at every tick, so nothing is worked out
/// ahead or looked back at.
#[derive(Default)]
pub struct Judge {
    pub partway: bool,
    pub carry: bool,
    /// Which note it is goes by the song's place even for a clip of the grid.
    pub by_song_place: bool,
    pub jumped: bool,
    pub resumed: bool,
    tracks: BTreeMap<Id, Listening>,
    song: i64,
    /// Notes and timelines, until something lands.
    notes: HashMap<Id, Vec<N>>,
    lines: HashMap<Id, Vec<(Id, i64, i64, i64)>>,
}

#[derive(Default)]
struct Listening {
    plays: Option<Plays>,
    /// When it began as written, and its pitch. And where it is in `heard`.
    on: Vec<((i64, i64), usize)>,
    heard: Vec<Heard>,
    /// The ticks at which it began or stopped just following the timeline.
    follows: Vec<(i64, bool)>,
}

impl Judge {
    pub fn changed(&mut self) {
        self.notes.clear();
        self.lines.clear();
    }

    fn tick(
        &mut self,
        here: Place,
        sound: &Records,
        plays: &BTreeMap<Id, Plays>,
        given: &BTreeMap<Id, Arc<Given>>,
    ) {
        let (r, song) = (here.running.0, here.song.0);
        let jumped = std::mem::take(&mut self.jumped) || song != self.song + 1;
        let resumed = std::mem::take(&mut self.resumed);
        self.song = song;
        for (track, _) in sound.of(Kind::Track) {
            let now = plays.get(&track).copied().unwrap_or(Plays::Song);
            let listening = self.tracks.entry(track).or_default();
            let changed = listening.plays.replace(now) != Some(now);
            let mut fresh = changed || (now == Plays::Song && jumped);
            let mut next = false;
            let what = match now {
                Plays::Song => {
                    let line = self.lines.entry(track).or_insert_with(|| {
                        let clips = timeline(sound, track).into_iter();
                        let clips = clips.map(|c| (c.id, c.at, c.at + c.much, c.long));
                        clips.collect()
                    });
                    let clip = line.iter().find(|c| c.1 <= song && song < c.2);
                    next |= clip.is_some_and(|c| c.1 == song);
                    clip.map(|c| {
                        let into = ticks(sound.get(c.0).unwrap(), "from").unwrap();
                        (c.0, song - c.1 + into, c.3)
                    })
                }
                _ => playing(sound, plays, track, r, song)
                    .map(|(id, zero, long)| (id, r - zero, long)),
            };
            let given = given.get(&track);
            let follows = now == Plays::Song && given.is_none();
            if listening
                .follows
                .last()
                .is_none_or(|(_, last)| *last != follows)
            {
                listening.follows.push((r, follows));
            }
            // Every note that's written as held at this tick.
            let mut wanted = vec![];
            if let Some((clip, into, long)) = what {
                let (into, own) = match given {
                    Some(given) => (r - given.from, &*given.notes),
                    None => {
                        let notes = self.notes.entry(clip);
                        let notes = notes.or_insert_with(|| notes_of(sound, clip));
                        (into.rem_euclid(long), &*notes)
                    }
                };
                for n in own.iter().filter(|n| n.at < long) {
                    if n.at <= into && into < (n.at + n.len).min(long) {
                        let from = if self.by_song_place { song } else { r };
                        wanted.push(((from - (into - n.at), n.pitch), n.vel, into - n.at));
                    }
                }
            }
            let sounds = |on: &[((i64, i64), usize)], key| on.iter().any(|(k, _)| *k == key);
            if resumed
                && wanted
                    .iter()
                    .any(|w| w.2 > 0 && !sounds(&listening.on, w.0))
            {
                fresh = true;
            }
            fresh |= next && !self.carry;
            let heard = &mut listening.heard;
            listening.on.retain(|(key, n)| {
                let stays = !fresh && wanted.iter().any(|w| w.0 == *key);
                heard[*n].end = if stays { r + 1 } else { r };
                stays
            });
            for (key, vel, since) in wanted {
                let begins = fresh || next || since == 0 || self.partway;
                if begins && !sounds(&listening.on, key) {
                    listening.on.push((key, heard.len()));
                    heard.push(Heard {
                        start: r,
                        end: r + 1,
                        pitch: key.1,
                        vel,
                        since,
                    });
                }
            }
        }
        // A track that has gone is silent.
        for (track, listening) in &mut self.tracks {
            if sound.get(*track).is_none() {
                listening.on.clear();
                listening.plays = None;
            }
        }
    }

    /// What sounded on a track between two running ticks.
    pub fn part(&self, track: Id, from: i64, to: i64) -> Vec<Heard> {
        let heard = self.tracks.get(&track).map_or(&[][..], |t| &t.heard);
        part(heard, from, to)
    }

    /// Whether it did nothing but follow the timeline between two running ticks.
    pub fn followed(&self, track: Id, from: i64, to: i64) -> bool {
        let Some(track) = self.tracks.get(&track) else {
            return true;
        };
        let n = track.follows.partition_point(|(r, _)| *r <= from);
        let then = track.follows[n.saturating_sub(1)..].iter();
        then.take_while(|(r, _)| *r < to)
            .all(|(_, follows)| *follows)
    }
}

/// What a track's timeline plays from one place to another, if playing begins there: the judge on a song by itself.
pub fn play_back(song: &Records, track: Id, (from, to): (i64, i64), carry: bool) -> Vec<Heard> {
    let mut judge = Judge {
        carry,
        jumped: true,
        ..Judge::default()
    };
    // Only this track.
    let nothing: BTreeMap<Id, Plays> = song
        .of(Kind::Track)
        .filter(|(id, _)| *id != track)
        .map(|(id, _)| (id, Plays::Nothing))
        .collect();
    for at in from..to {
        let here = Place {
            running: Ticks(at),
            song: Ticks(at),
            sample: 0,
        };
        judge.tick(here, song, &nothing, &BTreeMap::new());
    }
    judge.part(track, from, to)
}
