exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
S='crates/stage/src/'
sub(S+'landing.rs',[
("""    /// What each held change needs, until something lands or is taken back.
    needs: HashMap<u64, BTreeSet<u64>>,
""","""    /// What each held change needs, as far as that has been worked out.
    looks: HashMap<u64, Look>,
"""),
("""/// How many ways a search""","""/// Working out what a held change needs. That can take some milliseconds for each, so it's asked for at once and done
/// later. What comes in between doesn't change the answer.
#[derive(Clone, Debug)]
struct Look {
    /// The newest change there was when it was asked for. Those after it aren't looked at.
    newest: u64,
    /// The change itself and those it needs.
    found: Option<BTreeSet<u64>>,
    /// Something has landed or been taken back since. The answer stands until it's asked for again.
    passed: bool,
    /// It was asked for again, and what had been found was kept, so that there's a list at all.
    old: bool,
}

/// How many ways a search"""),
("            needs: HashMap::new(),\n","            looks: HashMap::new(),\n"),
("""        self.needs.clear();
        let change = self.pending.remove(&number).expect("it was looked up");
""","""        self.pass();
        let change = self.pending.remove(&number).expect("it was looked up");
"""),
("""    pub fn take_back(&mut self, done: Done) {
        self.needs.clear();
        self.put_back(done);
    }
""","""    pub fn take_back(&mut self, done: Done) {
        self.pass();
        self.put_back(done);
    }

    fn pass(&mut self) {
        self.looks.retain(|number, _| self.pending.contains_key(number));
        self.looks.values_mut().for_each(|look| look.passed = true);
    }
"""),
("""        if !done.is_empty() {
            self.needs.clear();
        }
        (done, forward)
""","""        if !done.is_empty() {
            self.pass();
        }
        (done, forward)
"""),
("""    /// Rule 5: what has to happen before this one can land.
    pub fn lacks(&mut self, number: u64) -> Lacks {
        let everything = self.pending.keys().copied().collect();
        // Everything waiting always fits, because that's the song.
        let known = self.needs.get(&number).cloned();
        let set = known
            .or_else(|| self.needed(number, &everything, true))
            .expect("everything together is the song");
        self.needs.insert(number, set.clone());
        let files""","""    /// Asks what has to happen before this one can land, as things are now. With `keep`, what was found before stands
    /// for the time being, if everything it names is still waiting.
    pub fn ask(&mut self, number: u64, keep: bool) {
        let before = self.looks.remove(&number);
        if let Some(look) = before.as_ref().filter(|look| !look.passed) {
            self.looks.insert(number, look.clone());
            return;
        }
        let found = before.and_then(|look| look.found).filter(|_| keep);
        let found = found.filter(|set| set.iter().all(|n| self.pending.contains_key(n)));
        let look = Look {
            newest: self.pending.keys().next_back().copied().unwrap_or(number),
            old: found.is_some(),
            found,
            passed: false,
        };
        self.looks.insert(number, look);
    }

    pub fn has_found(&self, number: u64) -> bool {
        let look = self.looks.get(&number);
        look.is_some_and(|look| look.found.is_some())
    }

    /// Whether the answer is only one that was kept. If so, it's forgotten, and has to be worked out again.
    pub fn forget_old(&mut self, number: u64) -> bool {
        let look = self.looks.get_mut(&number).filter(|look| look.old);
        let is_old = look.is_some();
        if let Some(look) = look {
            (look.found, look.old) = (None, false);
        }
        is_old
    }

    /// Rule 5: what has to happen before this one can land. This is what can take some milliseconds.
    pub fn lacks(&mut self, number: u64) -> Lacks {
        if !self.looks.contains_key(&number) {
            self.ask(number, false);
        }
        let look = &self.looks[&number];
        let set = look.found.clone().unwrap_or_else(|| {
            let newest = look.newest;
            let then = self.pending.range(..=newest).map(|(n, _)| *n).collect();
            // Everything waiting always fits, because that's the song.
            let set = self.needed(number, &then, true).or_else(|| {
                let everything = self.pending.keys().copied().collect();
                self.needed(number, &everything, true)
            });
            set.expect("everything together is the song")
        });
        let set: BTreeSet<u64> = { set.into_iter() }
            .filter(|n| self.pending.contains_key(n))
            .collect();
        if let Some(look) = self.looks.get_mut(&number) {
            look.found = Some(set.clone());
        }
        let files"""),
("""    /// Lands what's due, all together if it can,""","""    /// What's kept of the work on what's held, to put back after looking ahead.
    pub fn looks(&self) -> Looks {
        Looks(self.looks.clone())
    }

    pub fn put_looks_back(&mut self, looks: Looks) {
        self.looks = looks.0;
    }

    /// Lands what's due, all together if it can,"""),
("""/// Why some changes can't land together now.
""","""pub(crate) struct Looks(HashMap<u64, Look>);

/// Why some changes can't land together now.
"""),
])
sub(S+'stage.rs',[
("""    news: Vec<News>,
}

/// One thing""","""    news: Vec<News>,
    /// The edits that are held and whose lines in the list are still to be worked out.
    pub(crate) unlisted: BTreeSet<u64>,
    /// How often that has begun again before it was finished.
    pub(crate) begun_again: usize,
}

/// One thing"""),
("""    pub due: bool,
    pub lacks: Lacks,
}""","""    pub due: bool,
    /// It was due, and couldn't land.
    pub held: bool,
    /// What it lacked when the list was last worked out.
    pub lacks: Lacks,
}"""),
("""            news: vec![],
        }
    }

    /// Every edit""","""            news: vec![],
            unlisted: BTreeSet::new(),
            begun_again: 0,
        }
    }

    /// Every edit"""),
("""        let news = std::mem::take(&mut self.news);
        let (landed, done) = self.run(sample);
""","""        let news = std::mem::take(&mut self.news);
        let (looks, unlisted) = (self.landing.looks(), self.unlisted.clone());
        let begun_again = self.begun_again;
        let (landed, done) = self.run(sample);
"""),
("""        (self.recent, self.news) = (recent, news);
        landed
""","""        (self.recent, self.news) = (recent, news);
        self.landing.put_looks_back(looks);
        (self.unlisted, self.begun_again) = (unlisted, begun_again);
        landed
"""),
("""        self.landing.loaded.insert(file.into());
        let mut late = vec![];
        for (number, item) in &mut self.queue {
            let waited = item.due && item.lacks.files.remove(file);
            // Even if it's held for others too: they may land right now, and it shouldn't.
            let ready = item.lacks.files.is_empty();
            if waited && ready && !item.person && self.clock.playing && item.asked != When::Now {
                late.push(*number);
            }
        }
""","""        let is_new = !self.landing.loaded.contains(file);
        let mut late = vec![];
        for (number, item) in &mut self.queue {
            let can_be_late = !item.person && self.clock.playing && item.asked != When::Now;
            let mut files = item.lacks.files.clone();
            // This decides when it lands, so it can't wait for the list.
            if is_new && item.due && can_be_late && self.unlisted.contains(number) {
                self.landing.forget_old(*number);
                files = self.landing.lacks(*number).files;
            }
            let waited = item.due && files.remove(file);
            item.lacks.files.remove(file);
            // Even if it's held for others too: they may land right now, and it shouldn't.
            if waited && files.is_empty() && can_be_late {
                late.push(*number);
            }
        }
        self.landing.loaded.insert(file.into());
"""),
("""            item.due = moment.is_some_and(|at| at <= now);
            item.lacks = Lacks::default();
""","""            item.due = moment.is_some_and(|at| at <= now);
            (item.held, item.lacks) = (false, Lacks::default());
            self.unlisted.remove(&number);
"""),
("""            self.say_what_it_lacks(number);
        }
    }
""","""            self.ask_what_it_lacks(number, false);
        }
    }

    /// Does a little more of working out what everything that's held waits for, and says whether any is left. That's
    /// some milliseconds of work for each held edit, so what someone asked for is answered first. Call it whenever
    /// there's nothing else to do, until it says no.
    ///
    /// Landing never waits for this. If something lands before it's done, it begins again, but only twice in a row:
    /// then it finishes with what it had found, and begins again after that.
    pub fn work_on_the_list(&mut self) -> bool {
        let (landing, queue) = (&mut self.landing, &self.queue);
        self.unlisted.retain(|n| queue.contains_key(n));
        let mut left = { self.unlisted.iter() }.filter(|n| !landing.has_found(**n));
        if let Some(next) = left.next().copied() {
            let more = left.next().is_some();
            landing.lacks(next);
            if more {
                return true;
            }
        }
        // It's whole, so everybody is told at once.
        self.begun_again = 0;
        for number in std::mem::take(&mut self.unlisted) {
            self.say_what_it_lacks(number);
            if self.landing.forget_old(number) {
                self.unlisted.insert(number);
            }
        }
        !self.unlisted.is_empty()
    }
"""),
("""    /// Everything that's waiting, the next to land first.
""","""    /// Everything that's waiting, the next to land first. What the held ones need is as it was when that was last
    /// worked out, less what has gone since. [`Stage::work_on_the_list`] brings it up to date.
"""),
("""            needs: item.lacks.changes.clone(),
""","""            needs: needs.copied().collect(),
"""),
("""        Waiting {
            number,
            who""","""        let needs = item.lacks.changes.iter();
        let needs = needs.filter(|n| self.queue.contains_key(n));
        Waiting {
            number,
            who"""),
])
sub(S+'said.rs',[
("""    /// The changes that have to land first.
    pub needs""","""    /// The changes that have to land first. For one that's held, this and `loading` can both be empty for a moment,
    /// until [`Stage::work_on_the_list`](crate::Stage::work_on_the_list) has got to it.
    pub needs"""),
])
sub(S+'asking.rs',[
("""            due: asked == When::Now || come,
""","""            due: asked == When::Now || come,
            held: false,
"""),
("""            missed: false,
            due,
""","""            missed: false,
            due,
            held: false,
"""),
("""        let waits = self.queue.contains_key(&number);
""","""        let waits = self.queue.contains_key(&number);
        // The answer says what it waits for, so that can't come later.
        if self.unlisted.contains(&number) {
            self.landing.forget_old(number);
            self.say_what_it_lacks(number);
        }
"""),
])
sub(S+'settle.rs',[
("use crate::landing::{Done, Lacks};","use crate::landing::Done;"),
("""impl Stage {
    /// `held_too`""","""/// How often in a row the list is begun again before it's finished.
const AGAIN: usize = 2;

impl Stage {
    /// `held_too`"""),
("self.queue[number].lacks == Lacks::default()","!self.queue[number].held"),
("""        for number in edits.iter().filter(|number| !landed.contains(number)) {
            self.say_what_it_lacks(*number);
        }
""","""        self.unlisted.retain(|number| !landed.contains(number));
        let held: Vec<u64> = edits.into_iter().filter(|n| !landed.contains(n)).collect();
        let begins_again = !landed.is_empty() && held.iter().any(|n| self.unlisted.contains(n));
        let keep = begins_again && self.begun_again >= AGAIN;
        self.begun_again += usize::from(begins_again);
        for number in held {
            self.ask_what_it_lacks(number, keep);
        }
"""),
("""    pub(crate) fn say_what_it_lacks""","""    /// It's worked out later, by [`Stage::work_on_the_list`].
    pub(crate) fn ask_what_it_lacks(&mut self, number: u64, keep: bool) {
        self.landing.ask(number, keep);
        let item = self.queue.get_mut(&number).expect("it didn't land");
        item.held = true;
        self.unlisted.insert(number);
    }

    pub(crate) fn say_what_it_lacks"""),
])
