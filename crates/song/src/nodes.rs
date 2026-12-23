use crate::value::rounded;
use crate::{Hold, Value};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// Which nodes exist. The song is handed this, and knows nothing else about them.
#[derive(Debug, Default)]
pub struct Nodes {
    all: Vec<NodeInfo>,
    place: HashMap<&'static str, usize>,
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
    /// What a cable can go into, besides its settings.
    pub inputs: Vec<&'static str>,
    pub settings: Vec<Setting>,
    pub lists: Vec<List>,
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub id: &'static str,
    /// Any [`Hold`] that doesn't depend on another field.
    pub holds: Hold,
    /// What it is until someone sets it. Nothing, for a sample that isn't chosen yet.
    pub start: Option<Value>,
    /// What a cable's amount may be when it moves this. Nothing, if a cable can't.
    pub amount: Option<Hold>,
    /// How a number is written, such as `400 Hz`. The song writes choices, switches and names itself.
    pub written: Written,
    /// How a cable's amount is written, such as `+7 st`.
    pub amount_written: Written,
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
        Nodes { all, place }
    }

    pub fn get(&self, id: &str) -> Option<&NodeInfo> {
        self.place.get(id).map(|n| &self.all[*n])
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
        !matches!(self.holds, Hold::Names(_) | Hold::Text { .. })
    }

    /// Values are rounded, so the ends of their range have to be too. A range from the 32-bit 0.1,
    /// which is a little above 0.1, would refuse 0.1.
    fn round(&mut self) {
        for hold in [Some(&mut self.holds), self.amount.as_mut()] {
            if let Some(Hold::Number { low, high }) = hold {
                (*low, *high) = (rounded(*low), rounded(*high));
            }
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
