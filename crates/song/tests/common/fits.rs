//! What has to fit together in a song, worked out a second time: straight from "What's valid" in
//! plan/song-format.md, looking at every pair of things, and using nothing of how the crate does it.
//! Whether each thing is right by itself isn't here.
use song::*;
use std::collections::{BTreeMap, BTreeSet};

pub type Plain = BTreeMap<Id, BTreeMap<String, Value>>;

/// What an edit that only makes and sets things would give.
pub fn after(mut song: Plain, steps: &[Step]) -> Plain {
    for step in steps {
        match step {
            Step::Make { id, fields } => {
                let fields = fields.iter().map(|(f, v)| (f.to_string(), v.clone()));
                song.insert(*id, fields.collect());
            }
            Step::Set { id, field, to } => {
                let record = song.get_mut(id).unwrap();
                match to {
                    Some(to) => drop(record.insert(field.to_string(), to.clone())),
                    None => drop(record.remove(&**field)),
                }
            }
            Step::Remove(_) => panic!("this doesn't work out what goes with it"),
        }
    }
    song
}

/// Something that sound goes through, and whether it's where it leaves for another track.
type End = (Id, bool);

struct Fits<'a> {
    song: &'a Plain,
    nodes: &'a Nodes,
    broken: BTreeSet<(&'static str, Why)>,
}

/// Every rule that's broken, and what kind of reason that is.
pub fn broken(song: &Plain, nodes: &Nodes) -> BTreeSet<(&'static str, Why)> {
    let mut fits = Fits {
        song,
        nodes,
        broken: BTreeSet::new(),
    };
    fits.places();
    fits.inside();
    fits.own();
    fits.loops();
    fits.broken
}

/// What's asked of a change and not of a song: whether it lets sound come out twice where a rack is off. Not if the rack was like
/// that before. And not if things were only taken away: that can change which cable goes back, but it makes nothing louder.
pub fn lets_sound_out_twice(before: &Plain, after: &Plain, nodes: &Nodes) -> bool {
    let is_new = after.iter().any(|(id, record)| {
        let fields: &[&str] = match id.kind() {
            Kind::Cable => &["from", "to", "into", "tap"],
            Kind::Node => &["rack", "is", "in"],
            Kind::Rack => &["on", "in"],
            _ => return false,
        };
        let was = before.get(id);
        was.is_none_or(|was| {
            fields
                .iter()
                .any(|name| was.get(*name) != record.get(*name))
        })
    });
    let twice = |song: &Plain| {
        let broken = BTreeSet::new();
        let fits = Fits {
            song,
            nodes,
            broken,
        };
        fits.out_twice()
    };
    is_new && !twice(after).is_subset(&twice(before))
}

/// What only an edit is asked: whether a rack's macro is connected to something outside the rack now, and wasn't before.
pub fn leads_out_of_a_rack(before: &Plain, after: &Plain, nodes: &Nodes) -> bool {
    let id = |song: &Plain, of: Id, field: &str| song.get(&of)?.get(field)?.id();
    let same = |of: Id, field: &str| {
        let value = |song: &Plain| song.get(&of).and_then(|record| record.get(field).cloned());
        before.contains_key(&of) && value(before) == value(after)
    };
    after
        .keys()
        .filter(|id| id.kind() == Kind::Cable)
        .any(|cable| {
            let from = id(after, *cable, "from").unwrap();
            let mut to = id(after, *cable, "to").unwrap();
            let is = after[&from].get("is").and_then(Value::text);
            let is_macro = is.is_some_and(|is| nodes.get(is).unwrap().knob.is_some());
            let rack = id(after, from, "rack").filter(|_| is_macro);
            let mut stayed = same(to, "in");
            while let Some(holder) = id(after, to, "in").filter(|of| of.kind() == Kind::Node) {
                to = holder;
                stayed &= same(to, "in");
            }
            let as_before = ["from", "to"].iter().all(|field| same(*cable, field))
                && stayed
                && same(to, "rack")
                && ["rack", "is"].iter().all(|field| same(from, field));
            rack.is_some() && id(after, to, "rack") != rack && !as_before
        })
}

impl Fits<'_> {
    fn refuse(&mut self, broken: bool, rule: &'static str, why: Why) {
        if broken {
            self.broken.insert((rule, why));
        }
    }

    fn all(&self, kind: Kind) -> Vec<Id> {
        let ids = self.song.keys().copied();
        ids.filter(|id| id.kind() == kind).collect()
    }

    fn get(&self, id: Id, field: &str) -> Option<&Value> {
        self.song.get(&id)?.get(field)
    }

    fn id(&self, id: Id, field: &str) -> Option<Id> {
        self.get(id, field)?.id()
    }

    fn node(&self, id: Id) -> Option<&NodeInfo> {
        self.nodes.get(self.get(id, "is")?.text()?)
    }

    /// What this is in, what that is in, and so on.
    fn above(&self, id: Id) -> Vec<Id> {
        let mut all = vec![];
        let mut at = id;
        while let Some(owner) = self.id(at, "in") {
            assert!(!all.contains(&owner), "round in a circle");
            all.push(owner);
            at = owner;
        }
        all
    }

    fn sound(&self, id: Id) -> bool {
        id.kind() == Kind::Track || self.node(id).unwrap().gives_sound
    }

    fn places(&mut self) {
        let same = |a, b, fields: &[&str]| fields.iter().all(|f| self.get(a, f) == self.get(b, f));
        let time = |id, field: &str| self.get(id, field)?.time().map(|t| t.0);
        let mut found = vec![];
        for kind in KINDS.iter().map(|k| k.kind) {
            let all = self.all(kind);
            for (n, a) in all.iter().enumerate() {
                for b in &all[..n] {
                    let (a, b) = (*a, *b);
                    let clash = match kind {
                        Kind::Tempo | Kind::Signature => same(a, b, &["at"]),
                        Kind::Note => same(a, b, &["in", "at", "pitch"]),
                        Kind::Point => same(a, b, &["in", "at"]),
                        Kind::Curve => same(a, b, &["in", "node", "setting"]),
                        Kind::Cable => same(a, b, &["from", "tap", "to", "into"]),
                        Kind::Entry => {
                            let sample = self.id(a, "in").unwrap().kind() == Kind::Sample;
                            let at = |id| self.get(id, "set.at").cloned();
                            let at = |id| at(id).unwrap_or(Value::Whole(0));
                            sample && same(a, b, &["in"]) && at(a) == at(b)
                        }
                        Kind::Clip if self.get(a, "row").is_some() => same(a, b, &["in", "row"]),
                        Kind::Clip => match (time(a, "at"), time(b, "at")) {
                            (Some(x), Some(y)) if same(a, b, &["in"]) => {
                                let (x_ends, y_ends) =
                                    (x + time(a, "for").unwrap(), y + time(b, "for").unwrap());
                                x < y_ends && y < x_ends
                            }
                            _ => false,
                        },
                        _ => false,
                    };
                    found.push(clash);
                }
            }
        }
        self.refuse(found.contains(&true), "two at one place", Why::InTheWay);
        for sample in self.all(Kind::Sample) {
            let whole = |field| self.get(sample, field).and_then(Value::whole);
            if let (Some(from), Some(to)) = (whole("loop_from"), whole("loop_to")) {
                let bad = from >= to || to > whole("frames").unwrap();
                self.refuse(bad, "loop points", Why::NotAllowed);
            }
        }
    }

    fn inside(&mut self) {
        for node in self.all(Kind::Node) {
            let boxed = self.id(node, "in").unwrap().kind() == Kind::Node;
            let once = self.node(node).unwrap().runs_once;
            self.refuse(boxed && once, "once, in a box", Why::NotAllowed);
            let moves = self.get(node, "tempo").is_some();
            let can =
                self.id(node, "in") == Some(Id::SONG) && self.node(node).unwrap().knob.is_some();
            self.refuse(moves && !can, "moves the tempo", Why::NotAllowed);
            let info = self.node(node).unwrap();
            let rack = self.id(node, "rack");
            let macros = rack.is_some() && info.knob.is_some();
            let pinned = self.get(node, "pinned").is_some();
            let elsewhere = rack.is_some_and(|rack| self.id(rack, "in") != self.id(node, "in"));
            let never = self.get(node, "own").is_some() || info.only_sends_on;
            let wrong = elsewhere || rack.is_some() && never;
            self.refuse(pinned && !macros, "pinned", Why::NotAllowed);
            self.refuse(wrong, "in a rack", Why::NotAllowed);
        }
        for curve in self.all(Kind::Curve) {
            if let Some(clip) = self.id(curve, "in") {
                let above = self.above(self.id(curve, "node").unwrap());
                let on_it = above.last() == self.above(clip).last();
                self.refuse(!on_it, "another track's setting", Why::NotAllowed);
            }
        }
        for cable in self.all(Kind::Cable) {
            let (from, to) = (
                self.id(cable, "from").unwrap(),
                self.id(cable, "to").unwrap(),
            );
            let sound = self.sound(from);
            let into = self.get(cable, "into").and_then(Value::text);
            let info = self.node(to);
            let setting = into.and_then(|into| info?.setting(into));
            let boxed = info.is_some_and(|n| n.holds_nodes);
            let directly = self.id(from, "in") == Some(to);
            // Every box this leaves, besides by going into it.
            let to_is_in = [vec![to], self.above(to)].concat();
            let left = self
                .above(from)
                .into_iter()
                .filter(|a| a.kind() == Kind::Node);
            let leaves = left.filter(|a| !to_is_in.contains(a)).count() > 0;
            match setting {
                Some(setting) => {
                    self.refuse(sound && !setting.fast, "a slow setting", Why::NotAllowed);
                }
                None => {
                    self.refuse(!sound, "a control as sound", Why::NotAllowed);
                    self.refuse(boxed && !directly, "into a box", Why::NotAllowed);
                }
            }
            self.refuse(sound && leaves, "sound out of a box", Why::NotAllowed);
        }
    }

    fn own(&mut self) {
        let part = |id| self.nodes.part(self.get(id, "is")?.text()?);
        let mut own: BTreeMap<(Id, Part), usize> = BTreeMap::new();
        let mut wrong = false;
        for node in self.all(Kind::Node) {
            let track = self.id(node, "in").unwrap();
            match (self.get(node, "own"), part(node)) {
                (Some(_), Some(part)) if track.kind() == Kind::Track => {
                    *own.entry((track, part)).or_default() += 1;
                    wrong |= self.get(node, "on") != Some(&true.into());
                }
                (Some(_), _) | (None, Some(Part::In | Part::Out)) => wrong = true,
                (None, _) => {}
            }
        }
        for track in self.all(Kind::Track) {
            wrong |= Part::ALL
                .iter()
                .any(|part| own.get(&(track, *part)) != Some(&1));
        }
        self.refuse(wrong, "a track's own nodes", Why::NotAllowed);
    }

    /// With a rack off, the sound of one thing never gets anywhere twice because of it. Here every way there is is walked, from
    /// each source, but for what goes back on a circle, and any two that end in the same place are compared.
    /// The racks where it does.
    fn out_twice(&self) -> BTreeSet<Id> {
        let racks = self.all(Kind::Rack).into_iter();
        let off = racks.filter(|rack| self.get(*rack, "on") == Some(&false.into()));
        let twice = off.filter(|rack| {
            let ways = self.ways_with_it_off(*rack);
            let twice = |a: &Vec<End>, b: &Vec<End>| self.twice(*rack, a, b);
            ways.iter().any(|a| ways.iter().any(|b| twice(a, b)))
        });
        twice.collect()
    }

    /// Whether these go from one place to another, and the first goes through a node of the rack that the second goes past.
    fn twice(&self, rack: Id, a: &[End], b: &[End]) -> bool {
        if a[0] != b[0] || a.last() != b.last() {
            return false;
        }
        let place = |end: &End| b.iter().position(|other| other == end);
        (1..a.len() - 1).any(|n| {
            let is_in = self.id(a[n].0, "rack") == Some(rack);
            let before = a[..n].iter().rev().find_map(place);
            let after = a[n + 1..].iter().find_map(place);
            is_in && place(&a[n]).is_none() && before < after
        })
    }

    /// Every way through the rack's track from where sound comes from to anywhere outside the rack. A cable on a circle that goes to
    /// what's nearer to a source, or as near and with a lower id, isn't on any.
    fn ways_with_it_off(&self, rack: Id) -> Vec<Vec<End>> {
        let track = self.id(rack, "in").unwrap();
        let is_here = |id: Id| id.kind() == Kind::Node && self.id(id, "in") == Some(track);
        let is_in = |id: Id| self.id(id, "rack") == Some(rack);
        let passes = |id: Id| self.node(id).is_some_and(NodeInfo::takes_sound);
        let own = |id: Id| self.get(id, "own").is_some();
        // Something in the song itself is on no track, and stands for itself.
        let track_of = |id: Id| {
            let mut up = [id].into_iter().chain(self.above(id));
            up.find(|id| id.kind() == Kind::Track).unwrap_or(id)
        };
        let part = |track: Id, part: Part| {
            let mut nodes = self.all(Kind::Node).into_iter();
            nodes.find(|id| {
                let is = self.get(*id, "is").unwrap().text().unwrap();
                own(*id) && self.id(*id, "in") == Some(track) && self.nodes.part(is) == Some(part)
            })
        };
        let mut nothing_sounds = true;
        let mut cables: Vec<(End, End)> = vec![];
        for cable in self.all(Kind::Cable) {
            let trigger = self.get(cable, "into") == Some(&"trigger".into());
            if trigger || self.get(cable, "amount").is_some() {
                continue;
            }
            let [mut from, mut to] = ["from", "to"].map(|end| self.id(cable, end).unwrap());
            if from.kind() == Kind::Track {
                let after = self.get(cable, "tap") == Some(&"after".into());
                from = part(from, if after { Part::Out } else { Part::Mute }).unwrap();
            }
            if to.kind() == Kind::Track {
                to = part(to, Part::In).unwrap();
            }
            // Out of a box, or into one. What only adds up inside one isn't a way.
            let outermost = |id: Id| {
                let mut boxes = self
                    .above(id)
                    .into_iter()
                    .filter(|id| id.kind() == Kind::Node);
                boxes.next_back().unwrap_or(id)
            };
            let (from, to) = (outermost(from), outermost(to));
            if from == to && !is_here(from) || from == to && !passes(from) {
                continue;
            }
            if !is_here(from) && !is_here(to) {
                continue;
            }
            nothing_sounds &= is_here(from) && passes(from);
            let silent = |id: Id| is_in(id) && !passes(id);
            if silent(from) || silent(to) {
                continue;
            }
            let from = if !is_here(from) && own(from) {
                track_of(from)
            } else {
                from
            };
            let away = !is_here(to);
            cables.push(((from, false), (if away { track_of(to) } else { to }, away)));
        }
        let starts = cables.iter().map(|(from, _)| *from);
        let mut starts: BTreeSet<End> = starts
            .filter(|(id, _)| !is_here(*id) || !passes(*id))
            .collect();
        if nothing_sounds {
            // Then the first sound that comes in from another track has to be fine.
            starts.extend(part(track, Part::In).map(|id| (id, false)));
        }
        // How many cables away each thing is, from the nearest start.
        let far = |from: &BTreeSet<End>| {
            let mut far: BTreeMap<End, usize> = from.iter().map(|end| (*end, 0)).collect();
            for n in 0..cables.len() {
                for (from, to) in &cables {
                    if far.get(from) == Some(&n) {
                        far.entry(*to).or_insert(n + 1);
                    }
                }
            }
            far
        };
        let first = far(&starts);
        let place = |end: &End| (first.get(end).copied(), end.0);
        let goes_back = |(from, to): &(End, End)| {
            place(to) <= place(from) && far(&BTreeSet::from([*to])).contains_key(from)
        };
        let back: Vec<bool> = cables.iter().map(goes_back).collect();
        let mut back = back.into_iter();
        cables.retain(|_| !back.next().unwrap());
        let mut left: Vec<Vec<End>> = starts.into_iter().map(|end| vec![end]).collect();
        let mut all = vec![];
        while let Some(way) = left.pop() {
            let last = *way.last().unwrap();
            for (_, to) in cables.iter().filter(|(from, _)| *from == last) {
                if !way.contains(to) {
                    left.push([&way[..], &[*to]].concat());
                }
            }
            if way.len() > 1 && (last.1 || !is_in(last.0)) {
                all.push(way);
            }
        }
        all
    }

    /// Each box is looked at by itself, and then the song without what's in its boxes. In each, a cable
    /// joins the two things its ends are in.
    fn loops(&mut self) {
        let mut own = BTreeMap::new();
        let nodes = self.all(Kind::Node);
        for node in &nodes {
            let part = self
                .nodes
                .part(self.get(*node, "is").unwrap().text().unwrap());
            if self.get(*node, "own").is_some() {
                own.insert((self.id(*node, "in").unwrap(), part), *node);
            }
        }
        // Each end of a cable, and the boxes it's in, from the inside out.
        let line = |id: Id| {
            let boxes = self.above(id).into_iter();
            let boxes = boxes.filter(|a| a.kind() == Kind::Node);
            [id].into_iter().chain(boxes).collect::<Vec<Id>>()
        };
        let own_node = |id: Id, part| match id.kind() {
            Kind::Track => own.get(&(id, Some(part))).copied().unwrap_or(id),
            _ => id,
        };
        let mut cables = vec![];
        for cable in self.all(Kind::Cable) {
            let after = self.get(cable, "tap") == Some(&"after".into());
            let leaves = if after { Part::Out } else { Part::Mute };
            let from = own_node(self.id(cable, "from").unwrap(), leaves);
            let to = own_node(self.id(cable, "to").unwrap(), Part::In);
            let moves = self.get(cable, "amount").is_some();
            // Sound may go round where it goes into one of these.
            let through = !moves && self.node(to).is_some_and(|n| n.late_on_purpose);
            cables.push((line(from), line(to), moves, through));
        }
        let mut levels = vec![None];
        levels.extend(nodes.into_iter().map(Some));
        let mut found = false;
        for level in levels {
            // The thing at this level that has it, or is it.
            let at = |line: &[Id]| match level {
                None => line.last().copied(),
                Some(level) => {
                    let n = line.iter().position(|above| *above == level)?;
                    n.checked_sub(1).map(|n| line[n])
                }
            };
            let mut leads: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
            let mut all = leads.clone();
            let mut edges = vec![];
            for (from, to, moves, through) in &cables {
                let (Some(from_at), Some(to_at)) = (at(from), at(to)) else {
                    continue;
                };
                let both_deeper = from_at == to_at && from[0] != from_at && to[0] != to_at;
                let added_up = from_at == to_at && to[0] == to_at && from[0] != to[0] && !moves;
                if !both_deeper && !added_up {
                    all.entry(from_at).or_default().insert(to_at);
                    let is_edge = from_at != from[0] || to_at != to[0];
                    if is_edge {
                        edges.push((from_at, to_at));
                    }
                    if is_edge || !through {
                        leads.entry(from_at).or_default().insert(to_at);
                    }
                }
            }
            // Take away whatever leads nowhere, until that's nothing or a loop.
            loop {
                let before = leads.len();
                let still: BTreeSet<Id> = leads.keys().copied().collect();
                leads
                    .values_mut()
                    .for_each(|to| to.retain(|id| still.contains(id)));
                leads.retain(|_, to| !to.is_empty());
                if leads.len() == before {
                    break;
                }
            }
            found |= !leads.is_empty();
            // Through one of those too, nothing goes round across the edge of a box.
            found |= edges.iter().any(|(from, to)| {
                let (mut after, mut left) = (BTreeSet::new(), vec![*to]);
                while let Some(at) = left.pop() {
                    if after.insert(at) {
                        left.extend(all.get(&at).into_iter().flatten());
                    }
                }
                after.contains(from)
            });
        }
        self.refuse(found, "a loop", Why::Loop);
    }
}
