//! Lets agents in, and does for the tools what they need of the song.
use crate::folder::Folder;
use crate::keys;
use crate::memory::Full;
use crate::open_song::tries::why;
use crate::recordings::State;
use crate::shelf::{ForAgents, Ready};
use crate::{OpenSong, Owner, Render, Rendering, What};
use song::saving::{CantVersion, MadeVersion, ReadVersion, Versions};
use song::{By, Id, Records, Song, Step, Who};
use stage::{Act, Ask, Asked, Cancelled, Opening, Refused, Stage, ToRun};
use std::io;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use time::Ticks;
use tools::{
    Agents, BroughtIn, Closing, Door, Exporter, Exporting, Failed, Find, Listens, NotHere, Other,
    OtherSong, Playback, Push, Recorder, Recording, Saved, Seen, Showed, Someone, Songs, Sound,
    ToHear, Tried, TriedLoops, Within,
};

/// Every agent that ever connected, by its id and names.
pub const AGENTS: &str = "agents.json";
/// What agents call whoever is at this Mac.
const THE_PERSON: &str = "the person";

/// Starts letting agents in. Gives what had to be put right first, to tell whoever started dawai. An error is the reason
/// why there are no agents now.
pub fn open(folder: &Folder, listener: TcpListener, owner: Owner) -> Result<Vec<String>, String> {
    let couldnt = |what: &str, e: io::Error| format!("it couldn't {what}: {e}");
    let mut said = vec![];

    let port = listener.local_addr();
    let port = port
        .map_err(|e| couldnt("tell which port it has", e))?
        .port();
    let (keys, at, is_damaged) = keys::open(folder, port)?;
    if is_damaged {
        said.push(
            "the key for agents was damaged, so there's a new one. Connect them again.".into(),
        );
    }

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

    let song = owner.clone();
    let bell = owner.bell();
    let ask = move |job: tools::Job| owner.ask(move |song| job(song));
    let door = Door {
        lock: keys.lock(),
        agents,
        ask: Box::new(ask),
        bell,
        within: Within::default(),
    };
    tools::open(listener, door).map_err(|e| couldnt("let agents in", e))?;
    song.ask(move |song| {
        song.names(&names);
        song.lets_agents_in(Ok((at, Arc::new(keys))));
    })?;
    Ok(said)
}

/// Why it can't be heard. Nothing for one that's loaded.
fn not_here(state: State) -> Option<NotHere> {
    Some(match state {
        State::Loaded => return None,
        State::Loading => NotHere::Loading,
        State::Missing => NotHere::Missing,
        State::CantBeRead(why) => NotHere::CantBeRead(why),
        State::DoesntFit(Full { needs, used, limit }) => NotHere::DoesntFit { needs, used, limit },
    })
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

    fn no_sound(&self) -> Option<String> {
        self.no_sound()
    }

    fn still_opens(&self) -> Option<tools::StillOpens> {
        self.still_opens()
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
        self.has_to_tell(who) || self.has_to_tell_that_it_ended(who)
    }

    fn came_to_its_end(&mut self, who: &Who) -> Option<Ticks> {
        self.tells_that_it_ended(who)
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

    fn folders(&self) -> Option<Arc<dyn tools::Folders>> {
        Some(self.folders()?)
    }

    fn saved_racks(&self) -> tools::SavedRacks {
        self.saved_racks()
    }

    fn brings_rack(
        &mut self,
        number: u64,
        instead: Option<tools::InPlaceOf>,
    ) -> Result<tools::BringsRack, tools::Refusal> {
        let its = instead.as_ref().map(|its| (its.track, &its.before[..]));
        let comes = self.rack_comes(number, its).map_err(crate::racks::says)?;
        Ok(Box::new(move |is_wanted| comes.for_an_agent(is_wanted)))
    }

    fn fits(
        &mut self,
        of: stage::levels::ToFit,
        until: std::time::Instant,
    ) -> Option<stage::levels::Measuring> {
        Some(self.fits(of, until))
    }

    fn saves_rack(&self, rack: Id, name: &str) -> Result<tools::SavesRack, tools::Refusal> {
        self.saves_rack(rack, name)
    }

    fn a_rack_was_saved(&mut self, who: &Who, rack: &str) {
        self.a_rack_was_saved(who, rack);
    }

    fn makes_version_for(
        &mut self,
        name: Option<String>,
        who: &Who,
        called: &str,
    ) -> Option<Receiver<Result<MadeVersion, CantVersion>>> {
        self.makes_version(name, who, Some(called))
    }

    fn song_versions(&self) -> Option<Arc<Versions>> {
        self.saved_versions()
    }

    fn versions_are_behind(&self) -> bool {
        self.versions_are_behind()
    }

    fn reads_version(&mut self, number: u64) -> Option<Receiver<Result<ReadVersion, CantVersion>>> {
        self.reads_version(number)
    }

    fn opens_version_for(
        &mut self,
        version: &ReadVersion,
        made: MadeVersion,
        upto: u64,
        ask: Ask,
        called: &str,
    ) -> Option<Result<Option<Opening>, Refused>> {
        self.opens_version(version, made, upto, ask, Some(called))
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
            Err(state) => {
                let there = self.sound_in_memory(file);
                there.ok_or_else(|| not_here(state).unwrap_or(NotHere::Loading))
            }
        }
    }

    fn not_loaded(&self) -> Vec<(Id, NotHere)> {
        let all = self.recordings().into_iter();
        all.filter_map(|(id, state)| Some((id, not_here(state)?)))
            .collect()
    }

    fn busy(&self) -> Option<tools::Busy> {
        let link::Busy { how, tracks } = self.is_busy()?;
        let how = match how {
            link::HowBusy::Nearly => tools::HowBusy::Nearly,
            link::HowBusy::Breaking => tools::HowBusy::Breaking,
            link::HowBusy::NotTheSong => tools::HowBusy::NotTheSong,
        };
        Some(tools::Busy { how, tracks })
    }

    fn works(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        self.works()?.ask(job);
        Ok(())
    }

    fn tries_players(&mut self, loops: Vec<ToRun>, told: TriedLoops) -> Result<(), String> {
        self.tries_players(loops, told)
    }

    fn render(&mut self, song: Records, what: ToHear, listens: Listens) -> Result<(), String> {
        let mut render = self.to_hear_in(song, what.into());
        self.adds_tried(&mut render);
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

    fn has_room_for_tries(&self, new: &[BroughtIn]) -> Result<(), tools::TriesFull> {
        self.has_room_for_tries(new)
    }

    fn keep_tries(&mut self, who: &Who, tries: tools::Tries) {
        self.private.insert(who.clone(), tries);
    }

    fn lost_tries(&mut self, who: &Who) -> Vec<String> {
        self.lost_tries(who)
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

    fn chosen(&self) -> Option<tools::Chosen> {
        let (what, since) = self.chosen.as_ref()?;
        Some(tools::Chosen {
            ids: what.ids.clone(),
            bars: what.bars,
            are_more: what.are_more,
            ago: since.elapsed(),
        })
    }

    fn songs(&self) -> Result<Box<dyn Songs>, String> {
        let there = self.there()?;
        Ok(Box::new(there))
    }

    fn songs_for_agents(&self, by: &Who, name: &str) -> Result<Box<dyn Songs>, String> {
        let there = self.there()?;
        Ok(Box::new(ForAgents::new(
            there,
            self.folders(),
            (by, name),
            self.way_back(),
        )))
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

impl From<ToHear> for What {
    fn from(what: ToHear) -> What {
        match what {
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
            ToHear::Now {
                playing,
                tracks,
                only,
            } => What::Now {
                playing,
                tracks,
                only,
            },
            ToHear::Arriving {
                from,
                to,
                tracks,
                launched,
            } => What::Arriving {
                from,
                to,
                tracks,
                launched,
            },
            ToHear::Leaving { from, to, node } => What::Leaving { from, to, node },
            ToHear::Tailed { what, tail } => What::Tailed {
                what: Box::new((*what).into()),
                tail,
            },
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

    fn rings(&self) -> Option<(usize, usize)> {
        self.rendering.rings()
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

    fn reads(&mut self, nodes: &[Id]) {
        self.rendering.read(nodes);
    }

    fn shown(&self) -> Vec<Showed> {
        Sound::shown(&self.rendering)
    }

    fn leaves(&mut self, to: Ticks, node: Id) -> Option<Box<dyn Sound>> {
        let mut again = self.again.clone();
        let from = Ticks(0);
        again.what = What::Leaving { from, to, node };
        Some(Box::new(again.begin().ok()?))
    }

    fn find_push(&mut self, find: &Find) -> Result<Push, String> {
        self.again.find_push(find)
    }
}

impl Sound for Rendering {
    fn reads(&mut self, nodes: &[Id]) {
        self.read(nodes);
    }

    fn shown(&self) -> Vec<Showed> {
        let each = Rendering::shown(self);
        let each = each.map(|(node, number, did)| Showed { node, number, did });
        each.collect()
    }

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

    fn rings(&self) -> Option<(usize, usize)> {
        self.rings()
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
