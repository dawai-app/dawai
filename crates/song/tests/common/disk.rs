//! A disk that isn't there, which knows what a real one promises. What was written may be gone after a crash, all or part
//! of it, until it was synced. The same goes for what files are called, until the folder was.
use song::saving::Disk;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::ops::Range;

/// A folder is an empty file whose name ends with a `/`.
type Names = BTreeMap<String, usize>;
pub type Failed = BTreeMap<&'static str, usize>;

#[derive(Clone, Debug, Default)]
pub struct Pretend {
    files: Vec<File>,
    names: Names,
    /// The names as they were on disk, and then after each thing done to them since. A crash leaves one of these.
    names_since: Vec<Names>,
    steps: usize,
    /// These steps fail, counted from the first.
    pub fails: Range<usize>,
    /// Those that really did, by what they were to do.
    pub failed: Failed,
    /// How many bytes fit on it, with everything that has a name.
    pub room: Option<usize>,
    /// The disk after each step, if it's asked for, with what the test had to say then.
    pub moments: Option<Vec<Moment>>,
    pub says: Says,
}

#[derive(Clone, Debug)]
pub struct Moment {
    disk: Pretend,
    pub says: Says,
}

/// What has been promised when something is written.
#[derive(Clone, Copy, Debug, Default)]
pub struct Says {
    /// The last change that's said to be saved, and the last that was handed over.
    pub saved: u64,
    pub handed: u64,
    /// The last change and id that may have been given out.
    pub given: (u64, u64),
}

#[derive(Clone, Debug, Default)]
struct File {
    now: Vec<u8>,
    on_disk: Vec<u8>,
    /// A sync failed. The system then forgets what it had to write, and the next sync says all is well.
    forgotten: bool,
}

/// What a crash left of something that wasn't synced.
#[derive(Clone, Copy, Debug)]
pub enum Left {
    /// So many bytes of it are there.
    Part(usize),
    /// Room for all of it, and nothing in that.
    Empty,
    /// Only the second half of it, and nothing before that.
    SecondHalf,
}

impl Pretend {
    /// The same disk, from now on with every moment kept.
    pub fn recording(self) -> Pretend {
        Pretend {
            moments: Some(vec![]),
            ..self
        }
    }

    /// The same disk, no longer full.
    pub fn with_room(&self) -> Pretend {
        Pretend {
            room: None,
            ..self.clone()
        }
    }

    /// Whether this step works.
    fn step(&mut self, what: &'static str) -> io::Result<()> {
        self.steps += 1;
        if !self.fails.contains(&(self.steps - 1)) {
            return Ok(());
        }
        *self.failed.entry(what).or_default() += 1;
        Err(io::Error::other("the disk said no"))
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    fn done(&mut self) {
        let says = self.says;
        if let Some(mut moments) = self.moments.take() {
            let disk = self.clone();
            moments.push(Moment { disk, says });
            self.moments = Some(moments);
        }
    }

    /// How much of this fits, besides what's there.
    fn fits(&self, more: &[u8]) -> (usize, io::Result<()>) {
        let free = self.room.map(|room| room.saturating_sub(self.used()));
        match free.filter(|free| *free < more.len()) {
            Some(free) => (free, Err(ErrorKind::StorageFull.into())),
            None => (more.len(), Ok(())),
        }
    }

    pub fn used(&self) -> usize {
        self.names.values().map(|n| self.files[*n].now.len()).sum()
    }

    fn change_names(&mut self, change: impl FnOnce(&mut Names)) {
        if self.names_since.is_empty() {
            self.names_since.push(self.names.clone());
        }
        change(&mut self.names);
        self.names_since.push(self.names.clone());
    }

    fn find(&self, name: &str) -> io::Result<usize> {
        let found = self.names.get(name).copied();
        found.ok_or_else(|| ErrorKind::NotFound.into())
    }

    /// What's in a file, for a test to look at or spoil.
    pub fn file(&mut self, name: &str) -> &mut Vec<u8> {
        let n = self.find(name).unwrap_or_else(|_| panic!("no {name}"));
        &mut self.files[n].now
    }

    /// Every file in a folder.
    pub fn files(&self, folder: &str) -> Vec<String> {
        let its = self.names.keys().filter_map(|name| {
            let (of, name) = name.rsplit_once('/').unwrap_or(("", name));
            (of == folder && !name.is_empty()).then(|| name.to_string())
        });
        its.collect()
    }

    pub fn remove(&mut self, name: &str) {
        self.names.remove(name).expect("it was there");
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }
}

impl Moment {
    /// How many bytes were written and not yet synced. A crash can leave any number of them.
    pub fn unsure(&self) -> usize {
        let files = self.disk.files.iter().filter(|f| f.now != f.on_disk);
        files.map(|f| f.now.len() - f.same()).max().unwrap_or(0)
    }

    /// Where a line or a file begins or ends in those bytes, in any of the files. Counted as [`Left::Part`] is: in each
    /// file from where it begins to differ from what's on disk.
    pub fn ends(&self) -> BTreeSet<usize> {
        let mut ends = BTreeSet::new();
        for file in self.disk.files.iter().filter(|f| f.now != f.on_disk) {
            let new = &file.now[file.same()..];
            ends.extend([0, new.len()]);
            let bytes = new.iter().enumerate();
            ends.extend(bytes.filter(|(_, b)| **b == b'\n').map(|(n, _)| n + 1));
        }
        ends
    }

    /// The inside of each row of more than 200 equal bytes, without the first and the last 100. Of the longest file.
    pub fn equal(&self) -> Vec<Range<usize>> {
        let files = self.disk.files.iter().filter(|f| f.now != f.on_disk);
        let new = files.map(|f| &f.now[f.same()..]).max_by_key(|n| n.len());
        let (mut from, mut found) = (0, vec![]);
        for row in new.unwrap_or_default().chunk_by(|a, b| a == b) {
            if row.len() > 200 {
                found.push(from + 101..from + row.len() - 100);
            }
            from += row.len();
        }
        found
    }

    /// How many ways the names can be left.
    pub fn ways(&self) -> usize {
        self.disk.names_since.len().max(1)
    }

    /// Only the program is stopped right then. The system still has everything it was given, and what wasn't on disk yet
    /// still isn't.
    pub fn killed(&self) -> Pretend {
        Pretend {
            fails: 0..0,
            ..self.disk.clone()
        }
    }

    /// The disk as it's found after a crash right then.
    pub fn crash(&self, way: usize, left: Left) -> Pretend {
        let names = self.disk.names_since.get(way);
        let mut names = names.unwrap_or(&self.disk.names).clone();
        // What's in a folder goes with it.
        let there = names.clone();
        names.retain(|name, _| match name.trim_end_matches('/').split_once('/') {
            Some((folder, _)) => there.contains_key(&format!("{folder}/")),
            None => true,
        });
        let files = self.disk.files.iter().map(|file| {
            let now = file.after(left);
            File {
                on_disk: now.clone(),
                now,
                forgotten: false,
            }
        });
        Pretend {
            files: files.collect(),
            names,
            ..Pretend::default()
        }
    }
}

impl File {
    /// Where what's on disk and what should be there begin to differ.
    fn same(&self) -> usize {
        let pairs = self.now.iter().zip(&self.on_disk);
        pairs.take_while(|(a, b)| a == b).count()
    }

    fn after(&self, left: Left) -> Vec<u8> {
        if self.now == self.on_disk {
            return self.now.clone();
        }
        let (old, new) = self.now.split_at(self.same());
        let new = match left {
            // Nothing of it, not even that the end was cut off.
            Left::Part(0) => return self.on_disk.clone(),
            Left::Part(bytes) => new[..bytes.min(new.len())].to_vec(),
            Left::Empty => vec![0; new.len()],
            Left::SecondHalf => {
                let half = new.len() / 2;
                [&vec![0; half], &new[half..]].concat()
            }
        };
        [old, &new].concat()
    }
}

impl Disk for Pretend {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.names.get(name).map(|n| self.files[*n].now.clone()))
    }

    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        self.step("write")?;
        if let Some((folder, _)) = name.split_once('/') {
            self.find(&format!("{folder}/"))?;
        }
        let n = self.find(name).unwrap_or_else(|_| {
            self.files.push(File::default());
            let n = self.files.len() - 1;
            self.change_names(|names| {
                names.insert(name.into(), n);
            });
            n
        });
        self.files[n].now.clear();
        let (fits, result) = self.fits(all);
        self.files[n].now = all[..fits].to_vec();
        self.files[n].forgotten = false;
        self.done();
        result
    }

    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        self.step("add")?;
        let n = self.find(name)?;
        assert!(self.files[n].now.len() >= after as usize, "{name}");
        self.files[n].now.truncate(after as usize);
        let (fits, result) = self.fits(more);
        let file = &mut self.files[n];
        file.now.extend(&more[..fits]);
        file.forgotten = false;
        self.done();
        result
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        let n = self.find(name)?;
        let result = self.step("sync");
        let file = &mut self.files[n];
        file.forgotten |= result.is_err();
        if !file.forgotten {
            file.on_disk = file.now.clone();
        }
        self.done();
        result
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.step("rename")?;
        let n = self.find(from)?;
        self.change_names(|names| {
            names.remove(from);
            names.insert(to.into(), n);
        });
        self.done();
        Ok(())
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.find(name)?;
        self.step("remove")?;
        self.change_names(|names| {
            names.remove(name);
        });
        self.done();
        Ok(())
    }

    fn sync_names(&mut self, folder: &str) -> io::Result<()> {
        self.step("sync_names")?;
        // Only of this folder. What was done in another one since may still be lost.
        let inside = |name: &String| {
            let name = name.trim_end_matches('/');
            name.rsplit_once('/').map_or("", |(of, _)| of) == folder
        };
        for names in &mut self.names_since {
            names.retain(|name, _| !inside(name));
            let now = self.names.iter().filter(|(name, _)| inside(name));
            names.extend(now.map(|(name, n)| (name.clone(), *n)));
        }
        self.names_since.dedup();
        if self.names_since.len() == 1 {
            self.names_since.clear();
        }
        self.done();
        Ok(())
    }

    fn make_folder(&mut self, name: &str) -> io::Result<()> {
        self.step("make_folder")?;
        let name = format!("{name}/");
        if self.find(&name).is_err() {
            self.files.push(File::default());
            let n = self.files.len() - 1;
            self.change_names(|names| {
                names.insert(name, n);
            });
        }
        self.done();
        Ok(())
    }

    fn names(&mut self, folder: &str) -> io::Result<Vec<String>> {
        Ok(self.files(folder))
    }
}
