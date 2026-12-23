//! Holds every node to the shared rules, in `rules/mod.rs`. A new node is checked without anything here changing.
//! To check only one, with its own tests: `NODE=lfo cargo test -p nodes --lib -- lfo:: every_node::`.
//!
//! It's in the same program as the nodes' own tests, so that changing a node builds one program and not two.
#[path = "../tests/rules/mod.rs"]
mod rules;
use kit::CountMemory;
use kit::describe::{find, nodes};
use rules::{RULES, Rule, broken, turning_makes_no_click_in_full};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Holds every node to a rule, several at a time, and says everything that's wrong at once.
fn hold_every_node_to(name: &str) {
    let (_, rule) = RULES
        .iter()
        .find(|rule| rule.0 == name)
        .expect("there's no such rule");
    hold_every_node_to_this(*rule);
}

fn hold_every_node_to_this(rule: Rule) {
    let uses = CountMemory::uses();
    drop(std::hint::black_box(Box::new([0u8; 64])));
    assert!(
        CountMemory::uses() > uses,
        "the counting of memory is broken, so nothing would notice `run` reserving some"
    );

    let defs = match std::env::var("NODE") {
        Ok(id) => {
            vec![find(&id).unwrap_or_else(|| panic!("NODE is \"{id}\", and there's no such node"))]
        }
        Err(_) => nodes(),
    };
    assert!(!defs.is_empty(), "no nodes were found");
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|scope| {
        for _ in 0..thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(defs.len())
        {
            scope.spawn(|| {
                while let Some(def) = defs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(what) = broken(rule, def) {
                        let file = def
                            .module
                            .trim_start_matches("nodes::")
                            .trim_start_matches("r#");
                        let what = format!("crates/nodes/src/all/{file}.rs: {what}");
                        wrong.lock().unwrap().push(what);
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// Each one is a test of its own, so they run side by side.
macro_rules! rules {
    ($($name:ident)*) => {
        $(#[test] fn $name() { hold_every_node_to(stringify!($name)); })*

        #[test]
        fn no_rule_is_left_out() {
            let here = [$(stringify!($name)),*];
            let missing: Vec<_> = RULES.iter().map(|rule| rule.0).filter(|name| !here.contains(name)).collect();
            assert!(missing.is_empty(), "add {missing:?} to every_node.rs");
        }
    };
}
rules! {
    its_description_is_right
    every_setting_matters
    everything_in_its_list_matters
    every_entry_in_its_list_matters
    what_can_be_moved_moves
    every_input_matters
    what_it_shows_changes
    it_is_the_same_every_time
    it_is_as_late_as_it_says
    a_reused_voice_is_like_a_new_one
    one_note_never_changes_another
    one_voice_sounds_like_one_of_eight
    a_control_that_moves_by_itself_has_a_depth
    it_sounds_the_same_at_another_rate
    turning_makes_no_click
}

/// Both ways, further, dragged, with a tempo that glides, and at another rate too.
#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn turning_makes_no_click_in_full_for_every_node() {
    hold_every_node_to_this(turning_makes_no_click_in_full);
}
