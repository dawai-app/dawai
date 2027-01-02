//! The line about the song's versions: which there are, and which one it's on.
use super::page::quoted;
use song::saving::{CantUse, Versions};

/// The most it names.
const MOST: usize = 10;

struct One<'a> {
    number: u64,
    name: Option<&'a str>,
    cant: Option<CantUse>,
}

/// Nothing while there are none.
pub(super) fn of(versions: &Versions) -> Option<String> {
    let all = versions.all.iter().map(|one| One {
        number: one.number,
        name: one.about.as_ref().and_then(|about| about.name.as_deref()),
        cant: one.cant,
    });
    let on = versions.on.map(|on| (on.version, on.changed));
    line(&all.collect::<Vec<_>>(), on)
}

/// `all`: newest first. `on`: the one it's on, and whether it has changed since.
fn line(all: &[One], on: Option<(u64, bool)>) -> Option<String> {
    if all.is_empty() {
        return None;
    }
    let named = all.iter().take(MOST).map(|one| {
        let mut said = one.number.to_string();
        if let Some(name) = one.name {
            said += &format!(" {}", quoted(name));
        }
        said += match one.cant {
            Some(CantUse::Damaged) => " (damaged)",
            Some(CantUse::Newer) => " (from a newer dawai)",
            None => "",
        };
        said
    });
    let mut said = format!("Versions: {}", named.collect::<Vec<_>>().join(", "));
    if all.len() > MOST {
        said += &format!(", and {} older", all.len() - MOST);
    }
    said += ".";
    if let Some((version, changed)) = on {
        let since = match changed {
            true => "changed since",
            false => "unchanged",
        };
        said += &format!(" The song is on {version}, {since}.");
    }
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(number: u64, name: Option<&str>, cant: Option<CantUse>) -> One<'_> {
        One { number, name, cant }
    }

    #[test]
    fn it_names_the_newest_and_says_which_the_song_is_on() {
        assert_eq!(line(&[], None), None);
        let all = [
            one(3, Some("Before the drop"), None),
            one(2, None, Some(CantUse::Damaged)),
            one(1, None, Some(CantUse::Newer)),
        ];
        assert_eq!(
            line(&all, Some((3, true))).unwrap(),
            "Versions: 3 \"Before the drop\", 2 (damaged), 1 (from a newer dawai). The song is on 3, changed since."
        );
        let many: Vec<One> = (1..=14).rev().map(|n| one(n, None, None)).collect();
        assert_eq!(
            line(&many, Some((2, false))).unwrap(),
            "Versions: 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, and 4 older. The song is on 2, unchanged."
        );
    }
}
