//! Tools that change the notes of a clip: transpose, swing and so on. Each is one file in `src/all`, found by itself.
//!
//! A tool is given notes and gives them back changed. It never makes steps: [`shape`] does that, once for every tool,
//! and settles two notes on one place. It changes nothing itself and remembers nothing.
//!
//! What a tool says about itself is only data, because the window is sent it.

mod setting;
mod shape;

pub use setting::Setting;
pub use shape::{Given, Note, Refusal, Shaped, Which, shape};
pub use song::{Hold, Value};
use std::sync::LazyLock;

include!(concat!(env!("OUT_DIR"), "/all.rs"));

#[derive(Clone, Debug)]
pub struct Tool {
    /// The name of its file.
    pub id: &'static str,
    pub name: &'static str,
    /// What it does, in a sentence or two.
    pub help: &'static str,
    /// Whether it can move a note to another pitch. In a step grid that would be another sound, so it leaves those out.
    pub changes_pitch: bool,
    /// The id of its main setting, if it has one.
    pub amount: Option<&'static str>,
    /// What that's set to in the example an agent is shown.
    pub example: Option<Value>,
    pub settings: Vec<Setting>,
    /// They come in the order they start, the lowest first. The same notes and settings always have to give the same.
    pub change: fn(&Given, &mut [Note]),
}

/// Every tool there is, by id.
pub fn tools() -> &'static [Tool] {
    static ALL: LazyLock<Vec<Tool>> = LazyLock::new(all);
    &ALL
}

impl Tool {
    /// Its name in the middle of a sentence, and how it's asked for: `octave up`.
    pub fn called(&self) -> String {
        self.name.to_lowercase()
    }

    /// With its main setting, also when that's left where it starts: `Transpose +12 st`.
    pub fn with(&self, settings: &[(&str, Value)]) -> String {
        let Some(main) = self.amount.and_then(|id| self.setting(id)) else {
            return self.name.into();
        };
        let given = settings.iter().find(|(id, _)| *id == main.id);
        let value = given.map_or(&main.start, |(_, value)| value);
        format!("{} {}", self.name, main.written(value))
    }

    /// By its id or its name, in full. Capitals don't matter.
    pub fn find(name: &str) -> Option<&'static Tool> {
        let name = name.trim().to_lowercase();
        let mut all = tools().iter();
        all.find(|tool| tool.id == name || tool.name.to_lowercase() == name)
    }

    pub fn setting(&self, id: &str) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.id == id)
    }
}
