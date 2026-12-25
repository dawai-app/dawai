use super::*;
use crate::plan::{Cable, Set};
use kit::SampleRate;
use kit::describe::find;
use nodes as _;

fn node(id: u64, is: &str) -> Node {
    Node::new(NodeId(id), find(is).unwrap())
}

/// One track: a box (1) with a saw (2) in it, a level (3) and out (4).
#[derive(Clone)]
struct Song {
    nodes: Vec<Node>,
    cables: Vec<(u64, u64)>,
}

fn song() -> Song {
    let mut notes = node(1, "notes");
    notes.holds = vec![node(2, "saw")];
    Song {
        nodes: vec![notes, node(3, "level"), node(4, "out")],
        cables: vec![(2, 1), (1, 3), (3, 4)],
    }
}

impl Song {
    /// A cable's id says where it goes, so in every plan the same one has the same.
    fn plan(&self) -> crate::Plan {
        let signature = time::SignatureChange {
            at: time::Ticks(0),
            top: 4,
            bottom: 4,
        };
        let tempo = time::TempoChange {
            at: time::Ticks(0),
            bpm: 120.0,
            glides: false,
        };
        let cable = |&(from, to): &(u64, u64)| Cable {
            id: CableId(from * 100 + to),
            from: NodeId(from),
            to: NodeId(to),
            into: Goes::Sound,
        };
        crate::Plan {
            time: time::TimeMap::new(&[signature], &[tempo]).unwrap(),
            tracks: vec![crate::plan::Track {
                nodes: self.nodes.clone(),
                ..Default::default()
            }],
            cables: self.cables.iter().map(cable).collect(),
            heard: NodeId(4),
        }
    }

    fn after(&self, before: &mut Described) -> Described {
        crate::Ready::after(self.plan(), 48_000, before, &[])
            .unwrap()
            .1
    }
}

/// Every line that fades or isn't in the plan any more: from where to where, and `+` or `-` for how it fades.
fn told(now: &Described) -> Vec<String> {
    let id = |i: usize| now.nodes.all[i].id.0;
    let mut all: Vec<_> = (now.lines.iter())
        .filter(|line| line.old || line.fade.is_some())
        .map(|line| {
            let to = line.to.map_or("speakers".into(), |to| id(to).to_string());
            let fade = line.fade.map_or("", |f| if f.opens { " +" } else { " -" });
            let old = if line.old { "old " } else { "" };
            format!("{old}{} > {to}{fade}", id(line.from))
        })
        .collect();
    all.sort();
    all
}

fn leaving(now: &Described) -> usize {
    now.each.iter().filter(|known| known.leaves).count()
}

#[test]
fn the_first_plan_and_the_same_one_again_fade_nothing() {
    let mut before = song().after(&mut Described::default());
    for _ in 0..3 {
        assert!(told(&before).is_empty());
        let mut again = song();
        again.nodes.reverse();
        again.cables.reverse();
        let now = again.after(&mut before);
        assert_eq!(leaving(&now), 0);
        before = now;
    }
}

#[test]
fn a_node_that_goes_fades_and_what_takes_its_place_too() {
    let mut before = song().after(&mut Described::default());
    let mut now = song();
    now.nodes.remove(1);
    now.cables = vec![(2, 1), (1, 4)];
    let mut now = now.after(&mut before);
    assert_eq!(told(&now), ["1 > 4 +", "old 1 > 3", "old 3 > 4 -"]);
    assert_eq!(leaving(&now), 1);
    // Once it's silent, it's gone at the next plan.
    let over: Vec<_> = now.lines.iter().filter_map(|l| l.fade).collect();
    let over: Vec<_> = over.iter().map(|fade| fade.serial).collect();
    now.forget(&over);
    assert!(told(&now).is_empty());
    let mut same = song();
    same.nodes.remove(1);
    same.cables = vec![(2, 1), (1, 4)];
    assert_eq!(leaving(&same.after(&mut now)), 0);
}

/// The nodes of a circle keep each other, so what's asked is whether they still lead to anything that stays.
#[test]
fn a_circle_that_goes_is_let_go_once_it_is_silent_and_one_that_stays_never_is() {
    let mut round = song();
    round.nodes.extend([node(5, "delay"), node(6, "level")]);
    round.cables.extend([(3, 5), (5, 6), (6, 5), (5, 4)]);
    let mut before = round.after(&mut Described::default());
    let mut now = song().after(&mut before);
    assert_eq!(leaving(&now), 2, "both still ring");
    let mut later = song().after(&mut now);
    assert_eq!(leaving(&later), 2, "too early");
    let silent = |now: &Described| -> Vec<u64> {
        let fades = now.lines.iter().filter_map(|line| line.fade);
        fades.map(|fade| fade.serial).collect()
    };
    let over = silent(&later);
    later.forget(&over);
    assert_eq!(leaving(&song().after(&mut later)), 0, "never let go");

    // One that's still in the song, but goes nowhere, is there after every plan.
    round.cables.retain(|cable| *cable != (5, 4));
    let mut before = round.after(&mut Described::default());
    let mut now = round.after(&mut before);
    let over = silent(&now);
    now.forget(&over);
    let then = round.after(&mut now);
    assert_eq!(leaving(&then), 0);
    let there = |id: u64| then.nodes.all.iter().any(|node| node.id.0 == id);
    assert!(there(5) && there(6));
    assert!(
        told(&then).is_empty(),
        "nothing begins again: {:?}",
        told(&then)
    );
}

#[test]
fn what_still_fades_does_so_through_the_next_plan() {
    let mut before = song().after(&mut Described::default());
    let mut cut = song();
    cut.nodes.remove(1);
    cut.cables = vec![(2, 1), (1, 4)];
    let mut now = cut.after(&mut before);
    let serials = |of: &Described| {
        let mut all: Vec<_> = of
            .lines
            .iter()
            .filter_map(|l| l.fade)
            .map(|f| f.serial)
            .collect();
        all.sort_unstable();
        all
    };
    let after = cut.after(&mut now);
    assert_eq!(told(&after), told(&now));
    assert_eq!(serials(&after), serials(&now));
}

#[test]
fn a_box_with_another_patch_rings_and_the_fifth_oldest_fades() {
    let mut before = song().after(&mut Described::default());
    for count in 1..=6 {
        let mut other = song();
        other.nodes[0].holds.push(node(10 + count, "saw"));
        let now = other.after(&mut before);
        let rings = told(&now).iter().filter(|t| *t == "old 1 > 3").count() as u64;
        let fades = told(&now).iter().filter(|t| *t == "old 1 > 3 -").count() as u64;
        assert_eq!((rings, fades), (count.min(4), count.saturating_sub(4)));
        before = now;
    }
}

#[test]
fn switched_off_it_is_a_new_one_and_both_fade() {
    let mut before = song().after(&mut Described::default());
    let mut off = song();
    off.nodes[1].on = false;
    let now = off.after(&mut before);
    assert_eq!(told(&now), ["3 > 4 +", "old 1 > 3", "old 3 > 4 -"]);
}

#[test]
fn turned_round_the_old_way_is_cut_where_it_would_close_a_loop() {
    let build = |cables: Vec<(u64, u64)>| Song {
        nodes: vec![
            node(3, "level"),
            node(5, "level"),
            node(6, "saw"),
            node(4, "out"),
        ],
        cables,
    };
    let mut before = build(vec![(6, 3), (3, 5), (5, 4)]).after(&mut Described::default());
    let now = build(vec![(6, 5), (5, 3), (3, 4)]).after(&mut before);
    let cut: Vec<_> = now.lines.iter().filter(|line| line.cut).collect();
    assert_eq!(cut.len(), 1);
    assert!(cut[0].old && cut[0].fade.is_some_and(|fade| !fade.opens));
}

#[test]
fn a_change_of_an_amount_and_a_cable_is_one_new_patch() {
    let build = |amount: f32, more: bool| {
        let mut notes = node(1, "notes");
        notes.set = vec![("voices", Set::Still(8.0))];
        notes.holds = vec![node(2, "saw"), node(3, "filter"), node(5, "envelope")];
        let mut plan = Song {
            nodes: vec![notes, node(4, "out")],
            cables: vec![(2, 3), (3, 1), (1, 4)],
        }
        .plan();
        let mut moves = |id, into| {
            let (from, to) = (NodeId(5), NodeId(3));
            plan.cables.push(Cable {
                id: CableId(id),
                from,
                to,
                into,
            });
        };
        moves(1, Goes::Setting("cutoff", amount));
        if more {
            moves(2, Goes::Setting("resonance", 10.0));
        }
        plan
    };
    let after =
        |plan, before: &mut Described| crate::Ready::after(plan, 48_000, before, &[]).unwrap().1;
    let mut before = after(build(30.0, false), &mut Described::default());
    for amount in [29.0, 0.0, -30.0] {
        before = after(build(amount, false), &mut before);
        assert_eq!(leaving(&before), 0);
    }
    // The box and the three in it.
    assert_eq!(leaving(&after(build(5.0, true), &mut before)), 4);
}

#[test]
fn what_leaves_makes_nothing_later() {
    let delays = SampleRate(48_000.0).samples(find("limiter").unwrap().delays);
    assert!(delays > 0);
    let mut with = song();
    with.nodes[1] = node(3, "limiter");
    let mut before = with.after(&mut Described::default());
    let late = |of: &Described, id: u64| {
        let i = (0..of.each.len()).find(|&i| of.nodes.all[i].id.0 == id && !of.each[i].leaves);
        of.late[i.unwrap()]
    };
    assert_eq!(late(&before, 4), delays);
    let mut now = song();
    now.nodes.remove(1);
    now.cables = vec![(2, 1), (1, 4)];
    assert_eq!(late(&now.after(&mut before), 4), 0);
}
