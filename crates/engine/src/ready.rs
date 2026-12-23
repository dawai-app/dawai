//! Makes a plan ready to play. Everything is reserved, worked out and checked here, so that playing does none of it.
use crate::gate::Gate;
use crate::kept::Kept;
use crate::order::{Knot, lateness, order};
use crate::out::Out;
use crate::plan::{Cable, CableId, Entry, EntryValue, Goes, Node, NodeId, Plan, Set, Track};
use crate::settings::{Mover, Moving};
use kit::SampleRate;
use kit::describe::{Def, Gives, Input, Setting, Unit};
use kit::engine::{Runner, mix};
use std::collections::HashMap;
use time::TimeMap;

/// How long a node that fails takes to fade out, so that it doesn't click.
const FADE_MS: f32 = 5.0;

/// A plan that can be played at once. Make it away from the audio thread: this is where all the work is.
pub struct Ready {
    pub(crate) time: TimeMap,
    pub(crate) rate: u32,
    /// In the order they run.
    pub(crate) nodes: Vec<Playing>,
    /// What each of them gives.
    pub(crate) outs: Vec<Out>,
    /// How many samples late nodes run, each once. A node's `place` is one of these.
    pub(crate) latenesses: Vec<usize>,
    /// Which node goes to the speakers, and how late its sound is.
    pub(crate) heard: usize,
    pub(crate) late: usize,
    /// The cables that can be shut while it plays, in the order of their ids.
    pub(crate) gates: Vec<(CableId, Gate)>,
    /// The most settings any node has, and the most values and entries in any list.
    pub(crate) most: [usize; 3],
}

/// A node that's ready to play.
pub(crate) struct Playing {
    pub runner: Box<dyn Runner<1>>,
    pub id: NodeId,
    pub on: bool,
    /// What it does while it's off, or once it has failed.
    pub round: Round,
    pub place: usize,
    pub sounds: Vec<Comes>,
    pub triggers: Vec<Comes>,
    pub settings: Vec<Moving>,
    pub list: Vec<Entry>,
    /// Where its random numbers come from.
    pub seed: u32,
}

/// Sound that comes in by one cable.
#[derive(Clone, Copy)]
pub(crate) struct Comes {
    /// Which node it's from, in the order they run.
    pub from: usize,
    pub wait: usize,
    /// Which gate it goes through, if it can be shut.
    pub gate: Option<usize>,
}

/// What goes round a node that isn't playing.
pub(crate) struct Round {
    /// The sound that came in, and how many samples late it goes out. Without it, nothing does.
    pub through: Option<(Kept<[f32; 2]>, usize)>,
    /// What's left of the node's own sound, right after it failed.
    pub fading: Fading,
}

/// Something that would jump, brought down to nothing instead.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fading {
    pub from: [f32; 2],
    /// How many samples are left, of how many.
    pub left: usize,
    pub long: usize,
}

impl Ready {
    /// `rate` is samples a second, from 8,000 to 384,000. A mistake in the plan is refused, and says which node it is.
    pub fn new(plan: Plan, rate: u32) -> Result<Ready, String> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(format!(
                "It can't play {rate} samples a second. It takes 8,000 to 384,000."
            ));
        }
        let samples = SampleRate(rate as f32);
        let Plan {
            time,
            tracks,
            cables,
            heard,
        } = plan;
        let track_sizes: Vec<_> = tracks.iter().map(|track| track.nodes.len()).collect();
        let nodes: Vec<Node> = tracks
            .into_iter()
            .flat_map(|Track { nodes }| nodes)
            .collect();
        let place = by_id(&nodes)?;
        let ends = cables.iter().map(|cable| check(cable, &nodes, &place));
        let ends: Vec<(usize, usize)> = ends.collect::<Result<_, _>>()?;
        let heard = *(place.get(&heard)).ok_or(format!("there's no node {} to hear", heard.0))?;
        if nodes[heard].is.gives != Gives::Sound {
            return Err(format!("{} gives no sound to hear", name(&nodes[heard])));
        }

        let mut knots: Vec<_> = (nodes.iter())
            .map(|node| Knot {
                from: vec![],
                delays: samples.samples(node.is.delays),
            })
            .collect();
        for &(from, to) in &ends {
            knots[to].from.push(from);
        }
        let order = order(&knots).map_err(|round| {
            let names: Vec<_> = round.iter().map(|&i| name(&nodes[i])).collect();
            format!("the cables go round in a loop: {}", names.join(" > "))
        })?;
        let late = lateness(&knots, &order);

        // From here on a node is known by when it runs.
        let mut runs = vec![0; nodes.len()];
        for (at, &node) in order.iter().enumerate() {
            runs[node] = at;
        }
        let mut track = vec![];
        for (i, long) in track_sizes.into_iter().enumerate() {
            track.extend(std::iter::repeat_n(i, long));
        }
        let mut gates: Vec<_> = (cables.iter().zip(&ends))
            .filter(|(cable, (from, to))| cable.into == Goes::Sound && track[*from] != track[*to])
            .map(|(cable, _)| (cable.id, Gate::open(samples)))
            .collect();
        gates.sort_by_key(|(id, _)| *id);
        gates.dedup_by_key(|(id, _)| *id);
        let mut comes_in: Vec<Vec<(Comes, Goes)>> = vec![vec![]; nodes.len()];
        let mut longest_wait = vec![0; nodes.len()];
        for (cable, &(from, to)) in cables.iter().zip(&ends) {
            let wait = late[to] - (late[from] + knots[from].delays);
            longest_wait[from] = longest_wait[from].max(wait);
            let between = cable.into == Goes::Sound && track[from] != track[to];
            let gate = gates.binary_search_by_key(&cable.id, |(id, _)| *id).ok();
            let comes = Comes {
                from: runs[from],
                wait,
                gate: gate.filter(|_| between),
            };
            comes_in[to].push((comes, cable.into));
        }
        let mut latenesses = late.clone();
        latenesses.sort_unstable();
        latenesses.dedup();

        let mut ready = Ready {
            time,
            rate,
            nodes: Vec::with_capacity(nodes.len()),
            outs: Vec::with_capacity(nodes.len()),
            late: late[heard] + knots[heard].delays,
            heard: runs[heard],
            latenesses,
            gates,
            most: [0; 3],
        };
        let mut nodes: Vec<_> = nodes.into_iter().map(Some).collect();
        for &at in &order {
            let Some(node) = nodes[at].take() else {
                continue; // each is in the order once
            };
            let gives = node.is.gives;
            ready.outs.push(Out::new(gives, longest_wait[at]));
            let comes_in = &comes_in[at];
            let mut playing = play(node, comes_in, &ready.outs, samples)?;
            playing.place = ready.latenesses.partition_point(|&l| l < late[at]);
            let list = &playing.list;
            let sizes = [
                playing.settings.len(),
                list.iter().map(|entry| entry.values.len()).sum(),
                list.len(),
            ];
            for (most, size) in ready.most.iter_mut().zip(sizes) {
                *most = size.max(*most);
            }
            ready.nodes.push(playing);
        }
        Ok(ready)
    }

    /// How many samples later than written everything is heard, because of nodes that delay the sound.
    pub fn late(&self) -> usize {
        self.late
    }
}

/// How a message calls a node.
fn name(node: &Node) -> String {
    format!("{} (node {})", node.is.name, node.id.0)
}

fn by_id(nodes: &[Node]) -> Result<HashMap<NodeId, usize>, String> {
    let mut place = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        if place.insert(node.id, i).is_some() {
            return Err(format!("two nodes have the id {}", node.id.0));
        }
    }
    Ok(place)
}

/// Where a cable comes from and goes, if it can.
fn check(
    cable: &Cable,
    nodes: &[Node],
    place: &HashMap<NodeId, usize>,
) -> Result<(usize, usize), String> {
    let find = |id: NodeId| {
        let found = place.get(&id).copied();
        found.ok_or(format!(
            "cable {} is on node {}, which isn't there",
            cable.id.0, id.0
        ))
    };
    let (from, to) = (find(cable.from)?, find(cable.to)?);
    let (gives, takes) = (&nodes[from], &nodes[to]);
    let sound = gives.is.gives == Gives::Sound;
    let into = |input: Input| {
        if !takes.is.takes(input) {
            return Err(format!("{} takes no {input:?}", name(takes)));
        }
        if !sound {
            let (gives, takes) = (name(gives), name(takes));
            return Err(format!(
                "{gives} gives no sound, so it can't go into {takes} as {input:?}"
            ));
        }
        Ok((from, to))
    };
    match cable.into {
        Goes::Sound => into(Input::Sound),
        Goes::Trigger => into(Input::Trigger),
        Goes::Setting(id, amount) => {
            let setting = setting(takes, id)?;
            if !setting.amount(amount).is_some_and(f32::is_finite) {
                return Err(format!("{}: {id} can't be moved by {amount}", name(takes)));
            }
            if sound && !setting.fast {
                return Err(format!("{}: a sound can't move {id}", name(takes)));
            }
            Ok((from, to))
        }
    }
}

fn setting(node: &Node, id: &str) -> Result<&'static Setting, String> {
    (node.is.setting(id)).ok_or_else(|| format!("{} has no setting \"{id}\"", name(node)))
}

fn play(
    node: Node,
    comes_in: &[(Comes, Goes)],
    outs: &[Out],
    rate: SampleRate,
) -> Result<Playing, String> {
    let into = |input: Goes| {
        let these = comes_in.iter().filter(|c| c.1 == input);
        these.map(|(comes, _)| *comes).collect()
    };
    let (sounds, triggers) = (into(Goes::Sound), into(Goes::Trigger));
    let mut set: Vec<Set> = (node.is.settings.iter())
        .map(|s| match s.unit {
            Unit::Sample => Set::Sample(None),
            _ => Set::Still(s.start),
        })
        .collect();
    for (id, by) in &node.set {
        let setting = setting(&node, id)?;
        check_set(setting, by).map_err(|wrong| format!("{}: {wrong}", name(&node)))?;
        if let Some(at) = node.is.settings.iter().position(|s| s.id == *id) {
            set[at] = by.clone();
        }
    }
    check_list(&node)?;
    let movers = |setting: &Setting| {
        let mover = |&(Comes { from, wait, .. }, into): &(Comes, Goes)| {
            let Goes::Setting(id, amount) = into else {
                return None;
            };
            (id == setting.id).then_some(Mover {
                from,
                wait,
                amount: setting.amount(amount)?,
                fast: setting.fast && !matches!(outs[from], Out::Control(_)),
            })
        };
        comes_in.iter().filter_map(mover).collect()
    };
    let settings = (node.is.settings.iter().zip(set))
        .map(|(setting, set)| Moving::new(setting, set, movers(setting), rate))
        .collect();
    Ok(Playing {
        runner: (node.is.one)(rate),
        id: node.id,
        on: node.on,
        round: round(node.is, rate),
        place: 0,
        sounds,
        triggers,
        settings,
        list: node.list,
        seed: mix(node.id.0 as u32, (node.id.0 >> 32) as u32),
    })
}

fn round(is: &Def, rate: SampleRate) -> Round {
    let goes_through = is.gives == Gives::Sound && is.takes(Input::Sound);
    let late = rate.samples(is.delays);
    Round {
        through: goes_through.then(|| (Kept::new(late + 1, [0.0; 2]), late)),
        fading: Fading {
            long: rate.samples(FADE_MS),
            ..Fading::default()
        },
    }
}

fn check_set(setting: &Setting, by: &Set) -> Result<(), String> {
    let id = setting.id;
    match by {
        Set::Sample(_) if setting.unit == Unit::Sample => Ok(()),
        Set::Sample(_) => Err(format!("{id} isn't a recording")),
        Set::Still(x) => setting.check(*x),
        Set::Curve(curve) if curve.points.is_empty() => Err(format!("{id} has an empty curve")),
        Set::Curve(curve) => {
            if curve.points.windows(2).any(|p| p[0].at >= p[1].at) {
                return Err(format!("{id} has a curve whose points aren't in order"));
            }
            curve.points.iter().try_for_each(|p| setting.check(p.value))
        }
    }
}

fn check_list(node: &Node) -> Result<(), String> {
    let each = node.is.list.as_ref().map_or(&[][..], |list| list.each);
    for entry in &node.list {
        let wrong = |what: String| Err(format!("{}, entry {}: {what}", name(node), entry.id));
        if entry.values.len() != each.len() || each.is_empty() {
            return wrong(format!(
                "it has {} values, not {}",
                entry.values.len(),
                each.len()
            ));
        }
        for (setting, value) in each.iter().zip(&entry.values) {
            let right = match (setting.unit, value) {
                (Unit::Sample, EntryValue::Sample(_)) | (Unit::Text, EntryValue::Text(_)) => Ok(()),
                (_, EntryValue::Number(x)) => setting.check(*x),
                _ => Err(format!("{} is another kind of value", setting.id)),
            };
            if let Err(what) = right {
                return wrong(what);
            }
        }
    }
    Ok(())
}
