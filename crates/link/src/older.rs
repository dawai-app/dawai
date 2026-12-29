//! Lines for History from before those that a window is sent with the whole song: a page at a time, everyone's or one person's.
use crate::messages::{GoneTracks, MOST_BYTES, MOST_LINES, group, line, whose};
use serde_json::{Map, Value as Json, json};
use song::{Change, Id, Song, Who};
use std::collections::{HashMap, HashSet};

/// What a window asks for.
#[derive(Debug, PartialEq)]
pub struct Older {
    /// Only lines from before this change. Without it, the newest there are.
    before: Option<u64>,
    who: Option<String>,
}

/// How a change is by now, if anything was undone about it: the newest change that did so.
#[derive(Clone, Copy)]
struct Since {
    by: u64,
    is_undone: bool,
}

impl Older {
    pub fn read(ask: &Map<String, Json>) -> Result<Older, &'static str> {
        let before = ask.get("before").map(|before| before.as_u64());
        let who = ask.get("who").map(|who| who.as_str());
        match (before, who) {
            (Some(None), _) => Err("`before` is the number of a change"),
            (_, Some(None)) => Err("`who` is somebody's id"),
            (before, who) => Ok(Older {
                before: before.flatten(),
                who: who.flatten().map(String::from),
            }),
        }
    }

    /// Those lines, oldest first, and whether there are more. It passes every change from the newest on, since what's newer than
    /// the page says how its lines are now, which group has its line further up, and what a track that's gone was called.
    /// `beside`: all the lines that are no change to the song, as windows are told them.
    pub fn page(
        &self,
        song: &Song,
        beside: &Json,
        you: &Who,
        tracks_of: impl Fn(&Change) -> Vec<Id>,
    ) -> Json {
        let is_theirs = |id: &str| self.who.as_ref().is_none_or(|who| who == id);
        let is_before = |number| self.before.is_none_or(|before| number < before);
        let (mut all, mut bytes, mut oldest) = (vec![], 0, None);
        let mut names = GoneTracks::of(song);
        let mut newer = HashSet::new();
        let mut since: HashMap<u64, Since> = HashMap::new();
        let mut has_more = false;
        for change in song.since(0).rev() {
            names.passes(change);
            let now = since.get(&change.number).copied();
            // An undo that was undone is a redo of what it undid, and so on.
            let does = Since {
                by: now.map_or(change.number, |now| now.by),
                is_undone: !now.is_some_and(|now| now.is_undone),
            };
            for undone in &change.undoes {
                let is_newer = since.get(undone).is_none_or(|known| known.by < does.by);
                if is_newer {
                    since.insert(*undone, does);
                }
            }
            let is_first = group(change).is_none_or(|first| newer.insert(first));
            // An undo is a mark on what it undid, and only a line of its own if that's too old to be known.
            let is_mark = change.undoes.iter().any(|n| song.change(*n).is_some());
            let who = whose(change, you);
            if !is_first || is_mark || !is_before(change.number) || !is_theirs(who.id()) {
                continue;
            }
            if all.len() == MOST_LINES {
                has_more = true;
                break;
            }
            let tracks = tracks_of(change);
            let mut said = line(change, &change.undoes, song, you, &tracks);
            match now {
                Some(Since { by, is_undone }) if is_undone => {
                    let who = song.change(by).map_or(who, |undo| whose(undo, you));
                    said["undone"] = json!({ "by": by, "who": who.id() });
                }
                Some(Since { by, .. }) => said["redone"] = by.into(),
                None => {}
            }
            let (new, long) = names.new_in(&tracks);
            bytes += said.to_string().len() + 1 + long;
            // One that's too long by itself comes alone, or a window could never get past it.
            if bytes > MOST_BYTES && !all.is_empty() {
                has_more = true;
                break;
            }
            oldest = Some(change.number);
            names.named.extend(new);
            all.push(said);
        }
        all.reverse();
        let beside = beside.as_array().into_iter().flatten().filter(|line| {
            let after = line["after"].as_u64().unwrap_or(0);
            let has_place = !has_more || oldest.is_some_and(|oldest| after >= oldest);
            has_place && is_before(after) && line["by"].as_str().is_some_and(is_theirs)
        });
        let beside: Json = beside.cloned().collect();
        let mut page = json!({ "happened": all, "gone": names.named, "beside": beside });
        if has_more {
            page["more"] = true.into();
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Answer;
    use song::{By, Kind, Nodes, Step};
    use std::sync::Arc;

    fn example(name: &str) -> Json {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    struct Try(Song);

    impl Try {
        fn new() -> Try {
            Try(Song::new(Arc::new(Nodes::default())))
        }

        fn by(who: &str) -> By {
            By::new(&Who::new(who), 1_798_000_000_000, 1)
        }

        /// So many changes, each a line.
        fn edits(&mut self, who: &str, how_many: usize) -> u64 {
            let mut last = 0;
            for _ in 0..how_many {
                let next = self.0.since(0).next_back().map_or(1, |c| c.number + 1);
                let named = Step::set(Id::SONG, "name", format!("Song {next}"));
                last = self.0.edit(vec![named], Try::by(who)).unwrap().unwrap();
            }
            last
        }

        fn drags(&mut self, bpm: f64) -> u64 {
            let step = Step::set(Id::new(Kind::Tempo, 1), "bpm", bpm);
            let went = self.0.edit_group("drag", vec![step], Try::by("p1"));
            went.unwrap().unwrap()
        }

        fn undoes(&mut self, number: u64, who: &str) -> u64 {
            self.0.undo(number, Try::by(who)).unwrap()
        }

        fn page(&self, before: Option<u64>, who: Option<&str>) -> Json {
            let who = who.map(String::from);
            let you = Who::new("p1");
            Older { before, who }.page(&self.0, &json!([]), &you, |_| vec![])
        }
    }

    fn numbers(page: &Json) -> Vec<u64> {
        let all = page["happened"].as_array().unwrap().iter();
        all.map(|one| one["change"]["edit"].as_u64().unwrap())
            .collect()
    }

    fn of(page: &Json, number: u64) -> &Json {
        let mut all = page["happened"].as_array().unwrap().iter();
        all.find(|one| one["change"]["edit"] == number).unwrap()
    }

    #[test]
    fn a_page_goes_on_where_the_one_before_ended() {
        let mut song = Try::new();
        song.edits("p1", 450);
        let newest = song.page(None, None);
        assert_eq!(numbers(&newest), Vec::from_iter(251..=450));
        let next = song.page(Some(251), None);
        assert_eq!(numbers(&next), Vec::from_iter(51..=250));
        assert_eq!(next["more"], true);
        let last = song.page(Some(51), None);
        assert_eq!(numbers(&last), Vec::from_iter(1..=50));
        assert_eq!(last.get("more"), None);
        // With exactly as many as fit there's nothing more.
        assert_eq!(song.page(Some(201), None).get("more"), None);
        assert!(numbers(&song.page(Some(1), None)).is_empty());
    }

    /// It's in the page that its newest change is in, and in no other.
    #[test]
    fn a_group_across_the_end_of_a_page_is_one_line() {
        let mut song = Try::new();
        song.edits("p1", 10);
        let first = song.drags(130.0); // 11
        song.edits("a2", 5);
        let newest = song.drags(140.0); // 17
        song.edits("p1", 5);
        assert_eq!((first, newest), (11, 17));
        let page = song.page(Some(18), None);
        assert_eq!(numbers(&page)[9..], [10, 12, 13, 14, 15, 16, 17]);
        assert_eq!(of(&page, 17)["change"]["group"]["first"], 11);
        assert_eq!(
            numbers(&song.page(Some(17), None))[9..],
            [10, 12, 13, 14, 15, 16]
        );
        assert_eq!(numbers(&song.page(Some(12), None)), Vec::from_iter(1..=10));
    }

    /// Whatever happened to a line after the page says how it is now, and by which change.
    #[test]
    fn a_line_that_was_undone_later_says_so() {
        let mut song = Try::new();
        song.edits("a2", 9);
        let last = song.drags(130.0); // 10
        let undo = song.undoes(last, "p1"); // 11
        let page = |song: &Try| of(&song.page(Some(11), None), 10).clone();
        assert_eq!(page(&song)["undone"], json!({"by": undo, "who": "p1"}));
        let redo = song.undoes(undo, "p1");
        assert_eq!(page(&song).get("undone"), None);
        assert_eq!(page(&song)["redone"], redo);
        // Undone once more, by somebody else and through the redo.
        let again = song.undoes(redo, "a2");
        assert_eq!(page(&song)["undone"], json!({"by": again, "who": "a2"}));
        assert_eq!(page(&song).get("redone"), None);
        // None of those three is a line, on any page.
        assert_eq!(numbers(&song.page(None, None)), Vec::from_iter(1..=10));
        // The others are as they were.
        let one = of(&song.page(None, None), 9).clone();
        assert_eq!((one.get("undone"), one.get("redone")), (None, None));
    }

    #[test]
    fn one_persons_lines_are_picked_out_however_far_back() {
        let mut song = Try::new();
        song.edits("a2", 3);
        song.edits("p1", 300);
        song.edits("a2", 2);
        let theirs = song.page(None, Some("a2"));
        assert_eq!(numbers(&theirs), [1, 2, 3, 304, 305]);
        assert_eq!(theirs.get("more"), None);
        assert_eq!(numbers(&song.page(Some(304), Some("a2"))), [1, 2, 3]);
        let yours = song.page(None, Some("p1"));
        assert_eq!(numbers(&yours), Vec::from_iter(104..=303));
        assert_eq!(yours["more"], true);
        let nobody = song.page(None, Some("a3"));
        assert_eq!(nobody, json!({"happened": [], "gone": {}, "beside": []}));
    }

    #[test]
    fn a_line_that_is_no_change_comes_with_those_around_it() {
        let mut song = Try::new();
        song.edits("p1", 300);
        let all = [
            (1, "a2", 40),
            (2, "a3", 150),
            (3, "a2", 150),
            (4, "a2", 250),
        ];
        let all = all.map(|(id, by, after)| json!({"id": id, "by": by, "after": after}));
        let page = |before, who: Option<&str>| {
            let who = who.map(String::from);
            let you = Who::new("p1");
            let page = Older { before, who }.page(&song.0, &json!(all), &you, |_| vec![]);
            let ids = page["beside"].as_array().unwrap().iter();
            ids.map(|one| one["id"].as_u64().unwrap())
                .collect::<Vec<_>>()
        };
        // Changes 50 to 249, and then the rest.
        assert_eq!(page(Some(250), None), [2, 3]);
        assert_eq!(page(Some(50), None), [1]);
        assert_eq!(page(None, Some("a2")), [1, 3, 4]);
    }

    /// One change can be longer than a page may be.
    #[test]
    fn a_page_is_never_empty_while_there_is_more() {
        let mut song = Try::new();
        song.edits("p1", 2);
        let mut before = None;
        let mut seen = vec![];
        // As if each took more than there's room for: the names of what's about them do.
        loop {
            let you = Who::new("p1");
            let many = |_: &Change| vec![Id::new(Kind::Track, 1); MOST_BYTES / 5 + 1];
            let page = Older { before, who: None }.page(&song.0, &json!([]), &you, many);
            seen.extend(numbers(&page));
            before = seen.last().copied();
            if page.get("more").is_none() {
                break;
            }
        }
        assert_eq!(seen, [2, 1]);
    }

    #[test]
    fn what_is_asked_and_answered_is_as_in_the_examples() {
        let read = |ask: &Json| Older::read(ask.as_object().unwrap());
        let asked = Older {
            before: Some(412),
            who: Some("a2".into()),
        };
        assert_eq!(read(&example("window-older")), Ok(asked));
        let newest = Older {
            before: None,
            who: None,
        };
        assert_eq!(read(&json!({"is": "older", "ask": 7})), Ok(newest));
        assert!(read(&json!({"before": "412"})).is_err());
        assert!(read(&json!({"who": 2})).is_err());

        let mut song = Try::new();
        song.edits("a2", 201);
        song.drags(130.0);
        let undone = song.drags(140.0);
        song.undoes(undone, "p1");
        let redone = song.edits("a2", 1);
        let undo = song.undoes(redone, "p1");
        song.undoes(undo, "p1");
        let beside = example("dawai-answer-older")["older"]["beside"].clone();
        let mut line = beside[0].clone();
        line["after"] = undone.into();
        let all = Older {
            before: None,
            who: None,
        };
        let page = all.page(&song.0, &json!([line]), &Who::new("p1"), |_| vec![]);
        let fields = |one: &Json| -> Vec<String> {
            let mut all: Vec<_> = one.as_object().unwrap().keys().cloned().collect();
            all.sort();
            all
        };
        let answer = Answer::older(7, page.clone()).by_itself;
        let example = example("dawai-answer-older");
        assert_eq!(fields(&answer), fields(&example));
        assert_eq!(fields(&page), fields(&example["older"]));
        let [undone, redone] = [undone, redone].map(|number| of(&page, number));
        let lines = example["older"]["happened"].as_array().unwrap();
        assert_eq!(fields(undone), fields(&lines[0]));
        assert_eq!(fields(&undone["change"]), fields(&lines[0]["change"]));
        assert_eq!(fields(redone), fields(&lines[1]));
    }
}
