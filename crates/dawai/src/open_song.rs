//! The song that's open: the stage has it, the translator puts what's sounding in the engine's words, and a player plays
//! that. They're here together, in one struct with a method for each thing that can be asked, and nothing else changes
//! any of them.
use crate::Render;
use engine::{Player, Ready, Remote, Start, Why};
use link::Someone;
use song::{By, Fact, Id, Kind, Song, Step, Value};
use stage::{Ask, Asked, Cancelled, Landed, Refused, Stage};
use time::{BarBeat, Ticks, TimeMap};
use translator::{Playing, Recordings, Translator, song_id};

#[cfg(test)]
mod tests;

/// The id of the person at this Mac.
pub const YOU: &str = "p1";

/// Samples a second, until a sound device says otherwise.
pub const RATE: u32 = 48_000;

/// What makes the song's clock go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// Nothing yet: there's no sound device. So it can't play.
    Nothing,
    /// [`OpenSong::go_on`], as fast as whoever calls it likes.
    Steps,
}

/// See the top of this file.
pub struct OpenSong {
    stage: Stage,
    /// For the copy that's sounding, so it follows `stage.sound()` and is told everything that lands.
    translator: Translator,
    recordings: Recordings,
    moves: Moves,
    /// How many samples the stage's clock has gone on. It stands still while paused.
    played: i64,
    /// Goes up with every play, pause and jump.
    turn: u64,
    /// Something landed since it started playing, and what plays was made before that.
    unheard: bool,
    heard: Option<Heard>,
    people: Vec<Someone>,
}

/// What's playing, or still ringing after a pause, and what of the song it was made from.
struct Heard {
    player: Player,
    remote: Remote,
    /// The bars and tempos in it.
    time: TimeMap,
    /// The clips on the timeline in it, and from where to where.
    clips: Vec<(Id, Ticks, Ticks)>,
    off: Vec<Off>,
}

/// A node that was switched off while playing, because it went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    /// The node, or its track if the translator had added the node itself.
    pub node: Id,
    pub why: Why,
}

/// Where the song is, and what plays there.
#[derive(Clone, Debug, PartialEq)]
pub struct Sounding {
    pub is_playing: bool,
    pub at: Ticks,
    pub place: BarBeat,
    /// The clips that play here, muted or not. None while it's paused.
    pub clips: Vec<Id>,
}

/// What can be known of how it goes. What's `None` isn't known, because only a sound device can tell.
#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    /// Whether the song is on the disk. Nothing saves it yet (#60), so it's gone when dawai stops.
    pub is_saved: bool,
    /// Nodes that are switched off since it last started playing, because they went wrong.
    pub off: Vec<Off>,
    pub dropouts: Option<u64>,
    /// The longest time the device had to wait for sound, as a part of what's allowed.
    pub longest_wait: Option<f64>,
    /// How often memory was reserved on the audio thread.
    pub memory_reserved: Option<u64>,
}

impl OpenSong {
    /// The song comes from whoever starts it: a new one, one for a test, and later one that's opened. No recording is
    /// loaded yet.
    pub fn new(song: Song, moves: Moves) -> OpenSong {
        OpenSong {
            stage: Stage::new(song, RATE.into()),
            translator: Translator::default(),
            recordings: Recordings::default(),
            moves,
            played: 0,
            turn: 1,
            unheard: false,
            heard: None,
            // Until people are kept with the song (#60), it starts with one: whoever is at this Mac.
            people: vec![Someone {
                id: YOU.into(),
                name: "You".into(),
                is_person: true,
            }],
        }
    }

    /// Someone works on it from now on, such as an agent that makes its first call. With an id that's there already, it
    /// only gives them this name.
    pub fn joins(&mut self, who: Someone) {
        match self.people.iter_mut().find(|one| one.id == who.id) {
            Some(one) => *one = who,
            None => self.people.push(who),
        }
    }

    /// For looking at the song, the copy that's sounding and what's waiting.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    // What changes the song. Each can make something land, and `has_landed` has to be told of all of it.

    /// For what the song has to count while steps are made, as [`Stage::make_steps`].
    pub fn make_steps<T>(&mut self, make: impl FnOnce(&mut Song) -> T) -> T {
        self.stage.make_steps(make)
    }

    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        let asked = self.stage.edit(steps, ask)?;
        let landed = asked.as_ref().and_then(|asked| asked.landed.as_ref());
        self.has_landed(landed);
        Ok(asked)
    }

    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        let asked = self.stage.undo(number, ask)?;
        self.has_landed(asked.landed.as_ref());
        Ok(asked)
    }

    /// Takes back something that's still waiting.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        let cancelled = self.stage.cancel(number, by)?;
        self.has_landed(cancelled.landed.as_ref());
        Ok(cancelled)
    }

    /// A recording can be heard from now on. `file` is what its sample has in `file`, and `sound` is left and right.
    pub fn loaded(&mut self, file: &str, rate: u32, sound: Vec<[f32; 2]>) -> Option<Landed> {
        self.recordings.add(file, rate, sound);
        let landed = self.stage.loaded(file);
        self.has_landed(landed.as_ref());
        landed
    }

    /// The copy that's sounding has changed, whatever made it do so. Everything that lands comes through here, or the
    /// translator would go on with what it knew.
    ///
    /// **This is where a new plan is handed to the player,** once one can be taken over while it plays (#97). Until then
    /// what lands is heard from the next time the song starts, jumps or is rendered. And until then a new tempo moves the
    /// stage's bars at once, while the sound keeps the old one. So while it plays, where the song is comes from the
    /// player, and never from the stage.
    ///
    /// What #97 needs here: the plan's moment, which is `landed.at.sample` less the stage's sample when the player was
    /// made. `go_on` then has to land things one place at a time, so that each plan is the song as it was there. And what
    /// `Heard` keeps of the plan changes at that moment too.
    ///
    /// One change comes with nothing landing: a recording that's loaded when no edit waited for it, such as one that was in
    /// the song from the start. [`loaded`](Self::loaded) then has `None` here, and still the plan changes, from silent to
    /// heard. So #97 has to hand over a plan for that as well.
    fn has_landed(&mut self, landed: Option<&Landed>) {
        if let Some(landed) = landed {
            self.translator.changed(self.stage.sound(), &landed.facts);
            self.unheard |= self.stage.is_playing() && landed.facts.iter().any(can_be_heard);
        }
    }

    // What plays it.

    /// Plays from where the song is.
    pub fn play(&mut self) -> Result<(), String> {
        if self.moves == Moves::Nothing {
            let why = "it can't play: there's no sound device, and nothing else moves its clock";
            return Err(why.into());
        }
        if !self.stage.is_playing() {
            let at = self.stage.now().song;
            self.start(at)?;
            // The player starts right on the tick, so the stage does too, and not a part of a tick before it.
            self.stage.jump(at);
            self.stage.play();
            self.turn += 1;
        }
        Ok(())
    }

    /// The song stands still. What still rings goes on.
    pub fn pause(&mut self) -> Result<(), String> {
        if let Some(heard) = self.heard.as_mut().filter(|_| self.stage.is_playing()) {
            let at = heard.remote.place().at;
            heard.remote.stop()?;
            self.stage.pause();
            self.turn += 1;
            // They're only apart if a new tempo has landed. What was heard is what's true.
            if at != self.stage.now().song {
                self.stage.jump(at);
            }
        }
        Ok(())
    }

    /// Goes to another place in the song. What was playing stops at once.
    pub fn jump(&mut self, to: Ticks) -> Result<(), String> {
        if to < Ticks(0) {
            return Err("the song has nothing before its start".into());
        }
        if to > Ticks(song::LONGEST) {
            return Err("no song is that long".into());
        }
        if self.stage.is_playing() {
            self.start(to)?;
        }
        self.stage.jump(to);
        self.turn += 1;
        Ok(())
    }

    /// Plays on by so many samples and hands over the sound in pieces, or what still rings while it's paused. Says what
    /// landed.
    pub fn go_on(
        &mut self,
        samples: usize,
        mut take: impl FnMut(&[[f32; 2]]),
    ) -> Result<Vec<Landed>, String> {
        if self.moves != Moves::Steps {
            return Err("the clock isn't moved in steps here".into());
        }
        let mut landed = vec![];
        if self.stage.is_playing() {
            self.played += samples as i64;
            // Before it's played, so that a new plan can be handed over in time.
            landed = self.stage.play_to(self.played);
            for landed in &landed {
                self.has_landed(Some(landed));
            }
        }
        let mut piece = [[0.0; 2]; 512];
        let mut left = samples;
        while left > 0 {
            let much = left.min(piece.len());
            // Without a player it stays silent.
            if let Some(heard) = &mut self.heard {
                heard.player.fill(&mut piece[..much]);
            }
            take(&piece[..much]);
            left -= much;
        }
        Ok(landed)
    }

    /// A new player, with everything that has landed so far. It begins right with the song: what nodes delay is left off,
    /// as in a render.
    fn start(&mut self, at: Ticks) -> Result<(), String> {
        let plan = self.plan()?;
        let time = plan.time.clone();
        let (mut player, remote) = Player::new(Ready::new(plan, RATE)?, Start::at(at))?;
        player.fill(&mut vec![[0.0; 2]; player.late()]);
        self.heard = Some(Heard {
            player,
            remote,
            time,
            clips: self.timeline(),
            off: vec![],
        });
        self.unheard = false;
        Ok(())
    }

    /// All of it from the start, to be played or written to a file by whoever asks, on any thread. It touches nothing
    /// that's playing. It's the copy that's sounding: what's still waiting to land isn't in it.
    pub fn to_render(&mut self) -> Result<Render, String> {
        let last = self.timeline().into_iter().map(|(_, _, end)| end).max();
        Ok(Render::new(self.plan()?, last.unwrap_or_default()))
    }

    fn plan(&mut self) -> Result<engine::Plan, String> {
        // Every track plays the timeline until clips of the grid can be launched.
        let playing = Playing::new();
        (self.translator).plan(self.stage.sound(), &playing, &self.recordings)
    }

    /// The clips that have a place on the timeline, and from where to where.
    fn timeline(&self) -> Vec<(Id, Ticks, Ticks)> {
        let clips = self.stage.sound().of(Kind::Clip);
        let place = clips.filter_map(|(id, clip)| {
            let time = |field| clip.get(field).and_then(Value::time);
            let from = time("at")?;
            Some((id, from, Ticks(from.0 + time("for")?.0)))
        });
        place.collect()
    }

    // What can be asked.

    /// What's sounding now.
    pub fn sounding(&self) -> Sounding {
        let is_playing = self.stage.is_playing();
        let (at, time, clips) = match self.heard.as_ref().filter(|_| is_playing) {
            Some(heard) => (heard.remote.place().at, &heard.time, &heard.clips[..]),
            None => (self.stage.now().song, self.stage.time_map(), &[][..]),
        };
        let here = |clip: &&(Id, Ticks, Ticks)| (clip.1..clip.2).contains(&at);
        Sounding {
            is_playing,
            at,
            place: time.bar_beat(at),
            clips: clips.iter().filter(here).map(|clip| clip.0).collect(),
        }
    }

    /// Whether nothing waits any more, so that the copy that's sounding is the song.
    pub fn has_everything_landed(&self) -> bool {
        self.stage.waiting().is_empty()
    }

    pub fn how_are_you(&mut self) -> Health {
        let off = self.heard.as_mut().map(|heard| {
            let new = std::iter::from_fn(|| heard.remote.failed());
            heard.off.extend(new.map(Off::from));
            heard.off.clone()
        });
        Health {
            is_saved: false,
            off: off.unwrap_or_default(),
            dropouts: None,
            longest_wait: None,
            memory_reserved: None,
        }
    }
}

/// What a window needs.
impl link::Dawai for OpenSong {
    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn new_id(&mut self, kind: Kind) -> Id {
        self.make_steps(|song| song.new_id(kind))
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.undo(number, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.cancel(number, by)
    }

    fn play(&mut self) -> Result<(), String> {
        self.play()
    }

    fn pause(&mut self) -> Result<(), String> {
        self.pause()
    }

    fn jump(&mut self, to: Ticks) -> Result<(), String> {
        self.jump(to)
    }

    fn playback(&self) -> link::Playback {
        let now = self.sounding();
        link::Playback {
            is_playing: now.is_playing,
            turn: self.turn,
            at: now.at,
            running: self.stage.now().running,
            unheard: self.unheard,
        }
    }

    fn people(&self) -> &[Someone] {
        &self.people
    }
}

/// Whether it can make a difference to the sound. A name or a colour can't.
fn can_be_heard(fact: &Fact) -> bool {
    let silent = [Kind::Song, Kind::Section, Kind::Row].contains(&fact.id().kind());
    let words = |field: &str| ["name", "colour"].contains(&field);
    !(silent || matches!(fact, Fact::Set { field, .. } if words(&field.to_string())))
}

impl From<engine::Failed> for Off {
    fn from(failed: engine::Failed) -> Off {
        Off {
            node: song_id(failed.node),
            why: failed.why,
        }
    }
}
