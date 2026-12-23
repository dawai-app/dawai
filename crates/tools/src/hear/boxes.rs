//! Which notes a track's Notes boxes play, for a note that's outside all of them.
use super::silence::is_moved;
use crate::about::{info, inside};
use crate::names::Names;
use song::{Id, Kind, NoteNames};

/// How many are named. A drum kit can have a box for each drum.
const MOST: usize = 3;

pub struct Boxes {
    /// Each one's name, and the lowest and the highest note it plays.
    all: Vec<(String, (i64, i64))>,
    /// How the song's key spells a note.
    spelled: NoteNames,
}

impl Boxes {
    /// Those that are on the track itself. Nothing if there are none, or if something moves which notes one plays.
    pub fn of(names: &Names, track: Id) -> Option<Boxes> {
        let records = names.records;
        let is_box = |id: &Id| info(records, *id).is_some_and(|info| info.holds_nodes);
        let mut all = vec![];
        for id in inside(records, track, Kind::Node).filter(is_box) {
            if ["lowest", "highest"]
                .iter()
                .any(|setting| is_moved(records, id, setting))
            {
                return None;
            }
            let [lowest, highest] = ["set.lowest", "set.highest"].map(|field| {
                let value = records.value(id, field)?;
                value.whole()
            });
            let range = (lowest?, highest?);
            // One that's the wrong way round plays nothing, and these words would hide that.
            if range.0 > range.1 {
                return None;
            }
            all.push((names.name(id), range));
        }
        let spelled = names.notes;
        (!all.is_empty()).then_some(Boxes { all, spelled })
    }

    /// `silent. Kick/Kick drum only plays C2, not E5`, if none of them plays any of these notes.
    pub fn none_plays(&self, pitches: &[i64]) -> Option<String> {
        let (low, high) = (*pitches.iter().min()?, *pitches.iter().max()?);
        let plays = |pitch: &i64| {
            let mut all = self.all.iter();
            all.any(|(_, (low, high))| (low..=high).contains(&pitch))
        };
        if pitches.iter().any(plays) {
            return None;
        }
        let notes = |low: i64, high: i64| match low == high {
            true => self.spelled.write(low),
            false => format!(
                "{} to {}",
                self.spelled.write(low),
                self.spelled.write(high)
            ),
        };
        let asked = notes(low, high);
        if let [(name, (low, high))] = &self.all[..] {
            let plays = notes(*low, *high);
            return Some(format!("silent. {name} only plays {plays}, not {asked}"));
        }
        let each = self.all.iter().take(MOST);
        let mut each: Vec<String> = each
            .map(|(name, (low, high))| format!("{name} plays {}", notes(*low, *high)))
            .collect();
        if self.all.len() > MOST {
            each.push(format!("{} more", self.all.len() - MOST));
        }
        let last = each.pop()?;
        let comma = if each.len() > 1 { "," } else { "" };
        let each = each.join(", ");
        Some(format!(
            "silent. None of its Notes boxes plays {asked}: {each}{comma} and {last}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::{Made, Small, small};

    fn says(made: &Made, track: Id, pitches: &[i64]) -> Option<String> {
        let names = Names::new(made.song().records());
        Boxes::of(&names, track)?.none_plays(pitches)
    }

    /// Puts another box on it, that plays these.
    fn plays(made: &mut Made, track: Id, name: &str, (low, high): (i64, i64)) -> Id {
        let id = made.node(track, "notes", name);
        made.set(id, "set.lowest", low, "Robin");
        made.set(id, "set.highest", high, "Robin");
        id
    }

    #[test]
    fn one_box_says_what_it_plays() {
        let Small { mut made, .. } = small();
        let kick = made.track("Kick", 5.0);
        assert_eq!(says(&made, kick, &[76]), None, "it has no box");
        let drum = plays(&mut made, kick, "Kick drum", (36, 36));
        let one = "silent. Kick/Kick drum only plays C2, not E5";
        assert_eq!(says(&made, kick, &[76, 76]).unwrap(), one);
        assert_eq!(says(&made, kick, &[36]), None);
        assert_eq!(says(&made, kick, &[]), None);
        made.set(drum, "set.lowest", 24, "Robin");
        made.set(drum, "set.highest", 47, "Robin");
        let some = "silent. Kick/Kick drum only plays C1 to B2, not C4 to G5";
        assert_eq!(says(&made, kick, &[79, 60, 64]).unwrap(), some);
        // One of them is played, so that's not why.
        assert_eq!(says(&made, kick, &[79, 40]), None);
        made.set(drum, "set.lowest", 48, "Robin");
        assert_eq!(says(&made, kick, &[76]), None, "it's the wrong way round");
    }

    #[test]
    fn of_several_three_are_named_and_all_have_to_be_silent() {
        let Small { mut made, .. } = small();
        let drums = made.track("Kit", 5.0);
        plays(&mut made, drums, "Hat", (42, 42));
        let clap = plays(&mut made, drums, "Clap", (38, 38));
        let start = "silent. None of its Notes boxes plays E5: Kit/Hat plays F#2";
        let two = format!("{start} and Kit/Clap plays D2");
        assert_eq!(says(&made, drums, &[76]).unwrap(), two);
        // The second does play it.
        assert_eq!(says(&made, drums, &[38]), None);
        // What's inside a box isn't one of the track's.
        plays(&mut made, clap, "Hand", (76, 76));
        assert_eq!(says(&made, drums, &[76]).unwrap(), two);
        plays(&mut made, drums, "Kick", (36, 36));
        let three = format!("{start}, Kit/Clap plays D2, and Kit/Kick plays C2");
        assert_eq!(says(&made, drums, &[76]).unwrap(), three);
        plays(&mut made, drums, "Tom", (41, 45));
        plays(&mut made, drums, "Ride", (51, 51));
        let more = format!("{start}, Kit/Clap plays D2, Kit/Kick plays C2, and 2 more");
        assert_eq!(says(&made, drums, &[76]).unwrap(), more);
    }
}
