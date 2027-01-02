use crate::about::About;
use crate::ahead::TooLate;
use crate::clock::Clock;
use crate::landing::{Done, Lacks, Landing};
use crate::log::{Log, What};
use crate::opening::Openings;
use crate::performing::OnTracks;
use crate::players::{Expected, Players, Turned, Were};
use crate::recording::Recorder;
use crate::taken::Taken;
use crate::turned_on::AllTurnedOn;
use crate::{Act, Keep, Landed, News, Place, Told, UndoneBy, Waiting, When};
use song::saving::Sound;
use song::{Change, Id, Kind, Records, Song, Who};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use time::{Course, Next, Ticks, TimeMap};

/// How long what has landed is kept out of tidying the history, in seconds of playing. The log finds any moment again for as
/// long.
pub(crate) const KEPT: f64 = 600.0;

/// The song, the copy that's sounding, and everything on its way from one to the other.
///
/// ```
/// use song::*;
/// use stage::*;
/// use std::sync::Arc;
///
/// let song = Song::new(Arc::new(Nodes::new(vec![])));
/// let mut stage = Stage::new(song, 48_000.0);
/// stage.play();
/// stage.play_to(1_000);
///
/// // An agent's edit lands on the next bar, two seconds in at 120 beats a minute.
/// let agent = By::new(&Who::new("a1"), 0, 1);
/// let slower = Step::set(Id::new(Kind::Tempo, 1), "bpm", 60.0);
/// let asked = stage.edit(vec![slower], Ask::agent(agent))?.unwrap();
/// assert_eq!(asked.waiting.unwrap().lands.unwrap().sample, 96_000);
/// assert_eq!(stage.play_to(96_000), vec![]);
/// assert_eq!(stage.play_to(96_032)[0].edits, vec![asked.number]);
/// assert!(stage.sound() == stage.song().records());
/// # Ok::<(), Refused>(())
/// ```
#[derive(Clone, Debug)]
pub struct Stage {
    pub(crate) song: Song,
    pub(crate) landing: Landing,
    pub(crate) clock: Clock,
    pub(crate) queue: BTreeMap<u64, Item>,
    /// By the number of what cancelled them: the edits that still waited then. Their moments are kept as those of anything that waits.
    /// Brought back before the last of them, all of it waits for that one again.
    pub(crate) taken_back: BTreeMap<u64, Vec<Item>>,
    pub(crate) on_tracks: OnTracks,
    /// The tracks that are soloed, and who did it. One that's gone from the song stays in here, for when it's back.
    pub(crate) soloed: BTreeMap<Id, Who>,
    pub(crate) taken: Taken,
    pub(crate) recorder: Recorder,
    pub(crate) players: Players,
    pub(crate) turned_on: AllTurnedOn,
    /// Where the song that's sounding ends. Finding it goes through every clip, and it's asked for each time a little is played.
    pub(crate) end: Option<Ticks>,
    pub(crate) log: Log,
    /// The newest change the song had when it was opened.
    pub(crate) opened_with: u64,
    /// The changes that opened a version.
    pub(crate) openings: Openings,
    /// The newest keeps, for swapping one for another.
    pub(crate) keeps: VecDeque<(u64, Keep)>,
    /// What landed in the last ten minutes of playing, with how many samples had been played.
    recent: VecDeque<(i64, u64)>,
    news: Vec<News>,
    /// The edits that are held and whose lines in the list are still to be worked out.
    pub(crate) unlisted: BTreeSet<u64>,
    /// How often that has begun again before it was finished.
    pub(crate) begun_again: usize,
    /// How often it has been finished.
    lists: u64,
    /// How many samples it is ahead of what's heard.
    ahead: i64,
    /// Those that come with dawai.
    ready_sounds: Arc<[Sound]>,
}

/// One thing in the queue: an edit or a cue.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub who: Who,
    pub person: bool,
    pub asked: When,
    /// The bar it asked for went by while its recording was loading, or doesn't come round any more, so it's for the next bar
    /// instead.
    pub missed: bool,
    /// The bar it asked for had gone by, and comes round again.
    pub next_time: bool,
    /// The stage made this cue itself, to take the song back into the loop.
    pub own: bool,
    /// Only a cue has this.
    pub cue: Option<Cue>,
    pub tracks: Vec<Id>,
    /// The running tick it lands on. `None` if the song never gets there.
    pub moment: Option<Ticks>,
    /// Its moment has come, and it lands as soon as it can.
    pub due: bool,
    /// It was due, and couldn't land.
    pub held: bool,
    /// What it lacked when the list was last worked out.
    pub lacks: Lacks,
    /// It undoes changes, and nobody has told those who asked for them yet. That waits until it lands: until then they can be heard.
    pub tells: bool,
    /// It brings back what was cancelled, and waits for the moment that had.
    pub back: bool,
}

/// What a cue is called, and what it does, in this order and all at its moment. An edit has its title in the song.
#[derive(Clone, Debug)]
pub(crate) struct Cue {
    pub title: String,
    pub acts: Vec<Act>,
    /// The settings a hand was on when it was asked for, or took since. It gives none of these back.
    pub spares: BTreeSet<(Id, String)>,
    /// What the numbers its ramps go to are in. That's asked for by the song as it was then, and a node can be swapped since.
    pub units: BTreeMap<(Id, String), &'static str>,
}

impl Item {
    /// Whether it gets a new moment if its own goes by while it's held.
    pub fn can_be_late(&self, is_playing: bool) -> bool {
        !self.person && is_playing && self.asked != When::Now
    }

    /// One that's about nothing yet, and has no moment.
    pub fn new(who: Who) -> Item {
        Item {
            who,
            person: false,
            asked: When::Now,
            missed: false,
            next_time: false,
            own: false,
            cue: None,
            tracks: vec![],
            moment: None,
            due: false,
            held: false,
            lacks: Lacks::default(),
            tells: false,
            back: false,
        }
    }

    /// What it does, if it's a cue.
    pub fn acts(&self) -> impl Iterator<Item = &Act> {
        self.cue.iter().flat_map(|cue| &cue.acts)
    }

    /// The clips it launches.
    pub fn launches(&self) -> impl Iterator<Item = Id> {
        self.acts().filter_map(|act| match act {
            Act::Launch { clip } => Some(*clip),
            _ => None,
        })
    }

    /// What has to be there for it: the clips it launches, and the players it starts.
    pub fn begins(&self) -> impl Iterator<Item = Id> {
        self.acts().filter_map(|act| match act {
            Act::Launch { clip: id } | Act::StartPlayer { player: id } => Some(*id),
            _ => None,
        })
    }

    /// Whether it starts this player.
    pub fn starts_player(&self, player: Id) -> bool {
        let mut acts = self.acts();
        acts.any(|act| *act == Act::StartPlayer { player })
    }

    /// Whether the song can be somewhere else after it than it would be: by a jump, or by what goes round.
    pub fn jumps(&self) -> bool {
        let jumps = |act: &Act| matches!(act, Act::Play { from: Some(_) } | Act::Loop(_));
        self.acts().any(jumps)
    }

    /// The same, or it stops.
    pub fn turns(&self) -> bool {
        self.jumps() || self.acts().any(|act| matches!(act, Act::Stop))
    }
}

impl Stage {
    /// Everything in the song is sounding, playback is paused at the start, and no recording is loaded yet.
    pub fn new(song: Song, samples_a_second: f64) -> Stage {
        let newest = song.since(0).next_back().map(|change| change.number);
        let mut stage = Stage {
            end: song.records().ends_at(),
            landing: Landing::new(song.records().clone()),
            clock: Clock::new(song.records(), samples_a_second),
            song,
            queue: BTreeMap::new(),
            taken_back: BTreeMap::new(),
            on_tracks: OnTracks::default(),
            soloed: BTreeMap::new(),
            taken: Taken::default(),
            recorder: Recorder::default(),
            players: Players::default(),
            turned_on: AllTurnedOn::default(),
            log: Log::new(),
            opened_with: newest.unwrap_or(0),
            openings: Openings::new(),
            keeps: VecDeque::new(),
            recent: VecDeque::new(),
            news: vec![],
            unlisted: BTreeSet::new(),
            begun_again: 0,
            lists: 0,
            ahead: 0,
            ready_sounds: Arc::default(),
        };
        // So that the first turn is noticed.
        stage.looks_at_the_macros();
        stage
    }

    /// With the sounds that come with dawai, for whoever adds one by its name.
    pub fn with_sounds(self, ready_sounds: Arc<[Sound]>) -> Stage {
        Stage {
            ready_sounds,
            ..self
        }
    }

    /// The sounds that come with dawai, in the order they're listed.
    pub fn ready_sounds(&self) -> &Arc<[Sound]> {
        &self.ready_sounds
    }

    /// Every edit so far, landed or not.
    pub fn song(&self) -> &Song {
        &self.song
    }

    /// For what the song has to count while steps are made, such as [`Song::new_id`] and [`Song::new_track`]. The
    /// edit itself goes through [`Stage::edit`].
    pub fn make_steps<T>(&mut self, make: impl FnOnce(&mut Song) -> T) -> T {
        let newest = |song: &Song| song.since(0).next_back().map(|change| change.number);
        let before = newest(&self.song);
        let steps = make(&mut self.song);
        assert_eq!(before, newest(&self.song), "edits go through the stage");
        steps
    }

    /// The tracks that a change is about, whether it has landed or not. It goes by the change and by the song as it is now, so ask
    /// soon after it was made: once something is gone, only the change that removed it knows where it was.
    pub fn tracks_changed_by(&self, change: &Change) -> Vec<Id> {
        About::new(self.song.records(), self.sound(), &change.facts).tracks()
    }

    /// The copy that's sounding: only what has landed.
    pub fn sound(&self) -> &Records {
        self.landing.sound()
    }

    /// The first place that hasn't been played.
    pub fn now(&self) -> Place {
        self.clock.now()
    }

    /// The running tick of the next thing that's due, as things are now, or on which a player's next loop begins, a recorded knob goes
    /// back to its line, or the song comes to its end.
    pub fn next_moment(&self) -> Option<Ticks> {
        let waiting = self.queue.values().filter(|item| !item.due);
        let moments = waiting.filter_map(|item| item.moment);
        let own = self
            .next_loop()
            .into_iter()
            .chain(self.next_of_the_recording())
            .chain(self.stops_on());
        moments.chain(own).min()
    }

    /// How many samples have been played.
    pub fn played(&self) -> i64 {
        self.clock.played()
    }

    /// The bars and tempos that are sounding.
    pub fn time_map(&self) -> &TimeMap {
        self.clock.map()
    }

    /// Where the song is on every sample, by [`time_map`](Self::time_map). Whatever plays the song follows this.
    pub fn course(&self) -> &Course {
        self.clock.course()
    }

    /// How long until that's heard, in seconds of playing.
    pub fn seconds_until(&self, place: Place) -> f64 {
        (place.sample - self.clock.played() + self.ahead) as f64 / self.clock.rate()
    }

    /// What's heard now is this many samples behind what has been played here. Nothing else depends on it than how long
    /// people and agents are told it is until something is heard.
    pub fn is_ahead_by(&mut self, samples: i64) {
        self.ahead = samples;
    }

    pub fn is_playing(&self) -> bool {
        self.clock.playing
    }

    /// What there is to tell people and agents since this was last asked.
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Starts from where the song is. At its end or past that it begins at its start, unless something keeps it going there. That's
    /// decided once everything has landed that's due there: see [`Stage::land_whats_due_here`].
    pub fn play(&mut self) {
        self.starts();
        self.was_moved();
    }

    /// For a step that has an entry in the log already, such as a cue's.
    pub(crate) fn starts(&mut self) {
        self.clock.playing = true;
        self.clock.began = Some(self.now().running);
        let before = self.clock.clone();
        self.work_out_again(&before, self.now().running);
    }

    /// Lands what's due before anything more is played, because its moment is right here. If the song is at its end, it doesn't
    /// stay there. It's for whoever starts to play or goes elsewhere, and is asked until it says nothing.
    pub fn land_whats_due_here(&mut self) -> Option<Landed> {
        if !self.is_playing() {
            return None;
        }
        self.all_until_here_is_due();
        self.step_begins();
        let landed = self.settle_what_is_due(false);
        self.notes(None, None, What::Landing);
        landed
    }

    /// What's waiting goes on waiting.
    pub fn pause(&mut self) {
        self.stops();
        self.was_moved();
    }

    /// As [`Stage::starts`].
    pub(crate) fn stops(&mut self) {
        self.clock.playing = false;
    }

    /// Goes to another place in the song, before anything more is played. The loop stays as it is, also if that's outside it.
    pub fn jump(&mut self, to: Ticks) {
        // Whoever pauses before this is heard stands here, and this is by the song as it is now.
        self.clock.moved_loops.forgets_the_places();
        self.goes_to(to);
        self.was_moved();
    }

    /// As [`Stage::starts`].
    pub(crate) fn goes_to(&mut self, to: Ticks) {
        let before = self.clock.clone();
        self.clock.goes_to(to);
        self.work_out_again(&before, self.now().running);
    }

    /// Whatever played the song stopped before all it was given was heard, because it's paused or something else plays from
    /// now on. This is the first tick nobody heard, so the running clock and the song go back there, together. What has landed
    /// stays landed, and what's waiting gets its moment again. How many samples have been played only goes on.
    ///
    /// Both go back by as much, so the one is as far from the other as before. That's how a clip that was launched stays in
    /// step. Only if the song was just about to go back, it goes to the loop's start.
    pub fn was_heard_to(&mut self, next: Next) {
        let now = self.now();
        let went_along = self.clock.went_along_since(next);
        self.clock.moved_loops.forgets_the_places();
        if (now.song, now.running) == (next.tick, next.running) {
            return;
        }
        let at = self.clock.goes_on_from(went_along);
        (self.clock).begin(at, self.clock.band(), next.running);
        // The moments are the same as before, so nobody has to be told of those.
        let before = self.clock.clone();
        self.work_out_again(&before, next.running);
        self.was_moved();
    }

    /// Plays up to this many samples in all, not including the last, and lands everything whose moment is in there.
    /// Does nothing while paused.
    pub fn play_to(&mut self, sample: i64) -> Vec<Landed> {
        self.run(sample, usize::MAX).0
    }

    /// The same, but it stops where the first thing lands, so that this can be heard on its own moment. If it says nothing, it
    /// has got there.
    pub fn play_to_next(&mut self, sample: i64) -> Option<Landed> {
        self.run(sample, 1).0.pop()
    }

    /// What would land if it played on up to this many samples in all, and exactly where, as things are now. Nothing
    /// changes.
    pub fn coming(&mut self, sample: i64) -> Vec<Landed> {
        self.looks(sample, false).0
    }

    /// The loops of players that would begin until then, and those that would be asked for now. If the song stands still, that's
    /// as if it played on from here.
    pub(crate) fn loops_coming(&mut self, sample: i64) -> Vec<Expected> {
        self.looks(sample, true).1
    }

    /// Plays on, and takes all of it back.
    fn looks(&mut self, sample: i64, from_here: bool) -> (Vec<Landed>, Vec<Expected>) {
        let players = self.players.clone();
        self.players.begins_to_look();
        let (queue, taken_back) = (self.queue.clone(), self.taken_back.clone());
        let (clock, recent) = (self.clock.clone(), self.recent.clone());
        let news = std::mem::take(&mut self.news);
        let (looks, unlisted) = (self.landing.looks(), self.unlisted.clone());
        let begun_again = self.begun_again;
        let (on_tracks, taken) = (self.on_tracks.clone(), self.taken.clone());
        let (soloed, recorder) = (self.soloed.clone(), self.recorder.clone());
        // A cue the stage makes itself on the way gets the same number again when it's really made.
        let number = self.song.next_number();
        let end = self.end;
        self.log.is_looking = true;
        let mut done = vec![];
        if from_here && !self.is_playing() {
            self.starts();
            self.all_until_here_is_due();
            done = self.settle(self.now(), false).1;
        } else if from_here {
            self.players_go_on(&Were::default(), &mut Turned::default());
        }
        let (landed, more) = self.run(sample, usize::MAX);
        done.extend(more);
        self.log.is_looking = false;
        self.song.give_back(number);
        for done in done.into_iter().rev() {
            self.landing.take_back(done);
        }
        (self.queue, self.taken_back, self.clock) = (queue, taken_back, clock);
        (self.on_tracks, self.taken) = (on_tracks, taken);
        (self.soloed, self.recorder) = (soloed, recorder);
        (self.recent, self.news, self.end) = (recent, news, end);
        self.landing.put_looks_back(looks);
        (self.unlisted, self.begun_again) = (unlisted, begun_again);
        let looked = std::mem::replace(&mut self.players, players);
        (landed, looked.expected)
    }

    fn all_until_here_is_due(&mut self) {
        let now = self.now().running;
        for item in self.queue.values_mut() {
            item.due |= item.moment.is_some_and(|moment| moment <= now);
        }
    }

    /// Up to this many samples, or until things have landed at this many moments. If the song stops on the way, it stands
    /// still there.
    fn run(&mut self, sample: i64, moments: usize) -> (Vec<Landed>, Vec<Done>) {
        let (mut landed, mut done) = (vec![], vec![]);
        loop {
            // A cue can stop it on the way.
            if !self.is_playing() || landed.len() == moments {
                return (landed, done);
            }
            // A jump or a new tempo can land there too, so the end is worked out each time. A moved tempo can turn before it.
            let turns = self.clock.tempo_turns_on().filter(|at| *at < sample);
            let end = self.clock.first_tick(turns.unwrap_or(sample));
            let Some(at) = self.next_moment().filter(|at| *at < end) else {
                let Some(turns) = turns else { break };
                self.clock.played_to(turns);
                let had = self.clock.tempo_is_taken();
                self.clock.tempo_turns();
                if had && !self.clock.tempo_is_taken() {
                    self.notes_the_tempo();
                }
                continue;
            };
            let place = self.will_be_at(at);
            self.clock.played_to(place.sample);
            for item in self.queue.values_mut() {
                item.due |= item.moment.is_some_and(|moment| moment <= at);
            }
            self.step_begins();
            let (now, more) = self.settle(place, false);
            self.players.has_seen(at);
            self.recorder.seen = self.recorder.seen.max(at);
            self.notes(None, None, What::Landing);
            landed.extend(now);
            done.extend(more);
            if landed.len() == moments {
                return (landed, done);
            }
        }
        self.clock.played_to(sample);
        self.log_plays_on();
        (landed, done)
    }

    /// These recordings are ready to be heard. An agent's edit that waited only for them gets a new moment. A person's
    /// lands.
    ///
    /// That depends on exactly what each edit still lacks. If the list isn't finished, it's worked out here for every
    /// held edit of an agent's that's left, which can take some hundred milliseconds when many hang together. So tell
    /// it about recordings after [`Stage::work_on_the_list`], and about all that have arrived at once.
    pub fn loaded(&mut self, files: &[&str]) -> Option<Landed> {
        let is_new = files.iter().any(|file| !self.landing.has_loaded(file));
        let mut late = vec![];
        for (number, item) in &mut self.queue {
            let can_be_late = item.can_be_late(self.clock.playing);
            let mut lacks = item.lacks.files.clone();
            // This decides when it lands, so it can't wait for the list.
            if is_new && item.due && can_be_late && self.unlisted.contains(number) {
                self.landing.forget_old(*number);
                lacks = self.landing.lacks(*number).files;
            }
            // A launch waits for what makes its clip, and gets its moment by its own `when`.
            let waited = item.due && !lacks.is_empty();
            for file in files {
                lacks.remove(*file);
                item.lacks.files.remove(*file);
            }
            // Even if it's held for others too: they may land right now, and it shouldn't.
            if waited && lacks.is_empty() && can_be_late {
                late.push(*number);
            }
        }
        let files = files.iter().map(|file| Arc::from(*file));
        self.landing.loads(files);
        self.get_new_moments(late);
        self.step_begins();
        let landed = self.settle_what_is_due(true);
        self.notes(None, None, What::Landing);
        landed
    }

    /// Their own have gone by while they were held, and nothing of an agent's lands partway through a bar.
    pub(crate) fn get_new_moments(&mut self, late: Vec<u64>) {
        let now = self.now().running;
        for number in late {
            let item = &self.queue[&number];
            let (moment, missed) = self.work_out_late(item.asked);
            let next_time = !missed && self.has_gone_by(item.asked);
            let (from, to) = (None, moment.map(|at| self.clock.place(at)));
            let is = to.map(|at| self.clock.map().bar_beat(at.song));
            let who = item.who.clone();
            let item = self.queue.get_mut(&number).expect("it's in the queue");
            (item.moment, item.missed, item.next_time) = (moment, missed, next_time);
            item.due = moment.is_some_and(|at| at <= now);
            (item.held, item.lacks) = (false, Lacks::default());
            self.unlisted.remove(&number);
            let was = None;
            self.tell(&who, number, Told::Moved { from, to, was, is });
        }
    }

    /// A recording can't be heard any more, or has to be loaded again.
    pub fn not_loaded(&mut self, file: &str) {
        self.landing.loses(file);
        self.asks_what_all_lack();
    }

    /// The same for every recording.
    pub(crate) fn nothing_is_loaded(&mut self) {
        self.landing.loses_all();
        self.asks_what_all_lack();
    }

    fn asks_what_all_lack(&mut self) {
        // A cue that's held is asked again whenever anything lands.
        let held = self.queue.iter();
        let held = held.filter(|(_, item)| item.due && item.cue.is_none());
        for number in held.map(|(number, _)| *number).collect::<Vec<_>>() {
            self.ask_what_it_lacks(number, false);
        }
    }

    /// Whether a person's change is held that could perhaps land, but looking for what it needs would have taken too long. Then
    /// [`Stage::looks_on`] goes on with that.
    pub fn is_behind(&self) -> bool {
        self.landing.is_behind() && self.queue.values().any(|item| item.due)
    }

    /// Looks on for what a person's held changes need, for some 10 ms, and lands what it finds. Call it as long as the stage
    /// [is behind](Stage::is_behind) and nobody asks for anything else.
    pub fn looks_on(&mut self) -> Option<Landed> {
        if !self.is_behind() {
            return None;
        }
        self.step_begins();
        let landed = self.settle_what_is_due(true);
        self.notes(None, None, What::Landing);
        landed
    }

    /// Does a little more of working out what everything that's held waits for, and says whether any is left. That's
    /// some milliseconds of work for each held edit, so what someone asked for is answered first. Call it whenever
    /// there's nothing else to do, until it says no.
    ///
    /// Landing never waits for this. If something lands before it's done, it begins again, but only twice in a row:
    /// then it finishes with what it had found, and begins again after that. So even if something lands before every
    /// call, there's a whole list after as many calls as there are held edits, and four more.
    pub fn work_on_the_list(&mut self) -> bool {
        let (landing, queue) = (&mut self.landing, &self.queue);
        self.unlisted.retain(|n| queue.contains_key(n));
        let mut left = self.unlisted.iter().filter(|n| !landing.has_found(**n));
        if let Some(next) = left.next().copied() {
            landing.lacks(next);
            return true;
        }
        if self.unlisted.is_empty() {
            return false;
        }
        // It's whole, so everybody is told at once.
        self.begun_again = 0;
        self.lists += 1;
        for number in std::mem::take(&mut self.unlisted) {
            self.say_what_it_lacks(number);
            if self.landing.forget_old(number) {
                self.unlisted.insert(number);
            }
        }
        !self.unlisted.is_empty()
    }

    /// Tries once more to land what's held, and has all that it waits for worked out again. For the tests: nothing should come of
    /// it, because whatever lands does this already where it can matter.
    pub fn asks_all_held_again(&mut self) -> Option<Landed> {
        self.landing.forget_what_was_found();
        self.landing.looks_from_the_start();
        let mut landed = self.settle_what_is_due(true);
        while landed.is_none() && self.is_behind() {
            landed = self.looks_on();
        }
        landed
    }

    /// How often everything that held edits wait for has been worked out. When it's one more, there's a new whole list.
    pub fn lists(&self) -> u64 {
        self.lists
    }

    /// Everything that's waiting, the next to land first. What the held ones need is as it was when that was last
    /// worked out, less what has gone since. [`Stage::work_on_the_list`] brings it up to date.
    pub fn waiting(&self) -> Vec<Waiting> {
        let files = self.landing.files_to_come();
        let mut all: Vec<Waiting> = {
            let too_late = self.too_late();
            let line = |n: &u64| self.line(*n, &files, too_late.as_ref());
            self.queue.keys().map(line).collect()
        };
        all.sort_by_key(|w| (w.lands.is_none(), w.lands.map(|at| at.running), w.number));
        all
    }

    /// Whether this waiting edit has nothing left to do when it lands. It was heard early, such as when a person brought it
    /// back, or someone has changed the same things since. Then nobody has to be told that it's waiting. That's as things are to
    /// come: an undo that lands before it can leave it something to do again. Whoever needs to know how it is right now asks
    /// `landing`.
    pub fn is_settled(&self, number: u64) -> bool {
        self.landing.is_settled(number) && !self.will_wait_again(number)
    }

    fn will_wait_again(&self, number: u64) -> bool {
        let Some(own) = self.queue.get(&number) else {
            return false;
        };
        // One that's held can land after any other.
        let own = own.moment.filter(|_| !own.due);
        let lands_before = |other: u64| {
            let moment = self.queue.get(&other).and_then(|item| item.moment);
            other != number && moment.is_some_and(|at| own.is_none_or(|own| at < own))
        };
        self.landing.will_wait_again(number, lands_before)
    }

    /// Whether they have an edit or a cue waiting. It costs next to nothing, unlike the whole list.
    pub fn has_waiting(&self, who: &Who) -> bool {
        self.queue.values().any(|item| item.who == *who)
    }

    /// `too_late`: what the song stops before, from [`Stage::too_late`].
    pub(crate) fn line(
        &self,
        number: u64,
        files: &BTreeMap<u64, BTreeSet<Arc<str>>>,
        too_late: Option<&TooLate>,
    ) -> Waiting {
        let item = &self.queue[&number];
        let title = item.cue.as_ref().map(|cue| cue.title.clone());
        let title = title.unwrap_or_else(|| self.change(number).shown_title().into());
        let moment = item.moment.filter(|_| !item.due);
        // What lands with one that's held can put another recording in the place of its own.
        let own = files.get(&number).filter(|_| !item.due);
        let loading = own.unwrap_or(&item.lacks.files).iter().cloned();
        let needs = item.lacks.changes.iter();
        let needs = needs.filter(|n| self.queue.contains_key(n));
        let needs: Vec<u64> = needs.copied().collect();
        let loading: Vec<Arc<str>> = loading.collect();
        let undone_by = self.song.undone_by(number).map(|undo| UndoneBy {
            number: undo,
            who: self.change(undo).by.who.clone(),
        });
        let too_late = too_late.filter(|all| all.numbers.contains(&number));
        let ends_first = too_late.map(|all| all.ends);
        let moment = moment.filter(|_| ends_first.is_none());
        let lands = moment.map(|at| self.will_be_at(at));
        let ramps = item.acts().filter_map(|act| match act {
            Act::Ramp { over, .. } | Act::RampTempo { over, .. } => Some(*over),
            _ => None,
        });
        let ramp_ends = lands.and_then(|at| {
            let ends = ramps.map(|over| Ticks(at.running.0 + self.long(over, at.song).0));
            ends.max()
        });
        Waiting {
            number,
            who: item.who.clone(),
            title,
            tracks: item.tracks.clone(),
            is_cue: item.cue.is_some(),
            acts: item.cue.as_ref().map_or(vec![], |cue| cue.acts.clone()),
            asked: item.asked,
            lands,
            ends_first,
            ramp_ends,
            held: item.due,
            // Whatever is held needs something.
            worked_out: !item.due || !needs.is_empty() || !loading.is_empty(),
            needs,
            loading,
            undone_by,
            makes: match item.cue {
                Some(_) => vec![],
                None => self.made_by(number),
            },
        }
    }

    /// What this edit makes that's still in the song, without what's inside something it also makes.
    fn made_by(&self, number: u64) -> Vec<Id> {
        let records = self.song.records();
        let facts = self.change(number).facts.iter();
        let made = facts.filter_map(|fact| match fact {
            song::Fact::Made(id, _) => Some((*id, records.get(*id)?.owner())),
            _ => None,
        });
        let made: BTreeMap<Id, Option<Id>> = made.collect();
        let is_inside = |owner: &Option<Id>| owner.is_some_and(|owner| made.contains_key(&owner));
        let outer = made.iter().filter(|(_, owner)| !is_inside(owner));
        outer.map(|(id, _)| *id).collect()
    }

    /// The oldest edit that's waiting, or that landed in the last ten minutes of playing. Only what's before it can be
    /// tidied in the history. If there's none, everything can.
    pub fn oldest_to_keep(&self) -> Option<u64> {
        let edits = self.queue.iter().filter(|(_, item)| item.cue.is_none());
        let waiting = edits.map(|(number, _)| *number);
        let recent = self.recent.iter().filter(|(at, _)| self.is_recent(*at));
        waiting.chain(recent.map(|(_, number)| *number)).min()
    }

    fn is_recent(&self, played: i64) -> bool {
        (self.clock.played() - played) as f64 <= KEPT * self.clock.rate()
    }

    pub(crate) fn note_landed(&mut self, numbers: impl IntoIterator<Item = u64>) {
        while let Some((at, _)) = self.recent.front()
            && !self.is_recent(*at)
        {
            self.recent.pop_front();
        }
        let played = self.clock.played();
        self.recent.extend(numbers.into_iter().map(|n| (played, n)));
    }

    /// The waiting change that makes this clip, if it isn't there yet.
    pub fn maker(&self, clip: Id) -> Option<u64> {
        if self.sound().get(clip).is_some() || self.song.records().get(clip).is_none() {
            return None;
        }
        // Undoing its removal makes it too, so the newest is what it is now.
        let waiting = self.queue.iter().rev();
        let mut edits = waiting.filter(|(_, item)| item.cue.is_none());
        let makes = |fact: &song::Fact| matches!(fact, song::Fact::Made(made, _) if *made == clip);
        let maker = edits.find(|(number, _)| self.change(**number).facts.iter().any(makes));
        maker.map(|(number, _)| *number)
    }

    /// The files that edits still waiting give a sample. Another one that waits can take it out of the song again, so neither
    /// the song nor what's sounding need have it.
    pub fn recordings_to_come(&self) -> BTreeSet<&str> {
        let edits = self.queue.iter().filter(|(_, item)| item.cue.is_none());
        let facts = edits.flat_map(|(number, _)| &self.change(*number).facts);
        let files = facts.filter(|fact| fact.id().kind() == Kind::Sample);
        let files = files.filter_map(|fact| match fact {
            song::Fact::Set { field, now, .. } => {
                now.as_ref().filter(|_| field.to_string() == "file")?.text()
            }
            song::Fact::Made(_, record) => record.get("file")?.text(),
            song::Fact::Gone(..) => None,
        });
        files.collect()
    }

    pub(crate) fn tell(&mut self, to: &Who, number: u64, what: Told) {
        let to = to.clone();
        self.news.push(News { to, number, what });
    }

    pub(crate) fn change(&self, number: u64) -> &Change {
        self.song.change(number).expect("the song has every edit")
    }
}
