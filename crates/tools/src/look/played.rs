//! Which bars were played with the sound on since the agent's last change, so that it doesn't ask how something sounds that nobody
//! can have heard.
use super::Room;
use song::Who;
use stage::{PlayedSince, Since};

/// The most stretches of bars it names.
const MOST: usize = 4;

/// Nothing if the agent has no change that landed and isn't undone, or if the player couldn't take it: then `look` begins with that.
pub(super) fn since_your_last(room: &Room, me: &Who) -> Option<String> {
    let number = room.stage.last_landed_by(me)?;
    if room.unheard.contains(&number) {
        return None;
    }
    let played = room.stage.played_since(number, room.heard_up_to)?;
    Some(says(number, &played))
}

fn says(number: u64, played: &PlayedSince) -> String {
    let since = match played.since {
        Since::Landed => format!("Since your last change, #{number}"),
        Since::TooLongAgo => {
            "As far back as dawai remembers, ten minutes of playing at most".into()
        }
        Since::Opened => "Since this song was opened".into(),
    };
    match &played.bars[..] {
        [] => format!("{since}, no whole bar has been played with the sound on."),
        [bar] => format!("{since}, this bar was played with the sound on: {bar}."),
        bars => format!(
            "{since}, these bars were played with the sound on: {}.",
            in_stretches(bars)
        ),
    }
}

/// `1-4, 9, 17-24`: in the order of the song. The bar that was played last comes last in `bars`. If there are too many
/// stretches, those that were played longest ago are left out.
fn in_stretches(bars: &[i64]) -> String {
    let mut all: Vec<(i64, usize)> = bars.iter().copied().zip(0..).collect();
    all.sort_unstable();
    // From, to, and when the last of it was played.
    let mut stretches: Vec<(i64, i64, usize)> = vec![];
    for (bar, when) in all {
        match stretches.last_mut() {
            Some((_, to, last)) if *to + 1 == bar => (*to, *last) = (bar, when.max(*last)),
            _ => stretches.push((bar, bar, when)),
        }
    }
    let are_more = stretches.len() > MOST;
    stretches.sort_unstable_by_key(|(_, _, last)| std::cmp::Reverse(*last));
    stretches.truncate(MOST);
    stretches.sort_unstable();
    let each = stretches.iter().map(|(from, to, _)| match from == to {
        true => from.to_string(),
        false => format!("{from}-{to}"),
    });
    let each: Vec<String> = each.collect();
    each.join(", ") + if are_more { " and others" } else { "" }
}

#[cfg(test)]
mod tests {
    use super::{PlayedSince, Since, in_stretches, says};

    #[test]
    fn it_says_since_when_and_whether_its_one_bar() {
        let line = |since, bars: &[i64]| {
            let bars = bars.to_vec();
            says(41, &PlayedSince { since, bars })
        };
        assert_eq!(
            line(Since::TooLongAgo, &[45]),
            "As far back as dawai remembers, ten minutes of playing at most, this bar was played with the sound on: 45."
        );
        assert_eq!(
            line(Since::Opened, &[1, 2]),
            "Since this song was opened, these bars were played with the sound on: 1-2."
        );
        assert_eq!(
            line(Since::Landed, &[]),
            "Since your last change, #41, no whole bar has been played with the sound on."
        );
    }

    #[test]
    fn bars_are_named_as_stretches_and_the_oldest_are_left_out() {
        let says = |bars: &[i64]| in_stretches(bars);
        assert_eq!(says(&[17, 18, 19, 1, 2, 9]), "1-2, 9, 17-19");
        // It went round bars 3 and 4, so 3 was played after 4.
        assert_eq!(says(&[1, 2, 4, 3]), "1-4");
        assert_eq!(says(&[5, 1, 9, 7, 3]), "1, 3, 7, 9 and others");
        // A long one counts by when the last of it was played.
        assert_eq!(says(&[1, 5, 7, 9, 11, 2]), "1-2, 7, 9, 11 and others");
    }
}
