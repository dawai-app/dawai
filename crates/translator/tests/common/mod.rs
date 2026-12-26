//! Songs put together in code, by the same steps a person's or an agent's edits are made of.
#![allow(dead_code)] // each test program uses some of this
use engine::{EntryValue, Goes, Plan, Ready, Set, Start, plan, render};
use nodes as _;
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use std::fmt::Write;
use time::Ticks;
use translator::{Performed, Recordings, Translator};

pub const RATE: u32 = 48_000;
/// At 120 beats a minute.
pub const BEAT: usize = 24_000;

pub type Fields<'a> = &'a [(&'a str, Value)];

pub fn beats(x: f64) -> Ticks {
    Ticks::from_quarters(x)
}

pub fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

/// A song, and everything that's needed to hear it.
pub struct Desk {
    pub song: Song,
    pub translator: Translator,
    pub performed: Performed,
    pub recordings: Recordings,
}

impl Default for Desk {
    fn default() -> Self {
        Desk {
            song: Song::new(translator::nodes()),
            translator: Translator::default(),
            performed: Performed::default(),
            recordings: Recordings::default(),
        }
    }
}

impl Desk {
    /// Does it, and tells the translator.
    #[track_caller]
    pub fn edit(&mut self, steps: Vec<Step>) -> u64 {
        let change = self
            .song
            .edit(steps, by())
            .unwrap_or_else(|no| panic!("{no}"));
        let change = change.expect("it changes something");
        self.tell(change);
        change
    }

    #[track_caller]
    pub fn undo(&mut self, change: u64) -> u64 {
        let undo = self
            .song
            .undo(change, by())
            .unwrap_or_else(|no| panic!("{no}"));
        self.tell(undo);
        undo
    }

    fn tell(&mut self, change: u64) {
        let facts = &self.song.change(change).unwrap().facts;
        self.translator.changed(self.song.records(), facts);
    }

    #[track_caller]
    pub fn set(&mut self, id: Id, field: &str, to: impl Into<Value>) -> u64 {
        self.edit(vec![Step::set(id, field.to_string(), to)])
    }

    #[track_caller]
    pub fn make(&mut self, kind: Kind, fields: Fields) -> Id {
        let id = self.song.new_id(kind);
        let fields = fields.iter().map(|(name, x)| (name.to_string(), x.clone()));
        self.edit(vec![Step::make(id, fields)]);
        id
    }

    /// A track that goes to the final mix.
    pub fn track(&mut self, name: &str) -> Id {
        let (track, steps) = self.song.new_track(name, 1, 1.0);
        self.edit(steps);
        track
    }

    #[track_caller]
    pub fn node(&mut self, holder: Id, is: &str, set: Fields) -> Id {
        let id = self.song.new_id(Kind::Node);
        let own = [
            ("in", holder.into()),
            ("is", is.into()),
            ("name", is.into()),
            ("on", true.into()),
        ];
        let own = own.map(|(name, value): (&str, Value)| (name.to_string(), value));
        let set = set
            .iter()
            .map(|(name, x)| (format!("set.{name}"), x.clone()));
        self.edit(vec![Step::make(id, own.into_iter().chain(set))]);
        id
    }

    #[track_caller]
    pub fn entry(&mut self, of: Id, list: &str, order: Option<f64>, set: Fields) -> Id {
        let id = self.song.new_id(Kind::Entry);
        let own = [("in", of.into()), ("list", list.into())];
        let own = own.map(|(name, value): (&str, Value)| (name.to_string(), value));
        let order = order.map(|order| ("order".to_string(), order.into()));
        let set = set
            .iter()
            .map(|(name, x)| (format!("set.{name}"), x.clone()));
        self.edit(vec![Step::make(
            id,
            own.into_iter().chain(order).chain(set),
        )]);
        id
    }

    /// Sound, to a node or a track.
    #[track_caller]
    pub fn cable(&mut self, from: Id, to: Id) -> Id {
        let holds = to.kind() == Kind::Node && self.is(to) == "notes";
        let into = if holds { "out" } else { "sound" };
        self.join(from, "after", to, into, None)
    }

    #[track_caller]
    pub fn moves(&mut self, from: Id, to: Id, setting: &str, by: f64) -> Id {
        self.join(from, "after", to, setting, Some(by))
    }

    #[track_caller]
    pub fn join(&mut self, from: Id, tap: &str, to: Id, into: &str, by: Option<f64>) -> Id {
        let mut fields = vec![("from", from.into()), ("to", to.into())];
        if from.kind() == Kind::Track {
            fields.push(("tap", tap.into()));
        }
        if to.kind() == Kind::Node {
            fields.push(("into", into.into()));
        }
        fields.extend(by.map(|by| ("amount", by.into())));
        self.make(Kind::Cable, &fields)
    }

    /// A clip on the timeline, in beats: where, for how long, how long its loop is and how far into it it begins.
    #[track_caller]
    pub fn clip(&mut self, track: Id, at: f64, long: f64, round: f64, from: f64) -> Id {
        self.make(
            Kind::Clip,
            &[
                ("in", track.into()),
                ("name", "Clip".into()),
                ("loop", beats(round).into()),
                ("from", beats(from).into()),
                ("at", beats(at).into()),
                ("for", beats(long).into()),
            ],
        )
    }

    /// Notes by where they are, how long, their pitch and how hard they're played.
    #[track_caller]
    pub fn notes(&mut self, clip: Id, notes: &[(f64, f64, i64, i64)]) -> Vec<Id> {
        let all: Vec<_> = notes.iter().map(|_| self.song.new_id(Kind::Note)).collect();
        let make = |(id, &(at, len, pitch, vel)): (&Id, &(f64, f64, i64, i64))| {
            let fields: [(&str, Value); 5] = [
                ("in", clip.into()),
                ("at", beats(at).into()),
                ("len", beats(len).into()),
                ("pitch", pitch.into()),
                ("vel", vel.into()),
            ];
            Step::make(*id, fields)
        };
        self.edit(all.iter().zip(notes).map(make).collect());
        all
    }

    /// A curve in a clip or in the arrangement.
    #[track_caller]
    pub fn curve<V: Into<Value> + Clone>(
        &mut self,
        clip: Option<Id>,
        node: Id,
        setting: &str,
        points: &[(f64, V, &str)],
    ) -> Id {
        let mut fields = vec![("node", node.into()), ("setting", setting.into())];
        fields.extend(clip.map(|clip| ("in", clip.into())));
        let curve = self.make(Kind::Curve, &fields);
        for (at, value, then) in points {
            let at = beats(*at).into();
            let point = [
                ("in", curve.into()),
                ("at", at),
                ("value", value.clone().into()),
                ("then", (*then).into()),
            ];
            self.make(Kind::Point, &point);
        }
        curve
    }

    /// A recording that's loaded, at 48,000 samples a second.
    #[track_caller]
    pub fn sample(&mut self, file: &str, sound: Vec<[f32; 2]>, more: Fields) -> Id {
        self.sample_at(RATE, file, sound, more)
    }

    /// One at so many samples a second.
    #[track_caller]
    pub fn sample_at(&mut self, rate: u32, file: &str, sound: Vec<[f32; 2]>, more: Fields) -> Id {
        let mut fields: Vec<(&str, Value)> = vec![
            ("name", file.into()),
            ("file", file.into()),
            ("rate", (rate as i64).into()),
            ("frames", (sound.len() as i64).into()),
            ("channels", 2i64.into()),
        ];
        fields.extend_from_slice(more);
        self.recordings.add(file, rate, sound);
        self.make(Kind::Sample, &fields)
    }

    pub fn own(&self, track: Id, part: Part) -> Id {
        self.song.records().own_node(track, part).unwrap()
    }

    pub fn is(&self, node: Id) -> String {
        let is = self.song.records().get(node).unwrap().get("is");
        is.and_then(Value::text).unwrap().to_string()
    }

    /// Takes the limiter off the final mix, so that what's heard is exact.
    pub fn no_limiter(&mut self) {
        let records = self.song.records();
        let mut nodes = records.naming_of(Id::MAIN, Kind::Node);
        let limiter = nodes.find(|id| self.is(*id) == "limiter").unwrap();
        let ends = [
            self.own(Id::MAIN, Part::Level),
            self.own(Id::MAIN, Part::Out),
        ];
        drop(nodes);
        self.edit(vec![Step::Remove(limiter)]);
        self.cable(ends[0], ends[1]);
    }

    /// The plan, from what's kept. It's always the one a new translator makes.
    #[track_caller]
    pub fn plan(&mut self) -> Plan {
        let records = self.song.records();
        let plan = |t: &mut Translator| t.plan(records, &self.performed, &self.recordings).unwrap();
        let kept = plan(&mut self.translator);
        let new = plan(&mut Translator::default());
        assert_eq!(told(&kept), told(&new));
        kept
    }

    #[track_caller]
    pub fn hear(&mut self, from: f64, samples: usize) -> Vec<[f32; 2]> {
        hear(self.plan(), Start::at(beats(from)), samples)
    }
}

#[track_caller]
pub fn hear(plan: Plan, start: Start, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = Vec::with_capacity(samples);
    let ready = Ready::new(plan, RATE).unwrap_or_else(|no| panic!("{no}"));
    let failed = render(ready, start, samples, |piece| {
        sound.extend_from_slice(piece)
    });
    assert_eq!(failed.unwrap(), []);
    sound
}

/// Every node of a plan, those in boxes too.
pub fn all_nodes(plan: &Plan) -> Vec<&plan::Node> {
    let nodes = plan.tracks.iter().flat_map(|track| &track.nodes);
    nodes
        .flat_map(|node| [node].into_iter().chain(&node.holds))
        .collect()
}

pub fn node(plan: &Plan, id: Id) -> &plan::Node {
    let id = translator::node_id(id);
    let nodes = all_nodes(plan);
    nodes
        .into_iter()
        .find(|node| node.id == id)
        .expect("it's in the plan")
}

/// Everything in a plan, in words, so that two can be compared.
pub fn told(plan: &Plan) -> String {
    let mut all = format!("{:?}\nheard {:?}\n", plan.time, plan.heard);
    for track in &plan.tracks {
        all += "track\n";
        for pattern in &track.plays {
            writeln!(all, "  {pattern:?}").unwrap();
        }
        track.nodes.iter().for_each(|node| tell(node, &mut all));
    }
    for cable in &plan.cables {
        let into = match cable.into {
            Goes::Setting(id, by) => format!("{id} by {by}"),
            into => format!("{into:?}"),
        };
        let (id, from, to) = (cable.id.0, cable.from.0, cable.to.0);
        writeln!(all, "cable {id:x}: {from:x} to {to:x}, {into}").unwrap();
    }
    all
}

fn tell(node: &plan::Node, all: &mut String) {
    writeln!(all, "  {:x} {} {}", node.id.0, node.is.id, node.on).unwrap();
    for (id, set) in &node.set {
        let set = match set {
            Set::Sample(audio) => recording(audio.as_deref()),
            set => format!("{set:?}"),
        };
        writeln!(all, "    {id}: {set}").unwrap();
    }
    for entry in &node.list {
        let value = |value: &EntryValue| match value {
            EntryValue::Number(x) => x.to_string(),
            EntryValue::Text(text) => format!("{text:?}"),
            EntryValue::Sample(audio) => recording(audio.as_deref()),
        };
        let values: Vec<_> = entry.values.iter().map(value).collect();
        writeln!(all, "    entry {}: {}", entry.id, values.join(", ")).unwrap();
    }
    node.holds.iter().for_each(|node| tell(node, all));
}

fn recording(audio: Option<&kit::Audio>) -> String {
    audio.map_or("nothing".into(), |a| {
        let ends = (a.sound.get(0), a.sound.get(a.sound.len().saturating_sub(1)));
        format!(
            "{} {} {:?} {:?} {} {ends:?}",
            a.rate,
            a.root,
            a.beats,
            a.loops,
            a.sound.len()
        )
    })
}

pub fn setting<'a>(plan: &'a Plan, id: Id, setting: &str) -> Option<&'a Set> {
    let all = &node(plan, id).set;
    let mut found = all.iter().filter(|(name, _)| *name == setting);
    found.next().map(|(_, set)| set)
}

#[track_caller]
pub fn still(plan: &Plan, id: Id, name: &str) -> f32 {
    let Some(Set::Still(x)) = setting(plan, id, name) else {
        panic!("{name} isn't still");
    };
    *x
}

#[track_caller]
pub fn curve<'a>(plan: &'a Plan, id: Id, name: &str) -> &'a engine::Curve {
    let Some(Set::Curve(curve)) = setting(plan, id, name) else {
        panic!("{name} has no curve");
    };
    curve
}
