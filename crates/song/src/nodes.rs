use crate::value::rounded;
use crate::{Hold, Id, Kind, Step, Value};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// Which nodes exist. The song is handed this, and knows nothing else about them.
#[derive(Debug, Default)]
pub struct Nodes {
    all: Vec<NodeInfo>,
    place: HashMap<&'static str, usize>,
    track: Option<TrackNodes>,
    /// What a new song's final mix has after its level: what a node record has in `is`, and its name.
    final_mix: Option<(&'static str, &'static str)>,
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
    /// Whether it runs once and not for each note, so it can't go in a node that holds nodes.
    pub runs_once: bool,
    /// Whether what it gives is sound, and not a control. Sound only leaves a node that holds nodes
    /// through that node.
    pub gives_sound: bool,
    /// What a sound can go into, besides its settings. Not notes: they never come by cable. On a node that holds nodes, only a cable from
    /// one of those: it's where they leave.
    pub inputs: Vec<&'static str>,
    pub settings: Vec<Setting>,
    pub lists: Vec<List>,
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
    /// Any [`Hold`] that doesn't depend on another field.
    pub holds: Hold,
    /// How a line in a curve goes from one value to the next.
    pub scale: Scale,
    /// What it is until someone sets it. Nothing, for a sample that isn't chosen yet.
    pub start: Option<Value>,
    /// Whether a sound can move it. A control can move any that has an `amount`.
    pub fast: bool,
    /// What a cable's amount may be when it moves this. Nothing, if a cable can't.
    pub amount: Option<Hold>,
    /// How a number is written, such as `400 Hz`. The song writes choices, switches and names itself.
    pub written: Written,
    /// How a cable's amount is written, such as `+7 st`.
    pub amount_written: Written,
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

/// How a number is put in words. It's handed over, because the song doesn't know the units.
#[derive(Clone)]
pub struct Written(Arc<dyn Fn(f64) -> String + Send + Sync>);

impl Written {
    pub fn new(write: impl Fn(f64) -> String + Send + Sync + 'static) -> Written {
        Written(Arc::new(write))
    }

    pub fn write(&self, x: f64) -> String {
        (self.0)(x)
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
    /// there. Call it after [`Nodes::with_track`]. Panics if tracks have no nodes of their own, or if
    /// this can't go between them.
    pub fn with_final_mix(self, is: &'static str, name: &'static str) -> Nodes {
        assert!(self.track.is_some(), "say what every track has first");
        let info = self.get(is);
        let info = info.unwrap_or_else(|| panic!("there's no node called {is}"));
        let passes_sound = info.gives_sound && !info.holds_nodes && !info.inputs.is_empty();
        let own = self.part(is).is_some_and(Part::only_a_tracks_own);
        assert!(passes_sound && !own, "{is} can't go on the final mix");
        Nodes {
            final_mix: Some((is, name)),
            ..self
        }
    }

    /// What a new song's final mix has after its level, and its name.
    pub(crate) fn on_a_new_final_mix(&self) -> Option<(&NodeInfo, &'static str)> {
        let (is, name) = self.final_mix?;
        Some((self.get(is)?, name))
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

    /// Values are rounded, so the ends of their range have to be too. A range from the 32-bit 0.1,
    /// which is a little above 0.1, would refuse 0.1.
    fn round(&mut self) {
        for hold in [Some(&mut self.holds), self.amount.as_mut()] {
            if let Some(Hold::Number { low, high }) = hold {
                (*low, *high) = (rounded(*low), rounded(*high));
            }
        }
        if let (Scale::ByTimes, Hold::Number { low, .. }) = (self.scale, &self.holds) {
            assert!(*low > 0.0, "{} goes by times, so it can't start at 0", self.id);
        }
        if let Some(Value::Number(x)) = &mut self.start {
            *x = rounded(*x);
        }
    }
}

fn each_once(of: &str, names: impl Iterator<Item = &'static str>) {
    let mut names: Vec<_> = names.collect();
    names.sort();
    if let Some(twice) = names.windows(2).find(|w| w[0] == w[1]) {
        panic!("{of} has two things called {}", twice[0]);
    }
}
