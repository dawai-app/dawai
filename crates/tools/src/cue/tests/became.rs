//! Lines about changes that were cancelled or came early: one for each cause, and never many.
use super::*;
use stage::Told;

fn told(song: &mut Pretend, all: &[(u64, Told)]) -> Vec<String> {
    let who = who("me");
    let call = Call {
        by: &who,
        name: "Juniper",
        is_new: false,
        fields: &Map::new(),
        here: &[],
        dawai: song,
    };
    crate::cue::became::told(&call, all)
}

#[test]
fn many_numbers_with_one_cause_are_one_line() {
    let mut song = playing();
    let by = who("Fern");
    let all: Vec<(u64, Told)> = { 901..906 }
        .map(|number| (number, Told::Cancelled { by: by.clone() }))
        .collect();
    let said = told(&mut song, &all);
    assert_eq!(said.len(), 1, "{said:?}");
    let line = "#901, #902, #903 and 2 more won't happen: ";
    assert!(said[0].starts_with(line), "{said:?}");
}

#[test]
fn many_causes_are_three_lines_and_one_for_the_rest() {
    let mut song = playing();
    let because = |because| Told::CameForward { because };
    let all: Vec<(u64, Told)> = (0..20).map(|n| (901 + n, because(950 + n))).collect();
    let said = told(&mut song, &all);
    assert_eq!(said.len(), 4, "{said:?}");
    let first = "#901 landed early, because someone's #950 needed it. Nothing is wrong with it.";
    assert_eq!(said[0], first);
    let rest = "#904, #905, #906 and 14 more landed early too, because later changes needed them.";
    assert_eq!(said[3], rest);
}
