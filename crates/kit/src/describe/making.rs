//! What `node!` uses to make and check a description, while building.
use super::units::{Moves, Unit};

pub trait Choices: Copy {
    const NAMES: &'static [&'static str];
    fn at(place: f32) -> Self;
}

pub fn next<'g, T>(given: &mut std::slice::Iter<'g, T>) -> &'g T {
    given
        .next()
        .expect("the engine gave fewer values than the description has")
}

pub enum Problem {
    None,
    Backwards,
    FromZero,
    StartOutside,
    NotWhole,
    NoRange,
}

/// What's wrong with a setting's range.
pub const fn problem(unit: Unit, range: &std::ops::Range<f32>, start: f32) -> Problem {
    const fn is_whole(x: f32) -> bool {
        x as i32 as f32 == x
    }
    if matches!(unit, Unit::Switch | Unit::Sample | Unit::Text) {
        Problem::NoRange
    } else if range.start >= range.end {
        Problem::Backwards
    } else if range.start <= 0.0 && matches!(unit.moves(), Moves::BySemitones | Moves::ByTimes) {
        Problem::FromZero
    } else if start < range.start || start > range.end {
        Problem::StartOutside
    } else if unit.whole() && !(is_whole(range.start) && is_whole(range.end) && is_whole(start)) {
        Problem::NotWhole
    } else {
        Problem::None
    }
}

pub const fn good_id(id: &str) -> bool {
    let id = id.as_bytes();
    let mut i = 0;
    while i < id.len() {
        if !(id[i].is_ascii_lowercase() || i > 0 && (id[i].is_ascii_digit() || id[i] == b'_')) {
            return false;
        }
        i += 1;
    }
    !id.is_empty()
}

/// Whether a setting's shown name is written well, and isn't just its id in words.
pub const fn good_shown(id: &str, shown: &str) -> bool {
    let (id, shown) = (id.as_bytes(), shown.as_bytes());
    if shown.is_empty() || !shown[0].is_ascii_uppercase() || shown[shown.len() - 1] == b' ' {
        return false;
    }
    if id.len() != shown.len() {
        return true;
    }
    let mut i = 0;
    while i < id.len() {
        let same = id[i].eq_ignore_ascii_case(&shown[i]) || id[i] == b'_' && shown[i] == b' ';
        if !same {
            return true;
        }
        i += 1;
    }
    false
}

/// Gives the names of a choice back, if each can be told from the others and written without quotes.
pub const fn good_names(names: &'static [&'static str]) -> &'static [&'static str] {
    let mut i = 0;
    while i < names.len() {
        let name = names[i].as_bytes();
        if name.is_empty() {
            panic!("a choice's name can't be empty. Write it as `LetGo = \"Let go\"`");
        }
        if name[0].is_ascii_whitespace() || name[name.len() - 1].is_ascii_whitespace() {
            panic!("a choice's name can't start or end with a space");
        }
        let mut before = 0;
        while before < i {
            if name.eq_ignore_ascii_case(names[before].as_bytes()) {
                panic!("two choices have the same name, or one that differs only by capitals");
            }
            before += 1;
        }
        i += 1;
    }
    names
}
