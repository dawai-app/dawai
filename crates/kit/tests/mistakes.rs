//! What the build says when the parts of `node!` are wrong or out of order, word for word.

/// Stands in for Rust's own, which `node!` calls with its message. This keeps the message instead of stopping the build.
macro_rules! compile_error {
    ($said:expr) => {
        const SAID: &str = $said;
    };
}

/// What the build says about a node with these parts after its `takes`.
macro_rules! said {
    ($($parts:tt)*) => { {
        kit::node! { id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], $($parts)* }
        SAID
    } };
}

#[track_caller]
fn must_move(said: &str, part: &str, to: &str) {
    assert_eq!(
        said,
        format!(
            "in `node!`, `{part}` is in the wrong place. Move it {to}. After `gives`, the order is: runs, delays, \
             late_on_purpose, only_sends, settings, list, shows, test_with. Only `settings` has to be there, as `settings: {{}}` if \
             there are none"
        )
    );
}

#[test]
fn a_part_in_the_wrong_place_is_told_where_to_go() {
    let said = said! {
        gives: Sound,
        settings: { hold: Switch = false, "Whether it holds."; }
        test_with: { hold: true }
        shows: { depth: Db(0.0..24.0), "How deep."; }
    };
    must_move(said, "test_with", "to the end");
    let said = said! {
        gives: Sound, settings: {}
        test_with: {}
        list rows: "Its rows." { key: Count(1.0..8.0) = 1.0, "Which."; }
    };
    must_move(said, "test_with", "to the end");
    let said = said! {
        gives: Sound, settings: {}
        shows: { depth: Db(0.0..24.0), "How deep."; }
        list rows: "Its rows." { key: Count(1.0..8.0) = 1.0, "Which."; }
    };
    must_move(said, "list", "above `shows`");

    let said = said! { gives: Sound, list rows: "Its rows." {} settings: {} };
    must_move(said, "list", "below `settings`");
    let said = said! { gives: Sound, shows: {} settings: {} };
    must_move(said, "shows", "below `settings`");
    let said = said! { gives: Sound, test_with: {} settings: {} };
    must_move(said, "test_with", "below `settings`");

    must_move(
        said! { gives: Sound, delays: 3.0 ms, runs: Once, settings: {} },
        "runs",
        "to just after `gives`",
    );
    must_move(
        said! { gives: Sound, only_sends: true, delays: 3.0 ms, settings: {} },
        "delays",
        "above `only_sends`",
    );
    must_move(
        said! { gives: Sound, late_on_purpose: true, delays: 3.0 ms, settings: {} },
        "delays",
        "above `late_on_purpose`",
    );
    must_move(
        said! { gives: Sound, only_sends: true, late_on_purpose: true, settings: {} },
        "late_on_purpose",
        "above `only_sends`",
    );
    must_move(
        said! { gives: Sound, settings: {} late_on_purpose: true },
        "late_on_purpose",
        "above `settings`",
    );
    must_move(
        said! { gives: Sound, settings: {} runs: Once },
        "runs",
        "above `settings`",
    );
    must_move(
        said! { gives: Sound, settings: {} delays: 3.0 ms },
        "delays",
        "above `settings`",
    );
    must_move(
        said! { gives: Sound, settings: {} shows: {} only_sends: true },
        "only_sends",
        "above `settings`",
    );
}

#[test]
fn a_part_that_is_there_twice_is_named() {
    let runs = said! { gives: Sound, runs: Once, runs: Once, settings: {} };
    assert_eq!(runs, "`node!` has two of `runs`. Take one out");
    let delays = said! { gives: Sound, delays: 3.0 ms, delays: 3.0 ms, settings: {} };
    assert_eq!(delays, "`node!` has two of `delays`. Take one out");
    let late = said! { gives: Sound, late_on_purpose: true, late_on_purpose: true, settings: {} };
    assert_eq!(late, "`node!` has two of `late_on_purpose`. Take one out");
    let only_sends = said! { gives: Sound, only_sends: true, only_sends: true, settings: {} };
    assert_eq!(only_sends, "`node!` has two of `only_sends`. Take one out");
    let list = said! { gives: Sound, settings: {} list a: "A." {} list b: "B." {} };
    assert_eq!(list, "`node!` has two of `list`. A node can have one");
    let shows = said! { gives: Sound, settings: {} shows: {} shows: {} };
    assert_eq!(
        shows,
        "`node!` has two of `shows`. Put all the numbers in one"
    );
    let test_with = said! { gives: Sound, settings: {} test_with: {} test_with: {} };
    assert_eq!(
        test_with,
        "`node!` has two of `test_with`. Put all it sets in one"
    );
    let settings = said! { gives: Sound, settings: {} settings: {} };
    assert_eq!(
        settings,
        "`node!` has two of `settings`. Put them all in one"
    );
}

#[test]
fn a_comma_is_asked_for_only_where_one_is_needed() {
    let missing = said! { gives: Sound settings: {} };
    assert_eq!(
        missing,
        "`node!` expected `gives: Sound,` after `takes`, and found `gives`. Each part above `settings` ends with a \
         comma. The parts, in order, are in plan/node-files.md"
    );
    let missing = said! { gives: Sound, runs: Once settings: {} };
    assert!(missing.contains("ends with a comma"), "{missing}");

    for said in [
        said! { gives: Sound, settings: {} show: {} },
        said! { gives: Sound, settings: {} shows: { depth: Db(0.0..24.0), "How deep." } },
        said! { gives: Sound, settings: {} test_with: { hold } },
        said! { gives: Sound, settings: {} list: {} },
        said! { gives: Sound, settings {} },
    ] {
        assert!(
            said.starts_with("`node!` expected ") && !said.contains("comma"),
            "{said}"
        );
    }
}

/// They're allowed there, so they mustn't hide what is wrong.
#[test]
fn commas_after_the_later_parts_change_nothing() {
    let said = said! {
        gives: Sound,
        settings: { hold: Switch = false, "Whether it holds."; },
        test_with: { hold: true },
        shows: { depth: Db(0.0..24.0), "How deep."; },
    };
    must_move(said, "test_with", "to the end");
    let said = said! {
        gives: Sound, settings: {},
        shows: { depth: Db(0.0..24.0), "How deep."; },
        list rows: "Its rows." { key: Count(1.0..8.0) = 1.0, "Which."; },
    };
    must_move(said, "list", "above `shows`");
    let said = said! {
        gives: Sound, settings: {},
        list rows: "Its rows." { key: Count(1.0..8.0) = 1.0, "Which." },
        shows: {},
        test_with: {},
    };
    assert!(
        said.starts_with("`key` needs a `;` after its help"),
        "{said}"
    );
}
