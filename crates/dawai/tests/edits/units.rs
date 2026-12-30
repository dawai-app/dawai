//! A node's page in `find` says which unit `by` takes, where that isn't the setting's own (#2164).
use super::*;

impl Desk {
    /// What `find` says of the node that has this id.
    fn page(&mut self, node: &str) -> String {
        let stage = self.song.stage();
        let (records, ready) = (stage.song().records(), stage.ready_sounds());
        let fields = json!({"for": [node]});
        find(records, ready, fields.as_object().unwrap()).unwrap()
    }

    fn step(&mut self, step: Json) -> Result<String, String> {
        self.call("Juniper", edit, json!({"steps": [step]}))
    }

    /// A track with a Notes box, and an LFO that can move things.
    fn with_an_lfo() -> Desk {
        let mut desk = Desk::new();
        desk.does(json!([
            {"add": "track", "name": "Bass"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [{"is": "saw"}]},
            {"add": "node", "is": "lfo", "name": "Mover", "to": "bass"}
        ]));
        desk
    }
}

/// The `by` that the page gives beside this setting.
fn said(page: &str, setting: &str) -> Option<String> {
    let line = page.lines().find(|line| {
        let rest = line
            .strip_prefix("  ")
            .and_then(|line| line.strip_prefix(setting));
        rest.is_some_and(|rest| rest.starts_with(':') || rest.starts_with(" ("))
    });
    let line = line.unwrap_or_else(|| panic!("no {setting} in {page}"));
    let (_, by) = line.split_once(" \"by\": \"")?;
    Some(by.strip_suffix("\".").expect("it ends the line").into())
}

/// The two that an agent ran into.
#[test]
fn what_the_page_says_is_taken_the_first_time() {
    let mut desk = Desk::with_an_lfo();
    for (node, setting, wrong, by) in [
        ("chorus", "time", "+6 ms", "x2"),
        ("free_lfo", "speed", "x7", "+12 st"),
    ] {
        desk.does(json!([{"add": "node", "is": node, "name": node, "to": "bass"}]));
        let to = format!("bass/{node}.{setting}");
        let no = desk.step(json!({"connect": "bass/mover", "to": to, "by": wrong}));
        let no = no.unwrap_err();
        assert!(no.contains(&format!("Use \"by\": \"{by}\"")), "{no}");
        let page = desk.page(node);
        assert_eq!(said(&page, setting).as_deref(), Some(by), "{page}");
        let done = desk.step(json!({"connect": "bass/mover", "to": to, "by": by}));
        assert!(done.is_ok(), "{done:?}");
    }
}

/// Where the page says something, the setting's own unit is refused with those words, and they're taken. Where it says
/// nothing, its own unit is taken.
#[test]
fn every_setting_of_every_node_takes_what_its_page_leads_to() {
    let nodes = translator::nodes();
    let mut told = 0;
    for node in nodes.all() {
        let mut desk = Desk::with_an_lfo();
        let page = desk.page(node.id);
        let mut added = false;
        for setting in &node.settings {
            let by = said(&page, setting.id);
            if setting.amount.is_none() {
                assert_eq!(by, None, "{page}");
                continue;
            }
            let own = setting.written.write(1.0);
            let Some(by) = by else {
                let taken = setting.read_amount(&own);
                assert!(taken.is_ok(), "{}.{}: {taken:?}", node.id, setting.id);
                continue;
            };
            told += 1;
            if !added {
                // On the track, or in the box if it plays notes.
                let add = |to| json!({"add": "node", "is": node.id, "name": "Tried", "to": to});
                let done = desk
                    .step(add("bass"))
                    .or_else(|_| desk.step(add("bass/voice")));
                assert!(done.is_ok(), "{}: {done:?}", node.id);
                added = true;
            }
            let to = format!("bass/tried.{}", setting.id);
            let no = desk.step(json!({"connect": "bass/mover", "to": to, "by": own}));
            let no = no.expect_err(&to);
            assert!(no.contains(&format!("Use \"by\": \"{by}\"")), "{to}: {no}");
            let done = desk.step(json!({"connect": "bass/mover", "to": to, "by": by}));
            assert!(done.is_ok(), "{to}: {done:?}");
        }
    }
    assert!(told > 10, "{told}");
}
