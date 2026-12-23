use crate::clock::Clock;
use crate::landing::{Done, Lacks, Landing};
use crate::{Landed, News, Place, Told, Waiting, When};
use song::{Change, Id, Records, Song, Who};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use time::{Ticks, TimeMap};

/// How long what has landed is kept out of tidying the history, in seconds of playing.
const KEPT: f64 = 600.0;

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
    /// The clip each track plays from the grid, and the running tick it began on.
    pub(crate) launched: BTreeMap<Id, (Id, Ticks)>,
    /// What landed in the last ten minutes of playing, with how many samples had been played.
    recent: VecDeque<(i64, u64)>,
    news: Vec<News>,
    /// The edits that are held and whose lines in the list are still to be worked out.
    pub(crate) unlisted: BTreeSet<u64>,
    /// How often that has begun again before it was finished.
    pub(crate) begun_again: usize,
    /// How often it has been finished.
    lists: u64,
}

/// One thing in the queue: an edit or a cue.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub who: Who,
    pub person: bool,
    pub asked: When,
    /// The bar it asked for went by while its recording was loading, so it's for the next bar instead.
    pub missed: bool,
    /// What a cue is called. An edit has none: the song has its title.
    pub cue: Option<String>,
    pub tracks: Vec<Id>,
    pub clips: Vec<Id>,
    /// The running tick it lands on. `None` if the song never gets there.
    pub moment: Option<Ticks>,
    /// Its moment has come, and it lands as soon as it can.
    pub due: bool,
    /// It was due, and couldn't land.
    pub held: bool,
    /// What it lacked when the list was last worked out.
    pub lacks: Lacks,
}

impl Stage {
    /// Everything in the song is sounding, playback is paused at the start, and no recording is loaded yet.
    pub fn new(song: Song, samples_a_second: f64) -> Stage {
        Stage {
            landing: Landing::new(song.records().clone()),
            clock: Clock::new(song.records(), samples_a_second),
            song,
            queue: BTreeMap::new(),
            launched: BTreeMap::new(),
            recent: VecDeque::new(),
            news: vec![],
            unlisted: BTreeSet::new(),
            begun_again: 0,
            lists: 0,
        }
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

    /// The copy that's sounding: only what has landed.
    pub fn sound(&self) -> &Records {
        self.landing.sound()
    }

    /// The first place that hasn't been played.
    pub fn now(&self) -> Place {
        self.clock.now()
    }

    /// The bars and tempos that are sounding.
    pub fn time_map(&self) -> &TimeMap {
        self.clock.map()
    }

    /// How long until then, in seconds of playing.
    pub fn seconds_until(&self, place: Place) -> f64 {
        (place.sample - self.clock.played()) as f64 / self.clock.rate()
    }

    pub fn is_playing(&self) -> bool {
        self.clock.playing
    }

    /// What there is to tell people and agents since this was last asked.
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Starts from where the song is.
    pub fn play(&mut self) {
        self.clock.playing = true;
        let before = self.clock.clone();
        self.work_out_again(&before, self.now().running);
    }

    /// What's waiting goes on waiting.
    pub fn pause(&mut self) {
        self.clock.playing = false;
    }

    /// Goes to another place in the song, before anything more is played.
    pub fn jump(&mut self, to: Ticks) {
        self.change_course(to, self.clock.round());
    }

    /// Goes round from the first to the second again and again, once the song gets there. Starting after it never does.
    pub fn go_round(&mut self, round: Option<(Ticks, Ticks)>) {
        self.change_course(self.now().song, round);
    }

    fn change_course(&mut self, to: Ticks, round: Option<(Ticks, Ticks)>) {
        let before = self.clock.clone();
        self.clock.jump(to, round);
        self.work_out_again(&before, self.now().running);
    }

    /// Plays up to this many samples in all, not including the last, and lands everything whose moment is in there.
    /// Does nothing while paused.
    pub fn play_to(&mut self, sample: i64) -> Vec<Landed> {
        self.run(sample).0
    }

    /// What would land if it played on up to this many samples in all, and exactly where, as things are now. Nothing
    /// changes.
    pub fn coming(&mut self, sample: i64) -> Vec<Landed> {
        let queue = self.queue.clone();
        let (clock, recent) = (self.clock.clone(), self.recent.clone());
        let news = std::mem::take(&mut self.news);
        let (looks, unlisted) = (self.landing.looks(), self.unlisted.clone());
        let begun_again = self.begun_again;
        let (landed, done) = self.run(sample);
        for done in done.into_iter().rev() {
            self.landing.take_back(done);
        }
        (self.queue, self.clock) = (queue, clock);
        (self.recent, self.news) = (recent, news);
        self.landing.put_looks_back(looks);
        (self.unlisted, self.begun_again) = (unlisted, begun_again);
        landed
    }

    fn run(&mut self, sample: i64) -> (Vec<Landed>, Vec<Done>) {
        let (mut landed, mut done) = (vec![], vec![]);
        if !self.is_playing() {
            return (landed, done);
        }
        loop {
            // A new tempo can land on the way, so the end is worked out each time.
            let end = self.clock.first_tick(sample);
            let waiting = self.queue.values().filter(|item| !item.due);
            let next = waiting.filter_map(|item| item.moment).min();
            let Some(at) = next.filter(|at| *at < end) else {
                break;
            };
            let place = self.clock.place(at);
            self.clock.played_to(place.sample);
            for item in self.queue.values_mut() {
                item.due |= item.moment.is_some_and(|moment| moment <= at);
            }
            let (now, more) = self.settle(place, false);
            landed.extend(now);
            done.extend(more);
        }
        self.clock.played_to(sample);
        (landed, done)
    }

    /// These recordings are ready to be heard. An agent's edit that waited only for them gets a new moment. A person's
    /// lands.
    ///
    /// That depends on exactly what each edit still lacks. If the list isn't finished, it's worked out here for every
    /// held edit of an agent's that's left, which can take some hundred milliseconds when many hang together. So tell
    /// it about recordings after [`Stage::work_on_the_list`], and about all that have arrived at once.
    pub fn loaded(&mut self, files: &[&str]) -> Option<Landed> {
        let is_new = files
            .iter()
            .any(|file| !self.landing.loaded.contains(*file));
        let mut late = vec![];
        for (number, item) in &mut self.queue {
            let can_be_late = !item.person && self.clock.playing && item.asked != When::Now;
            let mut lacks = item.lacks.files.clone();
            // This decides when it lands, so it can't wait for the list.
            if is_new && item.due && can_be_late && self.unlisted.contains(number) {
                self.landing.forget_old(*number);
                lacks = self.landing.lacks(*number).files;
            }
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
        self.landing.loaded.extend(files);
        let now = self.now().running;
        for number in late {
            let item = &self.queue[&number];
            let (moment, missed) = self.work_out_late(item.asked, &item.clips);
            let (from, to) = (None, moment.map(|at| self.clock.place(at)));
            let who = item.who.clone();
            let item = self.queue.get_mut(&number).expect("it's in the queue");
            (item.moment, item.missed) = (moment, missed);
            item.due = moment.is_some_and(|at| at <= now);
            (item.held, item.lacks) = (false, Lacks::default());
            self.unlisted.remove(&number);
            self.tell(&who, number, Told::Moved { from, to });
        }
        self.settle_what_is_due(true)
    }

    /// A recording can't be heard any more, or has to be loaded again.
    pub fn not_loaded(&mut self, file: &str) {
        self.landing.loaded.remove(file);
        let held = self.queue.iter().filter(|(_, item)| item.due);
        for number in held.map(|(number, _)| *number).collect::<Vec<_>>() {
            self.ask_what_it_lacks(number, false);
        }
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

    /// Which clip of the grid a track plays, and the running tick it began on. Nothing for the timeline.
    pub fn plays_from_grid(&mut self, track: Id, clip: Option<(Id, Ticks)>) {
        match clip {
            Some(clip) => self.launched.insert(track, clip),
            None => self.launched.remove(&track),
        };
    }

    /// How often everything that held edits wait for has been worked out. When it's one more, there's a new whole list.
    pub fn lists(&self) -> u64 {
        self.lists
    }

    /// Everything that's waiting, the next to land first. What the held ones need is as it was when that was last
    /// worked out, less what has gone since. [`Stage::work_on_the_list`] brings it up to date.
    pub fn waiting(&self) -> Vec<Waiting> {
        let files = self.landing.files_to_come();
        let mut all: Vec<Waiting> = self.queue.keys().map(|n| self.line(*n, &files)).collect();
        all.sort_by_key(|w| (w.lands.is_none(), w.lands.map(|at| at.running), w.number));
        all
    }

    /// Whether this edit is still in the list and nobody will ever hear it, because it's undone before it lands, or as
    /// it does. For one that's held it isn't known: what it needs can be there before it's undone.
    pub fn is_never_heard(&self, number: u64) -> bool {
        if !self.queue.contains_key(&number) || self.song.undone_by(number).is_none() {
            return false;
        }
        // It, its undo, the undo of that, and so on: each of them turns it off or on again. At every moment the newest
        // that has landed counts.
        let mut turns = vec![number];
        for change in self.song.since(number) {
            if change.undoes.iter().any(|undone| turns.contains(undone)) {
                turns.push(change.number);
            }
        }
        let mut moments = vec![];
        for (turn, number) in turns.iter().enumerate() {
            match self.queue.get(number) {
                Some(item) if item.due => return false,
                Some(item) => moments.extend(item.moment.map(|at| (at, turn))),
                // An undo can land and leave what it undid in the list, with nothing left to do.
                None => moments.push((Ticks(i64::MIN), turn)),
            }
        }
        let newest = |now: Ticks| {
            let landed = moments.iter().filter(|(at, _)| *at <= now);
            landed.map(|(_, turn)| *turn).max()
        };
        let is_off = |(at, _): &(Ticks, usize)| newest(*at).is_some_and(|turn| turn % 2 == 1);
        !moments.is_empty() && moments.iter().all(is_off)
    }

    /// Whether this edit is still in the list with nothing left to do when it lands. It was heard early, such as when a
    /// person brought it back, or someone has changed the same things since.
    pub fn is_settled(&self, number: u64) -> bool {
        self.landing.is_settled(number)
    }

    /// Whether nothing will be heard of this line of the list: it's never heard itself, or all it does is take back, or
    /// bring back and take back again, what is never heard. A person has nothing to wait for then.
    pub fn comes_to_nothing(&self, number: u64) -> bool {
        if self.is_never_heard(number) || self.is_settled(number) {
            return true;
        }
        let mut left = vec![number];
        while let Some(number) = left.pop() {
            let Some(change) = self.song.change(number) else {
                return false; // a cue
            };
            if change.undoes.is_empty() && !self.is_never_heard(number) {
                return false;
            }
            left.extend(&change.undoes);
        }
        true
    }

    pub(crate) fn line(&self, number: u64, files: &BTreeMap<u64, BTreeSet<Arc<str>>>) -> Waiting {
        let item = &self.queue[&number];
        let title = item.cue.clone();
        let title = title.unwrap_or_else(|| self.change(number).shown_title().into());
        let moment = item.moment.filter(|_| !item.due);
        // What lands with one that's held can put another recording in the place of its own.
        let own = files.get(&number).filter(|_| !item.due);
        let loading = own.unwrap_or(&item.lacks.files).iter().cloned();
        let needs = item.lacks.changes.iter();
        let needs = needs.filter(|n| self.queue.contains_key(n));
        let needs: Vec<u64> = needs.copied().collect();
        let loading: Vec<Arc<str>> = loading.collect();
        Waiting {
            number,
            who: item.who.clone(),
            title,
            tracks: item.tracks.clone(),
            is_cue: item.cue.is_some(),
            asked: item.asked,
            lands: moment.map(|at| self.clock.place(at)),
            held: item.due,
            // Whatever is held needs something.
            worked_out: !item.due || !needs.is_empty() || !loading.is_empty(),
            needs,
            loading,
        }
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

    pub(crate) fn tell(&mut self, to: &Who, number: u64, what: Told) {
        let to = to.clone();
        self.news.push(News { to, number, what });
    }

    pub(crate) fn change(&self, number: u64) -> &Change {
        self.song.change(number).expect("the song has every edit")
    }
}
