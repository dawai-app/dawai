//! Two stages that are asked the same. One always works out the whole list at once. The other is interrupted halfway,
//! at random. Whatever they do and answer has to be the same, and so does the list once both have finished it.
use super::finds;
use players::{Gave, Stopped};
use song::random::Dice;
use song::{By, Id, Song, Step};
use stage::{Act, Ask, Asked, Cancelled, Landed, News, OnTrack, Refused, Stage, Told};
use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;
use time::Ticks;

/// Two of these are compared by how they're written out, beside it.
#[derive(Debug)]
struct Whole(players::Ask);

impl PartialEq for Whole {
    fn eq(&self, _: &Whole) -> bool {
        true
    }
}

pub fn finish(stage: &mut Stage) {
    while stage.work_on_the_list() {}
}

#[derive(Clone)]
pub struct Both {
    finished: Stage,
    halfway: Stage,
    /// Its own, so that the sessions stay what they were.
    dice: Dice,
    /// The second one still had some of the list to do when it was last asked for something.
    pub interrupted: u64,
    /// Something landed just then.
    pub landed_halfway: u64,
    has_more: bool,
    several: bool,
    /// What each has told since this was last asked.
    news: [Vec<News>; 2],
    /// What each last told of what an edit waits for.
    told: [BTreeMap<u64, (Vec<u64>, Vec<Arc<str>>)>; 2],
}

/// Everything that's only looked at is the same in both.
impl Deref for Both {
    type Target = Stage;
    fn deref(&self) -> &Stage {
        &self.finished
    }
}

/// What a held edit waits for can be told later, or not at all if it has changed again by then.
fn but_waits(news: &[News]) -> Vec<&News> {
    let waits = |n: &&News| !matches!(n.what, Told::Waits { .. });
    news.iter().filter(waits).collect()
}

impl Both {
    /// `several` if recordings may load together.
    pub fn new(stage: Stage, seed: u64, several: bool) -> Both {
        Both {
            halfway: stage.clone(),
            finished: stage,
            dice: Dice::new(seed),
            interrupted: 0,
            landed_halfway: 0,
            has_more: false,
            several,
            news: Default::default(),
            told: Default::default(),
        }
    }

    fn both<T: PartialEq + std::fmt::Debug>(&mut self, ask: impl Fn(&mut Stage) -> T) -> T {
        let sound = self.finished.song().since(0).count();
        let answer = ask(&mut self.finished);
        assert_eq!(ask(&mut self.halfway), answer, "after {sound} changes");
        self.interrupted += u64::from(self.has_more);
        finish(&mut self.finished);
        self.has_more = match self.dice.whole(1, 4) {
            // Not even one, so nothing may count on it.
            1 => {
                let mut one_more = self.halfway.clone();
                one_more.work_on_the_list() || one_more.lists() > self.halfway.lists()
            }
            2 => self.halfway.work_on_the_list(),
            3 => (0..self.dice.whole(2, 5)).all(|_| self.halfway.work_on_the_list()),
            _ => {
                finish(&mut self.halfway);
                false
            }
        };
        let news = [self.finished.take_news(), self.halfway.take_news()];
        for (n, news) in news.into_iter().enumerate() {
            for one in &news {
                if let Told::Waits { needs, loading } = &one.what {
                    let waits = (needs.clone(), loading.clone());
                    self.told[n].insert(one.number, waits);
                }
            }
            self.news[n].extend(news);
        }
        if !self.has_more {
            self.rests();
        }
        if self.dice.one_in(8) {
            let far = self.dice.whole(1, 400_000);
            self.coming(self.finished.now().sample + far);
        }
        answer
    }

    /// Both have finished: the lists are the same, and the last that was told of each held edit is what it says.
    fn rests(&self) {
        let list = self.finished.waiting();
        let odd = list.iter().filter(|l| l.held).find(|l| {
            !l.worked_out || self.told.iter().any(|t| t.get(&l.number) != Some(&(l.needs.clone(), l.loading.clone())))
        });
        if let Some(line) = odd {
            println!("ODD {line:?} told {:?}", self.told.iter().map(|t| t.get(&line.number)).collect::<Vec<_>>());
            for w in &list { println!("  waits #{} {:?} asked {} lands {:?} held {} needs {:?} loading {:?} cue {}", w.number, w.title, w.asked, w.lands.map(|a| a.running), w.held, w.needs, w.loading, w.is_cue); }
            println!("  news {:?}", self.news);
            let ids: std::collections::BTreeSet<Id> = self.finished.song().change(line.number).unwrap().facts.iter().map(|f| f.id()).collect();
            for c in self.finished.song().since(0) {
                let owned = |id: Id| self.finished.song().records().get(id).and_then(|r| r.owner());
                let hit = c.facts.iter().any(|f| ids.contains(&f.id()) || owned(f.id()).is_some_and(|o| ids.contains(&o)));
                if hit || c.number + 6 > self.finished.song().since(0).last().unwrap().number { println!("  #{} by {:?} undoes {:?} {:?}", c.number, c.by.who, c.undoes, c.facts); }
            }
        }
        assert_eq!(self.halfway.waiting(), list);
        for line in list.iter().filter(|line| line.held) {
            assert!(line.worked_out, "{line:?}");
            for told in &self.told {
                let (needs, loading) = &told[&line.number];
                assert_eq!(*needs, line.needs, "{line:?}");
                assert_eq!(*loading, line.loading, "{line:?}, but told {told:?}");
            }
        }
    }

    /// Whether everything that's loading loads now.
    pub fn all_at_once(&mut self) -> bool {
        self.several && self.dice.one_in(3)
    }

    fn lands<T>(&mut self, was: bool, answer: T, landed: impl Fn(&T) -> bool) -> T {
        self.landed_halfway += u64::from(was && landed(&answer));
        answer
    }

    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        let was = self.has_more;
        let answer = self.both(|stage| stage.edit(steps.clone(), ask.clone()));
        self.lands(
            was,
            answer,
            |a| matches!(a, Ok(Some(asked)) if asked.landed.is_some()),
        )
    }

    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.both(|stage| stage.undo(number, ask.clone()))
    }

    pub fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.both(|stage| stage.cancel(number, by.clone()))
    }

    pub fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.both(|stage| stage.cue(title, acts.clone(), ask.clone()))
    }

    pub fn loaded(&mut self, files: &[&str]) -> Option<Landed> {
        let was = self.has_more;
        // Nobody is told of this, so it's taken off what they were told. If it has to be loaded again, only those who
        // still need it are told again.
        for (_, loading) in self.told.iter_mut().flat_map(|told| told.values_mut()) {
            loading.retain(|file| !files.contains(&&**file));
        }
        let answer = self.both(|stage| stage.loaded(files));
        self.lands(was, answer, Option::is_some)
    }

    pub fn not_loaded(&mut self, file: &str) {
        self.both(|stage| stage.not_loaded(file));
    }

    pub fn play_to(&mut self, sample: i64) -> Vec<Landed> {
        let was = self.has_more;
        let answer = self.both(|stage| stage.play_to(sample));
        self.lands(was, answer, |landed| !landed.is_empty())
    }

    pub fn coming(&mut self, sample: i64) -> Vec<Landed> {
        // Looking ahead doesn't count as doing anything, so no more of the list is worked out here.
        let answer = self.finished.coming(sample);
        assert_eq!(self.halfway.coming(sample), answer);
        let mut twice = self.halfway.clone();
        finish(&mut twice);
        assert_eq!(twice.waiting(), self.finished.waiting(), "it was disturbed");
        answer
    }

    pub fn play(&mut self) {
        self.both(Stage::play);
    }

    pub fn pause(&mut self) {
        self.both(Stage::pause);
    }

    pub fn jump(&mut self, to: Ticks) {
        self.both(|stage| stage.jump(to));
    }

    pub fn plays_on(&mut self, track: Id, plays: OnTrack) {
        self.both(|stage| stage.plays_on(track, plays.clone()));
    }

    /// The loops to run now, each with its number.
    pub fn loops_to_run(&mut self) -> Vec<(u64, players::Ask)> {
        let all = self.both(|stage| {
            let asks = stage.loops_to_run().into_iter();
            let each = asks.map(|(id, ask)| {
                let says = format!("{ask:?}");
                (id, Whole(ask), says)
            });
            (each.collect::<Vec<_>>(), stage.loops_let_go())
        });
        let each = all.0.into_iter();
        each.map(|(id, ask, _)| (id, ask.0)).collect()
    }

    pub fn loop_came(&mut self, id: u64, went: Result<Gave, Stopped>) -> Option<Landed> {
        self.both(|stage| stage.loop_came(id, went.clone(), &finds))
    }

    pub fn make_steps<T>(&mut self, make: impl FnOnce(&mut Song) -> T) -> T {
        let made = self.finished.make_steps(make);
        let song = self.finished.song().clone();
        // So that both have given away the same ids.
        self.halfway.make_steps(|its| *its = song);
        made
    }

    pub fn take_news(&mut self) -> Vec<News> {
        let [news, halfway] = std::mem::take(&mut self.news);
        assert_eq!(but_waits(&halfway), but_waits(&news));
        news
    }

    /// The end of a session: nothing is left over in either.
    pub fn is_the_same(&mut self) {
        finish(&mut self.halfway);
        assert_eq!(self.halfway.waiting(), []);
        assert!(self.halfway.sound() == self.finished.sound());
        assert!(self.halfway.song().records() == self.finished.song().records());
    }
}
