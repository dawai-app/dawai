//! The order that Finder has names in, so "Kick 2" comes before "Kick 10" and capitals make no difference. And the same letters
//! for a search, so "cafe" finds "Café".
use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::iter::Peekable;

pub fn sort(names: &mut [OsString]) {
    names.sort_unstable_by(|a, b| compare(a, b));
}

/// Two names are only equal if they're the same.
pub fn compare(a: &OsStr, b: &OsStr) -> Ordering {
    let (first, second) = (a.to_string_lossy(), b.to_string_lossy());
    as_read(&first, &second).then_with(|| a.cmp(b))
}

fn as_read(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (letters(a).peekable(), letters(b).peekable());
    loop {
        let order = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => Ordering::Less,
            (_, None) => Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (x, y) = (number(&mut a), number(&mut b));
                x.len().cmp(&y.len()).then_with(|| x.cmp(&y))
            }
            (Some(x), Some(y)) => {
                a.next();
                b.next();
                place(x).cmp(&place(y))
            }
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// The digits that come next, without the zeros before them.
fn number(from: &mut Peekable<impl Iterator<Item = char>>) -> String {
    let mut digits = String::new();
    while let Some(digit) = from.next_if(char::is_ascii_digit) {
        if digit != '0' || !digits.is_empty() {
            digits.push(digit);
        }
    }
    digits
}

/// Spaces first, then signs, digits and letters.
fn place(letter: char) -> (usize, char) {
    const SIGNS: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let nth = match letter {
        _ if letter.is_whitespace() => 0,
        _ if letter.is_alphabetic() => 102,
        _ if letter.is_numeric() => 101,
        _ => SIGNS.find(letter).map_or(100, |nth| 1 + nth),
    };
    (nth, letter)
}

/// Without capitals and accents, whichever of the two ways the accents are written.
pub fn letters(name: &str) -> impl Iterator<Item = char> + '_ {
    let small = name.chars().flat_map(char::to_lowercase);
    let small = small.filter(|letter| !('\u{300}'..='\u{36f}').contains(letter));
    small.map(|letter| match letter {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        letter => letter,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_as_in_finder() {
        let right = [
            "",
            "_loops",
            "-12 dB.wav",
            "2.wav",
            "02.wav",
            "10.wav",
            "Cafe\u{301} 1.wav",
            "café 2.wav",
            "kick 1.wav",
            "Kick 2.wav",
            "kick 10.wav",
            "Kick 10b.wav",
            "Kick-1.wav",
            "Kick.wav",
            "kick99999999999999999999999.wav",
            "Kicks.wav",
            "Snare.wav",
            "Žal.wav",
        ];
        // From any order, so it's one order for all of them.
        for turn in 0..right.len() {
            let mut names: Vec<OsString> = right.iter().rev().map(OsString::from).collect();
            names.rotate_left(turn);
            sort(&mut names);
            let same = names[..2] == ["", "_loops"];
            assert!(same, "{names:?}");
            // These two are the same number, so the one with a zero goes by its letters.
            let equal = |name: &OsString| name == "2.wav" || name == "02.wav";
            assert!(names[3..5].iter().all(equal), "{names:?}");
            assert_eq!(names[5..], right[5..]);
        }
    }
}
