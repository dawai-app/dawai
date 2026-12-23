//! Holds every node to the shared rules, in `rules/mod.rs`. A new node is checked without anything here changing.
//! To check only one: `NODE=lfo cargo test -p nodes`.
mod rules;
use nodes as _;

/// Each one is a test of its own, so they run side by side.
macro_rules! rules {
    ($($name:ident)*) => {
        $(#[test] fn $name() { rules::hold_every_node_to(stringify!($name)); })*

        #[test]
        fn no_rule_is_left_out() {
            let here = [$(stringify!($name)),*];
            let missing: Vec<_> = rules::RULES.iter().map(|rule| rule.0).filter(|name| !here.contains(name)).collect();
            assert!(missing.is_empty(), "add {missing:?} to every_node.rs");
        }
    };
}
rules! {
    its_file_and_words_are_right
    every_setting_matters
    everything_in_its_list_matters
    what_can_be_moved_moves
    every_input_matters
    what_it_shows_changes
    it_is_the_same_every_time
    it_is_as_late_as_it_says
    a_reused_voice_is_like_a_new_one
    one_note_never_changes_another
    one_voice_sounds_like_one_of_eight
    a_control_that_moves_by_itself_has_a_depth
}
