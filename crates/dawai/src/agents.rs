//! Lets agents in, and does for the tools what they need of the song.
use crate::folder::Folder;
use crate::open_song::tries::why;
use crate::recordings::State;
use crate::shelf::Ready;
use crate::{OpenSong, Owner, Render, Rendering, What};
use song::{By, Id, Records, Song, Step, Who};
use stage::{Act, Ask, Asked, Cancelled, Refused, Stage, ToRun};
use std::io;
use std::net::TcpListener;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use time::Ticks;
use tools::{
    Agents, BroughtIn, Closing, Door, Exporter, Exporting, Failed, Find, Key, Listens, NotHere,
    Other, OtherSong, Playback, Push, Recorder, Recording, Saved, Seen, Someone, Songs, Sound,
    ToHear, Tried, TriedLoops, Within,
};

/// The key in the address. It stays the same, so that an agent's app has to be told only once.
pub const KEY: &str = "agents-key";
/// Every agent that ever connected, by its id and names.
pub const AGENTS: &str = "agents.json";
/// What agents call whoever is at this Mac.
const THE_PERSON: &str = "the person";

/// Starts letting agents in. Gives what had to be put right first, to tell whoever started dawai. An error is the reason
/// why there are no agents now.
pub fn open(folder: &Folder, listener: TcpListener, owner: Owner) -> Result<Vec<String>, String> {
    let couldnt = |what: &str, e: io::Error| format!("it couldn't {what}: {e}");
    let mut said = vec![];

    let kept = folder.keeps(KEY);
    let saved = kept
        .read()
        .map_err(|e| couldnt("read the key for agents", e))?;
    let is_there = saved.is_some();
    let text = saved.and_then(|saved| String::from_utf8(saved).ok());
    let mut is_new = false;
    let key = match text.as_deref().and_then(Key::saved) {
        Some(key) => key,
        None => {
            if is_there {
                is_new = true;
                said.push(
                    "the key for agents was damaged, so there's a new one. Connect them again."
                        .into(),
                );
            }
            let key = Key::new().map_err(|e| couldnt("make a key for agents", e))?;
            let written = kept.write(&format!("{}\n", key.secret()));
            written.map_err(|e| couldnt("save the key for agents", e))?;
            key
        }
    };

    let kept = folder.keeps(AGENTS);
    let read = kept
        .read()
        .map_err(|e| couldnt("read which agents there are", e))?;
    // It's looked at before it's handed over, because `kept` goes with it.
    let right = read.map(|read| {
        let text = String::from_utf8(read).map_err(|_| "it isn't text")?;
        Agents::new(Some(&text), |_| Ok(()))?;
        Ok(text)
    });
    let read = match right.transpose() {
        Ok(read) => read,
        // Their ids are in the songs they worked on too, so there they come back as who they were.
        Err(why) => {
            let why: String = why;
            kept.set_aside()
                .map_err(|e| couldnt("set the damaged list of agents aside", e))?;
            said.push(format!(
                "the list of agents was damaged ({why}), so it's now {AGENTS}.damaged."
            ));
            None
        }
    };
    let agents = Agents::new(read.as_deref(), move |text| kept.write(text))?;
    let names = agents.names();

    let port = listener.local_addr();
    let port = port
        .map_err(|e| couldnt("tell which port it has", e))?
        .port();
    let at = link::Address {
        address: format!("http://127.0.0.1:{port}/mcp/{}", key.secret()),
        key: key.secret().into(),
        is_new,
        instructions: tools::instructions(),
    };
    let song = owner.clone();
    let bell = owner.bell();
    let ask = move |job: tools::Job| owner.ask(move |song| job(song));
    let door = Door {
        key,
        agents,
        ask: Box::new(ask),
        bell,
        within: Within::default(),
    };
    tools::open(listener, door).map_err(|e| couldnt("let agents in", e))?;
    song.ask(move |song| {
        song.names(&names);
        song.lets_agents_in(Ok(at));
    })?;
    Ok(said)
}

impl tools::Dawai for OpenSong {
    fn stage(&self) -> &Stage {
        self.stage()
    }

    fn playback(&self) -> Playback {
        let now = self.sounding();
        Playback {
            is_playing: now.is_playing,
            at: now.at,
        }
    }

    fn cant_save(&self) -> Option<String> {
        match self.saving() {
            link::Saving::Failing(why) => Some(why),
            link::Saving::Yes | link::Saving::Never => None,
        }
    }

    /// Whoever is at this Mac is "the person" here. An agent reads this name, so it can't be "You", as in the window.
    fn people(&self) -> Vec<Someone> {
        // Without those whose name nobody knows: an agent that comes back gets its own again.
        let named = link::Dawai::people(self).iter();
        let people = named.filter_map(|one| self.known.get(&Who::new(&one.id)));
        let people = people.map(|one| Someone {
            who: one.who.clone(),
            name: match one.who == self.you.who {
                true => THE_PERSON.into(),
                false => one.name.clone(),
            },
            before: one.before.clone(),
            is_person: one.who.is_person(),
        });
        let before = (self.known.all().iter()).filter(|one| self.is_you_before(&one.who));
        let before = before.map(|one| Someone {
            who: one.who.clone(),
            name: THE_PERSON.into(),
            before: vec![],
            is_person: true,
        });
        people.chain(before).collect()
    }

    /// The windows hear of it like of anything else that's new, once this is done.
    fn joins(&mut self, who: &Who, name: &str) {
        self.joins(who, name);
    }

    fn called(&mut self, who: &Who, now: Instant) {
        self.called(who, now);
    }

    fn call_ended(&mut self, who: &Who, now: Instant) {
        self.call_ended(who, now);
    }

    fn heard_up_to(&self) -> Ticks {
        self.heard_up_to()
    }

    fn unheard(&self, who: &Who) -> Vec<u64> {
        self.unheard(who)
    }

    fn failed(&mut self) -> Vec<Failed> {
        let each = self.off().into_iter().map(|off| Failed {
            node: off.node,
            why: why(off.why),
        });
        each.collect()
    }

    fn tried(&mut self, who: &Who) -> Vec<Tried> {
        self.tried(who)
    }

    fn waits_for_try(&mut self, number: u64) -> Option<Receiver<Tried>> {
        Some(self.waits_for_try(number))
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.undo(number, ask)
    }

    fn is_wanted(&self) -> bool {
        self.is_wanted()
    }

    fn is_wanted_after_a_stop(&self) -> bool {
        self.is_wanted_after_a_stop()
    }

    fn lets_go(&mut self) -> bool {
        !self.stage().is_playing() && self.lets_go()
    }

    fn no_sound(&self) -> Option<String> {
        self.no_sound()
    }

    fn volume(&self) -> Option<tools::Volume> {
        let now = link::Dawai::volume(self);
        Some(tools::Volume {
            db: now.db,
            is_muted: now.is_muted,
            has_no_sound: now.has_no_sound,
        })
    }

    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.cue(title, acts, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.cancel(number, by)
    }

    fn stop_agents(&mut self, by: By) -> Result<stage::StoppedAgents, Refused> {
        self.stop_agents(by)
    }

    fn told(&mut self, who: &Who) -> Vec<(u64, stage::Told)> {
        self.told(who)
    }

    fn has_to_tell(&mut self, who: &Who) -> bool {
        self.has_to_tell(who)
    }

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.edit(steps, ask)
    }

    fn edit_with(
        &mut self,
        steps: Vec<Step>,
        ask: Ask,
        new: &[&BroughtIn],
    ) -> Result<Option<Asked>, Refused> {
        self.edit_with(steps, ask, new)
    }

    fn recorder(&mut self) -> Result<Box<dyn Recorder>, String> {
        Ok(Box::new(self.fresh()?))
    }

    fn importer(&mut self) -> Option<Box<dyn tools::Importer>> {
        Some(Box::new(self.importer()?))
    }

    fn reads_files(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        self.reads_files()?.ask(job);
        Ok(())
    }

    fn is_loaded(&self, sample: Id) -> bool {
        self.has_loaded(sample)
    }

    fn recording(&self, file: &str) -> Result<Recording, NotHere> {
        match self.sound_of(file) {
            Ok((rate, sound)) => Ok(Recording { rate, sound }),
            Err(State::Loading | State::Loaded) => Err(NotHere::Loading),
            Err(State::Missing) => Err(NotHere::Missing),
            Err(State::CantBeRead(_)) => Err(NotHere::CantBeRead),
            Err(State::DoesntFit(_)) => Err(NotHere::DoesntFit),
        }
    }

    fn works(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        self.works()?.ask(job);
        Ok(())
    }

    fn tries_players(&mut self, loops: Vec<ToRun>, told: TriedLoops) -> Result<(), String> {
        self.tries_players(loops, told)
    }

    fn render(&mut self, song: Records, what: ToHear, listens: Listens) -> Result<(), String> {
        let what = match what {
            ToHear::Bars {
                from,
                to,
                tracks,
                only_these,
                launched,
                given,
            } => What::Bars {
                from,
                to,
                tracks,
                only_these,
                launched,
                given,
            },
            ToHear::Arriving { from, to, tracks } => What::Arriving { from, to, tracks },
            ToHear::Note {
                track,
                pitch,
                velocity,
                long,
            } => What::Note {
                track,
                pitch,
                velocity,
                long,
            },
        };
        let render = self.to_hear_in(song, what);
        // For an aim the same is played again with another push.
        let again = render.clone();
        self.renders()?.ask(move || match render.begin() {
            Ok(rendering) => listens(Ok(&mut Heard { rendering, again })),
            Err(why) => listens(Err(why)),
        });
        Ok(())
    }

    /// An agent the song knows goes on from the number that was kept with it. If there's none, it has to look before it can
    /// edit.
    fn take_seen(&mut self, who: &Who) -> Option<Seen> {
        self.seen.remove(who)
    }

    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        if let Some((listed, forgotten)) = seen.to_keep() {
            self.known.has_seen(who, listed + 1, forgotten);
        }
        self.seen.insert(who.clone(), seen);
    }

    fn take_tries(&mut self, who: &Who) -> tools::Tries {
        self.private.remove(who).unwrap_or_default()
    }

    fn keep_tries(&mut self, who: &Who, tries: tools::Tries) {
        self.private.insert(who.clone(), tries);
    }

    fn run(&self) -> u64 {
        self.run()
    }

    fn other_song(&mut self, who: &Who) -> Option<OtherSong> {
        self.other_song(who)
    }

    fn is_person_here(&self) -> bool {
        self.is_seen()
    }

    fn songs(&self, copies: bool) -> Result<Box<dyn Songs>, String> {
        self.songs(copies)
    }

    fn exporter(
        &mut self,
        bars: Option<(Ticks, Ticks)>,
        stems: bool,
    ) -> Result<Box<dyn Exporter>, String> {
        self.exporter(bars, stems)
    }

    fn exports(&self) -> Vec<Box<dyn Exporting>> {
        self.being_exported()
    }

    fn saved(&mut self) -> Saved {
        self.saved()
    }

    fn opens(&mut self, other: Other, by: &Who, name: &str) -> Closing {
        match other.song.downcast::<Ready>() {
            Ok(ready) => self.opens(*ready, by, name),
            // It never came from here.
            Err(_) => Box::new(|| vec!["There was a fault in dawai, so it isn't open.".into()]),
        }
    }
}

/// A render that's listened to, with what it takes to try another push.
struct Heard {
    rendering: Rendering,
    again: Render,
}

impl Sound for Heard {
    fn rate(&self) -> u32 {
        self.rendering.rate()
    }

    fn samples(&self) -> usize {
        self.rendering.samples()
    }

    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        self.rendering.piece()
    }

    fn still_sounding(&self) -> bool {
        Sound::still_sounding(&self.rendering)
    }

    fn broken(&mut self) -> Vec<Id> {
        self.rendering.broken()
    }

    fn song(&self) -> &Records {
        Sound::song(&self.rendering)
    }

    fn pitches(&self) -> Vec<Vec<i64>> {
        self.rendering.pitches()
    }

    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)> {
        Sound::starts(&self.rendering)
    }

    fn find_push(&mut self, find: &Find) -> Result<Push, String> {
        self.again.find_push(find)
    }
}

impl Sound for Rendering {
    fn rate(&self) -> u32 {
        Rendering::rate(self)
    }

    fn samples(&self) -> usize {
        self.how_far().1
    }

    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        self.next()
    }

    fn still_sounding(&self) -> bool {
        self.still_sounding()
    }

    fn broken(&mut self) -> Vec<Id> {
        self.off().iter().map(|off| off.node).collect()
    }

    fn song(&self) -> &Records {
        self.song()
    }

    fn pitches(&self) -> Vec<Vec<i64>> {
        let keys = |notes: &Vec<engine::Note>| notes.iter().map(|note| note.key.into()).collect();
        self.notes().iter().map(keys).collect()
    }

    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)> {
        let each = |notes: &[engine::Note]| {
            let starts = notes.iter().map(|note| (note.at, note.key.into()));
            starts.collect()
        };
        let everyone = self.everyones_notes().iter();
        everyone
            .map(|(track, notes)| (*track, each(notes)))
            .collect()
    }
}
