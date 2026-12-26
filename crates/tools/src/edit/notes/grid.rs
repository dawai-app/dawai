//! One line of a grid: a row or a pitch, and then its bars, each between two `|`: `C2 |x...x...x...x...|x.......x.......|`.
use super::Written;
use crate::Refusal;
use crate::places::{Bars, Note, Rows};
use std::collections::HashSet;
use time::Ticks;

const HOW: &str = "Write one line a row, such as C2 |x...x...x...x...|";

/// A note's line has one `|`, right after the number of its bar.
pub fn is_one(line: &str) -> bool {
    line.split_once('|').is_some_and(|(before, _)| {
        before.is_empty() || !before.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Its hits, each one step long. `taken` has the pitches that have had a line.
pub fn read(
    line: &str,
    bars: &Bars,
    rows: &Rows,
    first: i64,
    taken: &mut HashSet<i64>,
) -> Result<Vec<Written>, Refusal> {
    let line = line.replace('\u{a0}', " ");
    let start: String = line.chars().take(40).collect();
    let refused = |wrong: &str| Refusal::new(format!("\"{start}\": {wrong}"), HOW);
    let Some((name, rest)) = line.split_once('|') else {
        return Err(refused("this isn't a line of a grid"));
    };
    let name = name.trim();
    if name.is_empty() {
        return Err(refused("this doesn't say which row or pitch"));
    }
    let Some(rest) = rest.strip_suffix('|') else {
        return Err(refused("a grid line ends with |"));
    };
    let pitch = rows.read(name).map_err(|wrong| refused(&wrong))?;
    if !taken.insert(pitch) {
        let wrong = format!("{name} has two lines. Put its bars one after another");
        return Err(refused(&wrong));
    }
    let further = || refused("this goes further than a song can");
    let mut all = vec![];
    for (number, steps) in (first..).zip(rest.split('|')) {
        let steps: Vec<char> = steps.trim().chars().collect();
        if steps.is_empty() {
            return Err(refused("there's a bar with no steps"));
        }
        let from = bars.start_of(number).ok_or_else(further)?.0;
        let next = number.checked_add(1).and_then(|next| bars.start_of(next));
        let to = next.ok_or_else(further)?.0;
        if to > song::LONGEST {
            return Err(further());
        }
        let (long, count) = (to - from, steps.len() as i64);
        if count > long {
            return Err(refused("that bar has more steps than can be told apart"));
        }
        // To the nearest tick, so the steps of a bar leave no gap and don't overlap.
        let step = |n: i64| Ticks(from + (n * long + count / 2) / count);
        for (n, hit) in (0..).zip(&steps) {
            let velocity = match hit {
                'x' => 96,
                'X' => 120,
                'o' => 60,
                '.' => continue,
                other => {
                    let wrong = refused(&format!("\"{other}\" isn't a step"));
                    let fix = format!("Those are x, X, o and . {HOW}");
                    return Err(Refusal { fix, ..wrong });
                }
            };
            let note = Note {
                at: step(n),
                pitch,
                length: Ticks(step(n + 1).0 - step(n).0),
                velocity,
            };
            all.push(Written {
                at: note.at,
                pitch,
                note: Some(note),
                line: format!("{} {name}", bars.place(note.at)),
            });
        }
    }
    Ok(all)
}
