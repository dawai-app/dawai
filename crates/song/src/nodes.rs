use crate::value::rounded;
use crate::words::may_be;
use crate::{Hold, Id, Kind, NoteNames, Step, Value};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// What the input that only sets a node off is called.
const TRIGGER: &str = "trigger";

/// Which nodes exist. The song is handed this, and knows nothing else about them.
#[derive(Debug, Default)]
pub struct Nodes {
    all: Vec<NodeInfo>,
    place: HashMap<&'static str, usize>,
    track: Option<TrackNodes>,
    /// What a new song's final mix has after its level.
    final_mix: Option<FinalMix>,
}

/// What a new song's final mix has after its level, such as a limiter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FinalMix {
    /// What a node record has in `is`.
    pub is: &'static str,
    pub name: &'static str,
    /// The setting of it that makes the final mix louder.
    pub louder: &'static str,
}

/// What the song needs to know about one node.
#[derive(Clone, Debug, Default)]
pub struct NodeInfo {
    /// What a node record has in `is`.
    pub id: &'static str,
    /// Whether other nodes can be in it.
    pub holds_nodes: bool,
    /// Whether all it does is send sound on, so without a cable out it's no use. Removing its last
    /// cable out removes it too.
    pub only_sends_on: bool,
    /// Whether it's there to make sound late, as a Delay is. Sound may go round through one, if it goes into its sound input.
    pub late_on_purpose: bool,
    /// How late its sound comes out all the same, in ms.
    pub delays: f64,
    /// Whether it runs once and not for each note, so it can't go in a node that holds nodes.
    pub runs_once: bool,
    /// Whether it plays or follows notes, so it belongs in a node that holds nodes.
    pub plays_notes: bool,
    /// Whether what it gives is sound, and not a control. Sound only leaves a node that holds nodes
    /// through that node.
    pub gives_sound: bool,
    /// If it's one knob that moves whatever it's connected to, the setting that says how far up it is. In the song itself such a
    /// node can move the tempo too: that's `tempo` on its record.
    pub knob: Option<&'static str>,
    /// What a sound can go into, besides its settings. Not notes: they never come by cable. On a node that holds nodes, only a cable from
    /// one of those: it's where they leave.
    pub inputs: Vec<&'static str>,
    pub settings: Vec<Setting>,
    pub lists: Vec<List>,
    /// The numbers it says about itself while it plays, such as how far it turns the sound down. The song never has them.
    pub shows: Vec<Setting>,
}

/// Which nodes every track has, by what a node record has in `is`.
#[derive(Clone, Copy, Debug)]
pub struct TrackNodes {
    pub arrives: &'static str,
    pub mute: &'static str,
    pub level: &'static str,
    pub leaves: &'static str,
}

impl TrackNodes {
    /// In the order of [`Part::ALL`].
    fn all(&self) -> [&'static str; 4] {
        [self.arrives, self.mute, self.level, self.leaves]
    }
}

/// The nodes every track has, in the order sound goes through them. Each is made with its track, and
/// only removed with it. What's put on a track goes between `In` and `Mute`, and what has to come
/// last between `Level` and `Out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// Where sound from other tracks arrives.
    In,
    Mute,
    Level,
    Out,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::In, Part::Mute, Part::Level, Part::Out];

    /// Whether only a track's own can be this. A second level is fine, a second way in isn't.
    pub(crate) fn only_a_tracks_own(self) -> bool {
        matches!(self, Part::In | Part::Out)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Part::In => "In",
            Part::Mute => "Mute",
            Part::Level => "Level",
            Part::Out => "Out",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub id: &'static str,
    /// What a person sees, only where that isn't the id in words. Ask [`name_of_setting`](crate::name_of_setting) for the
    /// name.
    pub shown: Option<&'static str>,
    /// Any [`Hold`] that doesn't depend on another field.
    pub holds: Hold,
    /// How a line in a curve goes from one value to the next.
    pub scale: Scale,
    /// What it is until someone sets it. Nothing, for a sample that isn't chosen yet.
    pub start: Option<Value>,
    /// What its numbers are in, as one plain word. The song only compares it with another: a value goes from one node to another
    /// only in the same unit.
    ///
    /// `pitch` is the one it knows, because how a note is spelled depends on the song's key: [`Setting::write`].
    pub unit: &'static str,
    /// Whether a sound can move it. A control can move any that has an `amount`.
    pub fast: bool,
    /// What a cable's amount may be when it moves this. Nothing, if a cable can't.
    pub amount: Option<Hold>,
    /// How a number is written, such as `400 Hz`. The song writes choices, switches and names itself.
    pub written: Written,
    /// How a cable's amount is written, such as `+7 st`.
    pub amount_written: Written,
}

impl Setting {
    /// A number in words, with a note as the song's key spells it.
    pub fn write(&self, x: f64, notes: NoteNames) -> String {
        match self.unit {
            "pitch" => notes.write(x.round() as i64),
            _ => self.written.write(x),
        }
    }
}

/// A value as somebody gave it: a number in the setting's own unit, or words such as `1.2 kHz`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said<'a> {
    Number(f64),
    Text(&'a str),
}

/// How a setting's values lie between the ends of its range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    /// Halfway from 1 to 100 is about 50. A whole number goes in steps.
    #[default]
    Evenly,
    /// Halfway from 1 to 100 is 10. The range has to start above 0.
    ByTimes,
    /// There's nothing between two values: it can only be set. A choice, a switch or a pitch.
    Never,
}

/// How a number is put in words, and read back from them. It's handed over, because the song doesn't know
/// the units.
#[derive(Clone)]
pub struct Written {
    write: Arc<dyn Fn(f64) -> String + Send + Sync>,
    read: Arc<dyn Fn(&str) -> Option<f64> + Send + Sync>,
}

impl Written {
    /// Only a plain number can be read, until [`Written::and_read`] says more.
    pub fn new(write: impl Fn(f64) -> String + Send + Sync + 'static) -> Written {
        Written {
            write: Arc::new(write),
            read: Arc::new(|text| text.trim().parse().ok().filter(|x: &f64| x.is_finite())),
        }
    }

    /// Everything `write` gives has to read back as the same number. `None` for what can't be read.
    pub fn and_read(self, read: impl Fn(&str) -> Option<f64> + Send + Sync + 'static) -> Written {
        Written {
            read: Arc::new(read),
            ..self
        }
    }

    pub fn write(&self, x: f64) -> String {
        (self.write)(x)
    }

    pub fn read(&self, text: &str) -> Option<f64> {
        (self.read)(text)
    }
}

/// Just the number.
impl Default for Written {
    fn default() -> Written {
        Written::new(|x| x.to_string())
    }
}

impl fmt::Debug for Written {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Written({})", self.write(1.0))
    }
}

/// A setting that's a list. Each line of it is an entry record.
#[derive(Clone, Debug)]
pub struct List {
    pub id: &'static str,
    pub values: Vec<Setting>,
}

impl Nodes {
    /// Panics if two nodes, or two things in one node, have the same name. That's a mistake in the
    /// program, not in a song.
    pub fn new(mut all: Vec<NodeInfo>) -> Nodes {
        let mut place = HashMap::new();
        for (n, node) in all.iter_mut().enumerate() {
            let before = place.insert(node.id, n);
            assert!(before.is_none(), "two nodes are called {}", node.id);
            let settings = node.settings.iter().map(|s| s.id);
            each_once(node.id, settings.chain(node.inputs.iter().copied()));
            each_once(node.id, node.lists.iter().map(|l| l.id));
            for list in &node.lists {
                each_once(list.id, list.values.iter().map(|s| s.id));
            }
            let in_lists = node.lists.iter_mut().flat_map(|l| &mut l.values);
            node.settings
                .iter_mut()
                .chain(in_lists)
                .for_each(Setting::round);
        }
        Nodes {
            all,
            place,
            track: None,
            final_mix: None,
        }
    }

    /// Says which nodes every track has. Without this, tracks have none of their own. Panics if one
    /// isn't in the list.
    pub fn with_track(self, track: TrackNodes) -> Nodes {
        for id in track.all() {
            assert!(self.get(id).is_some(), "there's no node called {id}");
        }
        Nodes {
            track: Some(track),
            ..self
        }
    }

    /// Says what a new song's final mix starts with between its level and its way out, such as a
    /// limiter, and what that's called there. Only a new song is given it: the rules never ask for it,
    /// so it can be taken out, and a song that never had it is valid. Without this, there's nothing
    /// there. `louder` is the setting of it that makes the final mix louder, which the song does nothing
    /// with: [`Records::final_mix_louder`](crate::Records::final_mix_louder) only says it.
    ///
    /// Call it after [`Nodes::with_track`]. Panics if tracks have no nodes of their own, if this can't go
    /// between them, or if it has no setting called `louder` that's a number.
    pub fn with_final_mix(
        self,
        is: &'static str,
        name: &'static str,
        louder: &'static str,
    ) -> Nodes {
        assert!(self.track.is_some(), "say what every track has first");
        let info = self.get(is);
        let info = info.unwrap_or_else(|| panic!("there's no node called {is}"));
        let passes_sound = info.gives_sound && !info.holds_nodes && !info.inputs.is_empty();
        let own = self.part(is).is_some_and(Part::only_a_tracks_own);
        assert!(passes_sound && !own, "{is} can't go on the final mix");
        let holds = info.setting(louder).map(|setting| setting.holds);
        let number = matches!(holds, Some(Hold::Number { .. }));
        assert!(number, "{is} has no number called {louder}");
        Nodes {
            final_mix: Some(FinalMix { is, name, louder }),
            ..self
        }
    }

    /// What a new song's final mix has after its level, and its name.
    pub(crate) fn on_a_new_final_mix(&self) -> Option<(&NodeInfo, &'static str)> {
        let FinalMix { is, name, .. } = self.final_mix?;
        Some((self.get(is)?, name))
    }

    /// What a node record has in `is`, for what a new song's final mix has after its level.
    pub fn final_mix_is(&self) -> Option<&'static str> {
        Some(self.final_mix?.is)
    }

    pub(crate) fn final_mix(&self) -> Option<FinalMix> {
        self.final_mix
    }

    pub fn get(&self, id: &str) -> Option<&NodeInfo> {
        self.place.get(id).map(|n| &self.all[*n])
    }

    /// What makes a track's own nodes, and joins them up from first to last. They take these numbers
    /// and the ones after: [`Nodes::numbers_for_a_track`] of them.
    pub(crate) fn own_nodes(&self, track: Id, number: u64) -> Vec<Step> {
        let mut steps = vec![];
        let (mut numbers, mut last) = (number.., None);
        for (part, info) in self.parts() {
            let mut next = |kind| Id::new(kind, numbers.next().expect("they never run out"));
            let node = next(Kind::Node);
            let fields = [
                ("in", track.into()),
                ("is", info.id.into()),
                ("own", true.into()),
                ("name", part.name().into()),
                ("on", true.into()),
            ];
            steps.push(Step::make(node, fields));
            if let Some(last) = last.replace(node) {
                let into = info.inputs.first().expect("sound goes through it");
                let fields = [
                    ("from", Value::Id(last)),
                    ("to", node.into()),
                    ("into", (*into).into()),
                ];
                steps.push(Step::make(next(Kind::Cable), fields));
            }
        }
        steps
    }

    pub(crate) fn numbers_for_a_track(&self) -> u64 {
        (self.parts().count() * 2).saturating_sub(1) as u64
    }

    /// The nodes every track has.
    pub fn parts(&self) -> impl Iterator<Item = (Part, &NodeInfo)> {
        let ids = self.track.iter().flat_map(TrackNodes::all);
        Part::ALL.into_iter().zip(ids.filter_map(|id| self.get(id)))
    }

    /// Which part of a track this node can be.
    pub fn part(&self, is: &str) -> Option<Part> {
        let ids = self.track.as_ref()?.all();
        ids.iter().position(|id| *id == is).map(|n| Part::ALL[n])
    }

    pub fn all(&self) -> &[NodeInfo] {
        &self.all
    }
}

impl NodeInfo {
    /// Whether sound goes through it. That's its first input, unless that only sets it off. What holds nodes has an input
    /// too, but sound only gets there from inside it.
    pub fn takes_sound(&self) -> bool {
        !self.holds_nodes && self.inputs.first().is_some_and(|input| *input != TRIGGER)
    }

    /// The input for what only sets it off. It can be all a node takes.
    pub(crate) fn trigger(&self) -> Option<&'static str> {
        self.inputs.iter().copied().find(|input| *input == TRIGGER)
    }

    pub fn setting(&self, id: &str) -> Option<&Setting> {
        self.settings.iter().find(|s| s.id == id)
    }

    pub fn list(&self, id: &str) -> Option<&List> {
        self.lists.iter().find(|l| l.id == id)
    }
}

impl Setting {
    /// Whether a curve or a player can set it.
    pub fn can_be_automated(&self) -> bool {
        !matches!(
            self.holds,
            Hold::Recording | Hold::Names(_) | Hold::Text { .. }
        )
    }

    /// A value from its words, such as `1.2 kHz`, `off` or `Sine`, and otherwise what it can be. It's as the song
    /// keeps it, so what's written reads back as the same value. Capitals don't matter.
    ///
    /// Not for a setting that names something in the song, such as a recording: only whoever knows the names can
    /// read those.
    pub fn read(&self, text: &str) -> Result<Value, String> {
        read(self.holds, &self.written, text)
    }

    /// The same for a value that somebody works out while the song plays. A number past an end of the range becomes that end, and one
    /// between two whole numbers the nearer one, so that a good player never stops over that. Says whether it had to be another.
    pub fn read_near(&self, said: Said) -> Result<(Value, bool), String> {
        let number = match said {
            Said::Number(x) => Some(x),
            Said::Text(text) => self.written.read(text),
        };
        let number = number.filter(|x| x.is_finite());
        let (near, low, high) = match self.holds {
            Hold::Number { low, high } => (number.map(rounded), low, high),
            Hold::Whole { low, high } => (number.map(f64::round), low as f64, high as f64),
            _ => {
                return match said {
                    Said::Text(text) => Ok((self.read(text)?, false)),
                    Said::Number(x) => Ok((self.read(&x.to_string())?, false)),
                };
            }
        };
        let (Some(near), Some(number)) = (near, number) else {
            let text = match said {
                Said::Text(text) => text.to_string(),
                Said::Number(x) => x.to_string(),
            };
            return Ok((self.read(&text)?, false)); // it says what it can be
        };
        let is = near.clamp(low, high);
        let is_other = is != near || (is != number && matches!(self.holds, Hold::Whole { .. }));
        let is = match self.holds {
            Hold::Whole { .. } => Value::Whole(is as i64),
            _ => Value::Number(is),
        };
        Ok((is, is_other))
    }

    /// The same for how far a cable moves it, such as `+7 st` or `x2`.
    pub fn read_amount(&self, text: &str) -> Result<Value, String> {
        let holds = self.amount.ok_or("Nothing can move it by a cable")?;
        read(holds, &self.amount_written, text)
    }

    /// Values are rounded, so the ends of their range have to be too. A range from the 32-bit 0.1,
    /// which is a little above 0.1, would refuse 0.1.
    fn round(&mut self) {
        for hold in [Some(&mut self.holds), self.amount.as_mut()] {
            if let Some(Hold::Number { low, high }) = hold {
                (*low, *high) = (rounded(*low), rounded(*high));
            }
        }
        if let (Scale::ByTimes, Hold::Number { low, .. }) = (self.scale, &self.holds) {
            assert!(
                *low > 0.0,
                "{} goes by times, so it can't start at 0",
                self.id
            );
        }
        if let Some(Value::Number(x)) = &mut self.start {
            *x = rounded(*x);
        }
    }
}

fn read(holds: Hold, written: &Written, text: &str) -> Result<Value, String> {
    let chosen = |all: &[&str]| {
        let text = text.replace('\u{a0}', " ").trim().to_lowercase();
        all.iter().position(|one| one.to_lowercase() == text)
    };
    let (value, low, high) = match holds {
        Hold::Number { low, high } => {
            let x = written.read(text).map(rounded);
            let x = x.filter(|x| (low..=high).contains(x));
            (x.map(Value::Number), low, high)
        }
        Hold::Whole { low, high } => {
            let (low, high) = (low as f64, high as f64);
            let x = written.read(text);
            let x = x.filter(|x| (low..=high).contains(x) && x.fract() == 0.0);
            (x.map(|x| Value::Whole(x as i64)), low, high)
        }
        Hold::Switch => {
            let on = chosen(&["off", "on"]).map(|n| Value::Switch(n == 1));
            return on.ok_or_else(|| may_be(holds));
        }
        Hold::Choice(all) => {
            let one = chosen(all).map(|n| Value::from(all[n]));
            return one.ok_or_else(|| may_be(holds));
        }
        // Whether the text is short enough is for the rules to say.
        Hold::Text { .. } => return Ok(text.into()),
        _ => return Err(may_be(holds)),
    };
    value.ok_or_else(|| {
        let [low, high] = [low, high].map(|end| written.write(end));
        // From one note to another says it already.
        let whole = matches!(holds, Hold::Whole { .. }) && !low.starts_with(char::is_alphabetic);
        let whole = if whole { " in whole numbers" } else { "" };
        format!("It can be from {low} to {high}{whole}")
    })
}

fn each_once(of: &str, names: impl Iterator<Item = &'static str>) {
    let mut names: Vec<_> = names.collect();
    names.sort();
    if let Some(twice) = names.windows(2).find(|w| w[0] == w[1]) {
        panic!("{of} has two things called {}", twice[0]);
    }
}
