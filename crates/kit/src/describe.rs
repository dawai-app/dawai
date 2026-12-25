//! What a node says about itself. Panels, help, automation, saving, range checks and most tests are made from this.
//!
//! ```
//! for def in kit::describe::nodes() {
//!     println!("{}: {}", def.name, def.about);
//!     for s in def.settings {
//!         println!("  {} starts at {}. {}", s.id, s.written(s.start), s.help);
//!     }
//! }
//! ```
use crate::SampleRate;
use crate::engine::Runner;

mod making;
mod units;
#[doc(hidden)]
pub use making::*;
pub use units::{Moves, Setting, Unit};

/// Everything about one node, made by `node!`.
pub struct Def {
    /// Saved in songs, so it never changes. Also the name of its file.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub takes: &'static [Input],
    pub gives: Gives,
    pub runs: Runs,
    /// How late its sound comes out, in ms. Everything else is kept in time with it.
    pub delays: f32,
    /// Being late is what it's for, so nothing else is kept in time with it. It's a promise: whatever its numbers are set to,
    /// nothing that comes into its sound input leaves again before 1 ms, but for a trace up to 6 samples sooner, from reading
    /// between samples. Only following the note, in a Notes box, may make it shorter. So sound may go round through it: what
    /// comes round is in [`Io::came`](crate::Io::came), and then nothing may leave nearer than that says.
    pub late_on_purpose: bool,
    /// It only sends sound on, so it's no use once it goes nowhere.
    pub only_sends: bool,
    /// Other nodes go inside it, and the engine does its work: what `one` makes does nothing. Only the Notes box.
    pub holds_nodes: bool,
    pub settings: &'static [Setting],
    pub list: Option<List>,
    /// The numbers it sends to its panel, described as settings are. The range is for drawing: a number outside it is
    /// drawn at the end.
    pub shows: &'static [Setting],
    /// What to set so that the shared tests hear it work.
    pub test_with: &'static [TestSet],
    /// Makes one that runs once. This is the only time it reserves memory.
    pub one: fn(SampleRate) -> Box<dyn Runner<1>>,
    /// Makes one that runs eight voices together. A node that runs `Once` has none.
    pub eight: Option<fn(SampleRate) -> Box<dyn Runner<8>>>,
    #[doc(hidden)]
    pub module: &'static str,
}

/// A setting's id, and what to set it to.
pub type TestSet = (&'static str, fn() -> f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Sound,
    Trigger,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Sound,
    /// One value for each block.
    Control,
    /// One value for every sample. In a node file it's `Control(fast)`.
    FastControl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// Once for each voice inside a Notes box, and once outside.
    Either,
    /// It can't go inside a Notes box.
    Once,
}

/// A setting that's a list: what each entry has.
#[derive(Debug)]
pub struct List {
    pub id: &'static str,
    pub help: &'static str,
    pub each: &'static [Setting],
}

#[doc(hidden)]
#[linkme::distributed_slice]
pub static NODES: [Def];

/// Every node in the program, by id. There are none unless something says `use nodes as _;`.
pub fn nodes() -> Vec<&'static Def> {
    let mut all: Vec<_> = NODES.iter().collect();
    all.sort_by_key(|def| def.id); // the linker leaves them in any order
    all
}

pub fn find(id: &str) -> Option<&'static Def> {
    NODES.iter().find(|def| def.id == id)
}

impl Def {
    pub fn takes(&self, input: Input) -> bool {
        self.takes.contains(&input)
    }

    pub fn setting(&self, id: &str) -> Option<&'static Setting> {
        self.settings.iter().find(|s| s.id == id)
    }
}
