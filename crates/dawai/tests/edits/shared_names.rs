//! A clip and a node on one track can have one name, and dawai never guesses between the two.
use super::*;

/// A Notes box "Panes" on a track "Pads", with its filter moved by an envelope.
fn pads() -> Desk {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Pads"},
        {"add": "node", "is": "notes", "name": "Panes", "to": "pads",
         "inside": [{"is": "saw"}, {"is": "filter"}, {"is": "envelope"}]},
    ]));
    desk
}

fn clip_panes() -> Json {
    json!({"add": "clip", "to": "pads", "name": "Panes", "row": true, "loop": "1 bar"})
}

impl Desk {
    /// The ids of the clip and the node called Panes.
    fn panes(&self) -> (Id, Id) {
        (self.id(Kind::Clip, "Panes"), self.id(Kind::Node, "Panes"))
    }

    /// What `launch` and a setting of the node take, and that `remove` asks.
    #[track_caller]
    fn never_guesses(&mut self) {
        let (clip, node) = self.panes();
        self.does(json!([
            {"notes": "pads/panes", "are": "1|1 C3 1"},
            {"set": {"pads/panes.loop": "2 bars", "pads/panes.release": "300 ms"}},
        ]));
        let record = self.records().get(node).unwrap();
        assert!(record.get("set.release").is_some());
        assert_eq!(self.records().naming_of(clip, Kind::Note).count(), 1);
        for step in [
            json!({"remove": "pads/panes"}),
            json!({"copy": "pads/panes"}),
            json!({"set": {"pads/panes.name": "Glass"}}),
        ] {
            let no = self.call("Juniper", edit, json!({"steps": [step]}));
            let no = no.expect_err("it could be either");
            assert!(no.contains("\"Pads/panes\" could be two things"), "{no}");
            assert!(no.contains(&format!("({clip})")), "{no}");
            assert!(no.contains(&format!("({node})")), "{no}");
        }
        let at = json!({"at": ["pads/panes"]});
        let no = self
            .call("Juniper", look, at)
            .expect_err("it could be either");
        assert!(no.contains("could be two things"), "{no}");
        let launch = json!({"do": [{"launch": "pads/panes"}]});
        let reply = self.call("Juniper", cue, launch);
        assert!(reply.is_ok(), "{reply:?}");
    }
}

#[test]
fn a_clip_can_have_the_name_of_a_node_that_is_there() {
    let mut desk = pads();
    let reply = desk.call("Juniper", edit, json!({"steps": [clip_panes()]}));
    let reply = reply.unwrap();
    let (clip, node) = desk.panes();
    let says = format!(
        "Pads has a node Panes too. Where it could be either, say {clip} for the clip and {node} for the node."
    );
    assert!(reply.contains(&says), "{reply}");
    desk.never_guesses();
}

#[test]
fn a_node_can_have_the_name_of_a_clip_that_is_there() {
    let mut desk = Desk::new();
    // A track with a clip needs something that sounds.
    desk.does(json!([
        {"add": "track", "name": "Pads"},
        {"add": "node", "is": "notes", "name": "Lead", "to": "pads", "inside": [{"is": "saw"}]},
        clip_panes(),
    ]));
    let node = json!({"add": "node", "is": "notes", "name": "Panes", "to": "pads",
        "inside": [{"is": "saw"}, {"is": "filter"}, {"is": "envelope"}]});
    let reply = desk
        .call("Juniper", edit, json!({"steps": [node]}))
        .unwrap();
    let (clip, node) = desk.panes();
    let says = format!(
        "Pads has a clip Panes too. Where it could be either, say {clip} for the clip and {node} for the node."
    );
    assert!(reply.contains(&says), "{reply}");
    desk.never_guesses();
}

#[test]
fn connect_and_after_take_the_node() {
    let mut desk = pads();
    desk.does(json!([clip_panes()]));
    desk.does(json!([
        {"add": "node", "is": "filter", "name": "Late", "to": "pads", "after": "pads/panes"},
        {"add": "node", "is": "filter", "name": "Early", "after": "panes", "to": "pads"},
        {"connect": "pads/panes", "to": "pads"},
    ]));
    assert!(desk.goes("Panes").contains(&"Early".into()));
}

/// Two nodes still can't share one, and neither can two clips.
#[test]
fn only_a_clip_and_a_node_share() {
    let mut desk = pads();
    desk.does(json!([clip_panes()]));
    let node = json!({"add": "node", "is": "filter", "name": "Panes", "to": "pads"});
    assert!(desk.refuses(json!([node])).contains("already has"));
    assert!(desk.refuses(json!([clip_panes()])).contains("already has"));
}

/// A copy keeps its clip's name, and says nothing: the track shared it already.
#[test]
fn copies_of_a_shared_name_say_nothing() {
    let mut desk = pads();
    desk.does(json!([
        {"add": "clip", "to": "pads", "name": "Panes", "at": "1|1", "loop": "1 bar", "for": "1 bar"},
    ]));
    let (clip, _) = desk.panes();
    for steps in [
        json!([{"copy": clip.to_string(), "at": "2|1"}, {"copy": clip.to_string(), "at": "3|1"}]),
        json!([{"copy": ["pads"], "bars": "1-3", "at": "9|1"}]),
    ] {
        let reply = desk.call("Juniper", edit, json!({"steps": steps}));
        let reply = reply.unwrap();
        assert!(!reply.contains("Panes too"), "{reply}");
    }
    assert!(desk.records().of(Kind::Clip).count() > 3);
}
