use super::*;
use crate::plan::CableId;
use kit::describe::find;
use nodes as _;

fn node(id: u64, is: &str) -> Node {
    Node::new(NodeId(id), find(is).unwrap())
}

fn cable(from: u64, to: u64, into: Goes) -> Cable {
    Cable {
        id: CableId(from * 100 + to),
        from: NodeId(from),
        to: NodeId(to),
        into,
    }
}

fn audio() -> Arc<kit::Audio> {
    Arc::new(kit::Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: vec![[0.0; 2]; 8].into(),
    })
}

/// An entry with this recording. The rest is where it starts.
fn entry(id: u32, sample: Option<Arc<kit::Audio>>) -> Entry {
    use kit::describe::Unit;
    let each = find("sampler").unwrap().list.as_ref().unwrap().each;
    let values = each.iter().map(|s| match s.unit {
        Unit::Sample => EntryValue::Sample(sample.clone()),
        _ => EntryValue::Number(s.start),
    });
    let values = values.collect();
    Entry { id, values }
}

/// A box (1) with a sampler (2) through a filter (3) that an envelope (4) opens, and an LFO (5) and an echo (6) outside.
#[derive(Clone)]
struct Song {
    nodes: Vec<Node>,
    cables: Vec<Cable>,
}

fn song(sample: &Arc<kit::Audio>) -> Song {
    let mut notes = node(1, "notes");
    let mut sampler = node(2, "sampler");
    sampler.list = vec![entry(1, Some(sample.clone())), entry(2, None)];
    notes.holds = vec![sampler, node(3, "filter"), node(4, "envelope")];
    Song {
        nodes: vec![notes, node(5, "lfo"), node(6, "level")],
        cables: vec![
            cable(2, 3, Goes::Sound),
            cable(3, 1, Goes::Sound),
            cable(4, 3, Goes::Setting("cutoff", 30.0)),
            cable(1, 6, Goes::Sound),
        ],
    }
}

/// Which nodes go on after this change, in order.
fn after(change: impl FnOnce(&mut Song)) -> Vec<u64> {
    let was = song(&audio());
    let mut now = was.clone();
    change(&mut now);
    let [a, b] = [&was, &now].map(|song| Patches::new(&song.nodes, &song.cables));
    let on = a.go_on(&b, |_| ROOM);
    let mut on: Vec<_> = on.into_iter().map(|id| id.0).collect();
    on.sort_unstable();
    on
}

/// How many notes the box was made for: as many as it starts with.
const ROOM: f32 = 16.0;

const ALL: [u64; 3] = [1, 5, 6];
const NOT_THE_BOX: [u64; 2] = [5, 6];

#[test]
fn everything_goes_on_whatever_its_order() {
    assert_eq!(after(|_| {}), ALL);
    let turned = |song: &mut Song| {
        song.nodes.reverse();
        song.nodes[2].holds.reverse();
        song.nodes[2].holds[2].list.reverse();
        song.cables.reverse();
        song.cables.iter_mut().for_each(|c| c.id.0 += 7);
    };
    assert_eq!(after(turned), ALL);
}

#[test]
fn numbers_change_nothing() {
    let numbers = |song: &mut Song| {
        song.nodes[0].set = vec![("attack", Set::Still(9.0)), ("voices", Set::Still(8.0))];
        song.nodes[0].holds[1].set = vec![("cutoff", Set::Still(500.0))];
        for value in &mut song.nodes[0].holds[0].list[0].values {
            if let EntryValue::Number(x) = value {
                *x += 1.0;
            }
        }
        song.cables[2].into = Goes::Setting("cutoff", -5.0);
    };
    assert_eq!(after(numbers), ALL);
}

#[test]
fn what_a_patch_is_made_of_makes_a_new_box() {
    let changes: [fn(&mut Song); 13] = [
        |song| song.nodes[0].holds.push(node(7, "saw")),
        |song| drop(song.nodes[0].holds.pop()),
        |song| song.nodes[0].holds[1] = node(3, "level"),
        |song| song.nodes[0].holds[1].on = false,
        |song| song.nodes[0].on = false,
        |song| {
            song.cables.remove(0);
        },
        |song| song.cables[0].to = NodeId(1),
        |song| song.cables[2].into = Goes::Setting("resonance", 30.0),
        |song| song.nodes[0].holds[0].list.push(entry(3, None)),
        |song| drop(song.nodes[0].holds[0].list.pop()),
        |song| song.nodes[0].holds[0].list[0] = entry(1, Some(audio())),
        |song| song.nodes[0].holds[0].list[0] = entry(1, None),
        // A control in it that something outside begins to follow.
        |song| song.cables.push(cable(4, 6, Goes::Setting("level", 3.0))),
    ];
    for (i, change) in changes.into_iter().enumerate() {
        assert_eq!(after(change), NOT_THE_BOX, "{i}");
    }
}

#[test]
fn a_recording_that_arrives_goes_in_where_it_is() {
    let fills = |song: &mut Song| song.nodes[0].holds[0].list[1] = entry(2, Some(audio()));
    assert_eq!(after(fills), ALL);
}

#[test]
fn more_voices_than_there_is_room_for_make_a_new_box() {
    for (voices, on) in [(ROOM, &ALL[..]), (ROOM + 1.0, &NOT_THE_BOX[..])] {
        let set = |song: &mut Song| song.nodes[0].set = vec![("voices", Set::Still(voices))];
        assert_eq!(after(set), on);
    }
    // A cable could move it all the way up.
    let moved = |song: &mut Song| song.cables.push(cable(5, 1, Goes::Setting("voices", 1.0)));
    assert_eq!(after(moved), NOT_THE_BOX);
}

#[test]
fn only_what_moves_a_setting_in_a_box_at_every_sample_needs_new_room() {
    let slow = |song: &mut Song| song.cables.push(cable(5, 3, Goes::Setting("cutoff", 1.0)));
    let fast = |song: &mut Song| song.cables.push(cable(6, 3, Goes::Setting("cutoff", 1.0)));
    assert_eq!(after(slow), ALL);
    assert_eq!(after(fast), NOT_THE_BOX);
}

#[test]
fn outside_a_box_only_the_kind_and_the_switch_count() {
    let cut = |song: &mut Song| {
        song.cables.pop();
    };
    assert_eq!(after(cut), ALL);
    let off = |song: &mut Song| song.nodes[1].on = false;
    assert_eq!(after(off), [1, 6]);
    let other = |song: &mut Song| song.nodes[2] = node(6, "mute");
    assert_eq!(after(other), [1, 5]);
    let gone = |song: &mut Song| drop(song.nodes.remove(1));
    assert_eq!(after(gone), [1, 6]);
}
