exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
import re
S='crates/stage/src/'; T='crates/stage/tests/'
sub(S+'stage.rs',[
("""    /// A recording is ready to be heard. An agent's edit that waited only for that gets a new moment. A person's lands.
    pub fn loaded(&mut self, file: &str) -> Option<Landed> {
        let is_new = !self.landing.loaded.contains(file);
""","""    /// These recordings are ready to be heard. An agent's edit that waited only for them gets a new moment. A person's
    /// lands.
    ///
    /// That depends on exactly what each edit still lacks. If the list isn't finished, it's worked out here for every
    /// held edit of an agent's that's left, which can take some hundred milliseconds when many hang together. So tell
    /// it about recordings after [`Stage::work_on_the_list`], and about all that have arrived at once.
    pub fn loaded(&mut self, files: &[&str]) -> Option<Landed> {
        let is_new = files.iter().any(|file| !self.landing.loaded.contains(*file));
"""),
("""            let mut files = item.lacks.files.clone();
""","""            let mut lacks = item.lacks.files.clone();
"""),
("""                files = self.landing.lacks(*number).files;
            }
            let waited = item.due && files.remove(file);
            item.lacks.files.remove(file);
            // Even if it's held for others too: they may land right now, and it shouldn't.
            if waited && files.is_empty() && can_be_late {
""","""                lacks = self.landing.lacks(*number).files;
            }
            let waited = item.due && !lacks.is_empty();
            for file in files {
                lacks.remove(*file);
                item.lacks.files.remove(*file);
            }
            // Even if it's held for others too: they may land right now, and it shouldn't.
            if waited && lacks.is_empty() && can_be_late {
"""),
("""        self.landing.loaded.insert(file.into());
        let now =""","""        let files = files.iter().map(|file| Arc::from(*file));
        self.landing.loaded.extend(files);
        let now ="""),
("""    /// Landing never waits for this. If something lands before it's done, it begins again, but only twice in a row:
    /// then it finishes with what it had found, and begins again after that.
""","""    /// Landing never waits for this. If something lands before it's done, it begins again, but only twice in a row:
    /// then it finishes with what it had found, and begins again after that. So even if something lands before every
    /// call, there's a whole list after as many calls as there are held edits, and four more.
"""),
("""        let needs = needs.filter(|n| self.queue.contains_key(n));
        Waiting {
""","""        let needs = needs.filter(|n| self.queue.contains_key(n));
        let needs: Vec<u64> = needs.copied().collect();
        let loading: Vec<Arc<str>> = loading.collect();
        Waiting {
"""),
("            needs: needs.copied().collect(),\n            loading: loading.collect(),\n","            // Whatever is held needs something.\n            worked_out: !item.due || !needs.is_empty() || !loading.is_empty(),\n            needs,\n            loading,\n"),
])
sub(S+'said.rs',[
("""    /// The changes that have to land first. For one that's held, this and `loading` can both be empty for a moment,
    /// until [`Stage::work_on_the_list`](crate::Stage::work_on_the_list) has got to it.
    pub needs""","""    /// Whether what it needs is known. For one that's held it isn't for a moment, until
    /// [`Stage::work_on_the_list`](crate::Stage::work_on_the_list) has finished, and then the next two are empty.
    pub worked_out: bool,
    /// The changes that have to land first.
    pub needs"""),
])
for f in ['moments.rs','list.rs','sessions.rs']:
    p=T+f; s=open(p).read()
    s=re.sub(r'\.loaded\(((?:[^()]|\([^()]*(?:\([^()]*\))?[^()]*\))*)\)', lambda m: m.group(0) if m.group(1).startswith('&[') else '.loaded(&['+m.group(1)+'])', s)
    s=s.replace('.not_loaded(&[','.NOT(') if False else s
    open(p,'w').write(s)
p='crates/stage/examples/speed.rs'; s=open(p).read()
s=s.replace('stage.loaded("49.wav")','stage.loaded(&["49.wav"])').replace('stage.loaded(&format!("{n}.wav"));','stage.loaded(&[&format!("{n}.wav")]);'); open(p,'w').write(s)
sub(T+'list.rs',[
("            assert!(line.held && line.needs.is_empty() && line.loading.is_empty());\n","            assert!(line.held && !line.worked_out);\n            assert!(line.needs.is_empty() && line.loading.is_empty());\n"),
("            line.held && line.needs == needs","            line.held && line.worked_out && line.needs == needs"),
("""        // It begins again twice, with one worked out each time, and then goes through all of them.
        assert!(without <= MANY + 4,""","""        // As it promises. It begins again twice, and then goes through all of them.
        assert!(without < MANY + 4,"""),
("""#[test]
fn looking_ahead""","""#[test]
fn recordings_that_load_together_are_looked_at_together() {
    let mut t = held();
    t.stage.work_on_the_list();
    let files: Vec<String> = (1..MANY).map(file).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(t.stage.loaded(&files), None);
    // All but the first are ready, and land together at the next bar. The first still needs its own.
    let landed = t.stage.play_to(2 * SAMPLES + 1);
    assert_eq!(landed.len(), 1);
    let mut edits = t.edits[1..].to_vec();
    edits.sort();
    assert_eq!(landed[0].edits, edits);
    finish(&mut t.stage);
    let line = t.line(0);
    assert_eq!((line.needs, line.loading), (vec![], vec![file(0).as_str().into()]));
}

#[test]
fn looking_ahead"""),
])
sub(T+'sessions.rs',[
("            stage: Both::new(Stage::new(song, RATE), seed),\n","            stage: Both::new(Stage::new(song, RATE), seed, !FOUND.contains(&seed)),\n"),
("""        let files: Vec<_> = files.collect();
        let Some(file) = self.dice.pick(files) else {
            return;
        };
        self.loaded.insert(file.to_string());
""","""        let files: Vec<_> = files.collect();
        let Some(file) = self.dice.pick(files.clone()) else {
            return;
        };
        // One of them, or now and then all at once.
        let files: BTreeSet<_> = match self.stage.all_at_once() {
            true => files.into_iter().collect(),
            false => [file].into(),
        };
        self.loaded.extend(files.iter().map(|file| file.to_string()));
"""),
("""            .filter(|w| w.loading == [file.clone()]);
""","""            .filter(|w| !w.loading.is_empty() && w.loading.iter().all(|f| files.contains(f)));
"""),
])
p=T+'sessions.rs'; s=open(p).read()
s=s.replace("let landed = self.stage.loaded(&[&file]);","let names: Vec<&str> = files.iter().map(|file| &**file).collect();\n        let landed = self.stage.loaded(&names);"); open(p,'w').write(s)
p=T+'common/both.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,a
    s=s.replace(a,b)
r("""    /// What the second one has told since this was last asked.
    told: Vec<News>,
}""","""    several: bool,
    /// What each has told since this was last asked.
    news: [Vec<News>; 2],
    /// What each last told of what an edit waits for.
    told: [BTreeMap<u64, (Vec<u64>, Vec<Arc<str>>)>; 2],
    loaded: HashSet<Arc<str>>,
}""")
r("use std::ops::Deref;","use std::collections::{BTreeMap, HashSet};\nuse std::ops::Deref;\nuse std::sync::Arc;")
r("    pub fn new(stage: Stage, seed: u64) -> Both {","    /// `several` if recordings may load together.\n    pub fn new(stage: Stage, seed: u64, several: bool) -> Both {")
r("            told: vec![],\n","            several,\n            news: Default::default(),\n            told: Default::default(),\n            loaded: HashSet::new(),\n")
r("""                finish(&mut self.halfway);
                assert_eq!(self.halfway.waiting(), self.finished.waiting());
                false
            }
        };
        self.told.extend(self.halfway.take_news());
        answer
    }
""","""                finish(&mut self.halfway);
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
        assert_eq!(self.halfway.waiting(), list);
        for line in list.iter().filter(|line| line.held) {
            assert!(line.worked_out, "{line:?}");
            for told in &self.told {
                let (needs, loading) = &told[&line.number];
                // One that has loaded since is just left out.
                let loading = loading.iter().filter(|file| !self.loaded.contains(*file));
                assert_eq!(*needs, line.needs, "{line:?}");
                assert!(loading.eq(&line.loading), "{line:?}, but told {told:?}");
            }
        }
    }

    /// Whether everything that's loading loads now.
    pub fn all_at_once(&mut self) -> bool {
        self.several && self.dice.one_in(3)
    }
""")
r("""    pub fn loaded(&mut self, file: &str) -> Option<Landed> {
        let was = self.has_more;
        let answer = self.both(|stage| stage.loaded(file));
""","""    pub fn loaded(&mut self, files: &[&str]) -> Option<Landed> {
        let was = self.has_more;
        self.loaded.extend(files.iter().map(|file| Arc::from(*file)));
        let answer = self.both(|stage| stage.loaded(files));
""")
r("        self.both(|stage| stage.not_loaded(file));\n","        self.loaded.remove(file);\n        self.both(|stage| stage.not_loaded(file));\n")
r("""        let news = self.finished.take_news();
        let told = std::mem::take(&mut self.told);
        assert_eq!(but_waits(&told), but_waits(&news));
        news
""","""        let [news, halfway] = std::mem::take(&mut self.news);
        assert_eq!(but_waits(&halfway), but_waits(&news));
        news
""")
r("""    /// Everything that's only looked at""","") if False else None
r("""        finish(&mut self.halfway);
        let lists: [Vec<Waiting>; 2] = [self.halfway.waiting(), self.finished.waiting()];
        assert_eq!(lists[0], lists[1]);
""","""        finish(&mut self.halfway);
        assert_eq!(self.halfway.waiting(), []);
""")
s=s.replace("Stage, Told, Waiting};","Stage, Told};")
open(p,'w').write(s)
sub('plan/core.md',[
("- **Launching a clip whose recordings are still loading**","""- **What someone asks for is answered and lands first. What the held edits wait for is worked out after that,** one edit at a time, whenever nothing else is asked. The list always shows what's waiting now, and what each held one needed when that was last worked out as a whole. One that hasn't been worked out yet says so. Edits that keep coming can't hold the list back for long: it begins again only twice in a row. Recordings that have loaded are told last, all together.
- **Launching a clip whose recordings are still loading**"""),
])
