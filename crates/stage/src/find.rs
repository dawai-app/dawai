//! The one search, for agents and the window: everything there is to find, in any words. So far that's the nodes, and the
//! song's samples. It names none of them, so a new node turns up by itself.
//!
//! **For another source to join,** such as note tools: a line in [`Is`] and its words there, and its items in [`Things::of`].
//! The matching never asks what an item is. `tools` then has a heading for it, and tools.json its word for `kind`.
use song::{Id, Kind, Records};
use translator::{About, Added, Sort, about_nodes};

/// Something that can be found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub is: Is,
    pub id: String,
    pub name: String,
    /// What it does, in a sentence. A sample has none.
    pub about: String,
    /// What it is in the song, if it's in there.
    pub record: Option<Id>,
    /// Nobody can add one, so it only turns up by its exact name.
    pub is_hidden: bool,
    /// Its id and its name, for whoever knows those exactly.
    exact: [Exact; 2],
    /// Its words, the places that count most first: names, what it is, what it does, and the rest.
    places: [Vec<String>; 4],
}

/// What an item is, for asking for only those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Node(Sort),
    Sample,
}

/// As it's written, and with only its words.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Exact {
    written: String,
    words: String,
}

/// Everything there is to find.
#[derive(Clone, Debug, Default)]
pub struct Things {
    pub all: Vec<Item>,
}

/// What one search gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found<'a> {
    /// These have exactly the name or the id that was asked for.
    pub is_exact: bool,
    /// All that fit, the best first.
    pub items: Vec<&'a Item>,
}

/// Words that say nothing of what's looked for.
const SMALL: [&str; 16] = [
    "a",
    "an",
    "the",
    "for",
    "to",
    "of",
    "in",
    "on",
    "and",
    "or",
    "with",
    "how",
    "do",
    "i",
    "my",
    "something",
];

/// Two words can fit without being equal if the shorter has this many letters.
const FITS_FROM: usize = 3;

impl Things {
    /// The nodes by id, then the song's samples in the order they came.
    pub fn of(song: &Records) -> Things {
        let nodes = about_nodes().into_iter().map(|node| Item::node(&node));
        let samples = song.of(Kind::Sample).map(|(id, _)| {
            let name = song.name(id).unwrap_or_default();
            let item = Item::new(Is::Sample, &id.to_string(), name, "", "");
            Item {
                record: Some(id),
                ..item
            }
        });
        Things {
            all: nodes.chain(samples).collect(),
        }
    }

    /// By its exact name or id, and only if nothing has that, by words.
    pub fn search(&self, asked: &str) -> Found<'_> {
        let exact = Exact::new(asked);
        let named = |is: &dyn Fn(&Exact) -> bool| -> Vec<&Item> {
            let all = self.all.iter();
            all.filter(|item| item.exact.iter().any(is)).collect()
        };
        let mut items = named(&|own| own.written == exact.written);
        if items.is_empty() && !exact.words.is_empty() {
            items = named(&|own| own.words == exact.words);
        }
        if !items.is_empty() {
            return Found {
                is_exact: true,
                items,
            };
        }
        let mut words = words(asked);
        words.sort();
        words.dedup();
        let all = self.all.iter().filter(|item| !item.is_hidden);
        let fits = all.map(|item| (item.fits(&words), item));
        let mut fits: Vec<_> = fits.filter(|(places, _)| !places.is_empty()).collect();
        fits.sort_by(|(a, one), (b, other)| {
            let most = b.len().cmp(&a.len());
            // Records first, because a10 comes after a9.
            most.then_with(|| a.cmp(b))
                .then_with(|| one.exact[1].written.cmp(&other.exact[1].written))
                .then_with(|| one.record.cmp(&other.record))
                .then_with(|| one.id.cmp(&other.id))
        });
        Found {
            is_exact: false,
            items: fits.into_iter().map(|(_, item)| item).collect(),
        }
    }
}

impl Item {
    /// `more` is anything else it can be found by.
    fn new(is: Is, id: &str, name: &str, about: &str, more: &str) -> Item {
        Item {
            is,
            id: id.into(),
            name: name.into(),
            about: about.into(),
            record: None,
            is_hidden: false,
            exact: [Exact::new(id), Exact::new(name)],
            places: [
                words(&format!("{id} {name}")),
                words(is.words()),
                words(about),
                words(more),
            ],
        }
    }

    fn node(node: &About) -> Item {
        let list = node.list.iter();
        let lists = list.clone().map(|list| (list.id, list.help));
        let settings = node.settings.iter().chain(list.flat_map(|list| &list.each));
        let settings = settings.map(|setting| (setting.id, setting.help));
        let more: Vec<String> = settings
            .chain(lists)
            .map(|(id, help)| format!("{id} {help}"))
            .collect();
        let is = Is::Node(node.sort);
        Item {
            is_hidden: node.added != Added::ByAnyone,
            ..Item::new(is, node.id, node.name, node.about, &more.join(" "))
        }
    }

    /// The first place each word fits in, in order. A word that fits nowhere gives nothing.
    fn fits(&self, words: &[String]) -> Vec<usize> {
        let place = |word: &String| {
            let mut places = self.places.iter();
            places.position(|own| own.iter().any(|own| fit(own, word)))
        };
        let mut places: Vec<usize> = words.iter().filter_map(place).collect();
        places.sort();
        places
    }
}

impl Is {
    /// What it's called when only these are asked for.
    pub fn kind(self) -> &'static str {
        match self {
            Is::Node(_) => "node",
            Is::Sample => "sample",
        }
    }

    /// The words it's found by.
    fn words(self) -> &'static str {
        match self {
            Is::Node(Sort::Source) => "node source",
            Is::Node(Sort::Effect) => "node effect",
            Is::Node(Sort::Control) => "node control",
            Is::Sample => "sample",
        }
    }
}

impl Found<'_> {
    /// Every node there is, by id, with all it says about itself.
    pub fn every_node() -> Vec<About> {
        about_nodes()
    }
}

impl Exact {
    fn new(text: &str) -> Exact {
        Exact {
            written: text.trim().to_lowercase(),
            words: split(text).join(" "),
        }
    }
}

/// Without capitals and marks.
fn split(text: &str) -> Vec<String> {
    let text = text.replace(['\'', '’'], "").to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(String::from).collect()
}

/// And without the small ones.
fn words(text: &str) -> Vec<String> {
    let mut words = split(text);
    words.retain(|word| !SMALL.contains(&word.as_str()));
    words
}

/// `filters` finds `filter`, and the other way round.
fn fit(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    long == short || (long.starts_with(short) && short.chars().count() >= FITS_FROM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use translator::{AboutList, AboutSetting};

    fn setting(id: &'static str, help: &'static str) -> AboutSetting {
        AboutSetting {
            id,
            range: "0 to 1".into(),
            start: "Starts at 0".into(),
            help,
            fast: false,
        }
    }

    fn node(id: &'static str, name: &'static str, about: &'static str) -> About {
        About {
            id,
            name,
            about,
            sort: Sort::Effect,
            takes_notes: false,
            holds_nodes: false,
            runs_once: false,
            has_trigger: false,
            added: Added::ByAnyone,
            settings: vec![],
            list: None,
        }
    }

    fn sample(id: &str, name: &str) -> Item {
        let number = id[1..].parse().unwrap();
        Item {
            record: Some(Id::new(Kind::Sample, number)),
            ..Item::new(Is::Sample, id, name, "", "")
        }
    }

    fn things(all: impl IntoIterator<Item = Item>) -> Things {
        Things {
            all: all.into_iter().collect(),
        }
    }

    /// The ids, and whether that was by an exact name.
    fn ids<'a>(things: &'a Things, asked: &str) -> (bool, Vec<&'a str>) {
        let found = things.search(asked);
        let ids = found.items.iter().map(|item| item.id.as_str());
        (found.is_exact, ids.collect())
    }

    #[test]
    fn a_node_is_found_by_everything_it_says() {
        let mut made_up = node(
            "wobbler",
            "Slow Wobbler",
            "Bends the tone, as a warped tape does.",
        );
        made_up.settings = vec![setting("depth", "How seasick it gets.")];
        made_up.list = Some(AboutList {
            id: "wheels",
            help: "Which reels turn.",
            each: vec![setting("grip", "Whether it slips.")],
        });
        let all = things([Item::node(&made_up), sample("a1", "Rain")]);
        for asked in [
            "slow", "node", "effect", "warped", "depth", "seasick", "wheels", "reel", "grip",
            "slips",
        ] {
            assert_eq!(ids(&all, asked), (false, vec!["wobbler"]), "{asked}");
        }
        assert_eq!(ids(&all, "sample"), (false, vec!["a1"]));
        // Not by its ranges, which nearly every node has.
        assert_eq!(ids(&all, "starts"), (false, vec![]));
    }

    #[test]
    fn an_exact_name_gives_only_that() {
        let all = things([
            Item::node(&node("free_lfo", "Free LFO", "Moves.")),
            Item::node(&node("lfo", "LFO", "Moves.")),
            sample("a1", "LFO"),
            sample("a2", "Break!"),
            sample("a3", "Break?"),
            sample("a4", "The"),
            sample("a5", "!!!"),
        ]);
        for (asked, gives) in [
            ("free_lfo", vec!["free_lfo"]),
            (" free-LFO ", vec!["free_lfo"]),
            ("lfo", vec!["lfo", "a1"]),
            ("A1", vec!["a1"]),
            ("break!", vec!["a2"]),
            ("break", vec!["a2", "a3"]),
            ("the", vec!["a4"]),
            ("!!!", vec!["a5"]),
        ] {
            assert_eq!(ids(&all, asked), (true, gives), "{asked}");
        }
        assert_eq!(ids(&all, "???"), (false, vec![]));
        assert_eq!(ids(&all, "free lfos").1, ["free_lfo", "a1", "lfo"]);
    }

    #[test]
    fn the_best_comes_first() {
        let mut by_setting = node("one", "Alpha", "Does this.");
        by_setting.settings = vec![setting("echo", "Again.")];
        let all = things([
            Item::node(&by_setting),
            Item::node(&node("two", "Beta", "An echo.")),
            Item::node(&node("three", "Zeta", "An echo.")),
            Item::node(&node("four", "Echo box", "Repeats.")),
            Item::node(&node("five", "Gamma", "A warm echo.")),
        ]);
        // In a name, then what it does, by name, and then a setting.
        let echoes = ["four", "two", "five", "three", "one"];
        assert_eq!(ids(&all, "echo"), (false, echoes.to_vec()));
        // More of the words goes before a better place, and saying one twice changes nothing.
        assert_eq!(ids(&all, "warm echo echo").1[..2], ["five", "four"]);
    }

    #[test]
    fn equal_ones_come_by_name_and_then_by_id() {
        let mut all = [
            sample("a10", "Snare soft"),
            sample("a9", "snare Soft"),
            sample("a2", "Snare loud"),
            Item::node(&node("b", "Snare soft", "Hits.")),
            Item::node(&node("a", "Snare soft", "Hits.")),
        ];
        let order = ["a2", "a", "b", "a9", "a10"];
        assert_eq!(ids(&things(all.clone()), "snare").1, order);
        all.reverse();
        assert_eq!(ids(&things(all), "snare").1, order);
    }

    #[test]
    fn small_words_and_marks_dont_count() {
        let all = things([
            Item::node(&node("one", "Alpha", "It's for the tremolo, and with it.")),
            sample("a1", "Hi hat"),
        ]);
        let found = ["Something for TREMOLO?", "how do I tremolo", "its"];
        for asked in found {
            assert_eq!(ids(&all, asked), (false, vec!["one"]), "{asked}");
        }
        // The last ones would fit `the`, `and` and `for`.
        for asked in [
            "something for the",
            "how do I",
            "theremin",
            "android",
            "format",
            "",
        ] {
            assert_eq!(ids(&all, asked), (false, vec![]), "{asked}");
        }
    }

    #[test]
    fn a_word_fits_one_that_begins_with_it() {
        for (a, b, fits) in [
            ("filters", "filter", true),
            ("saw", "sawtooth", true),
            ("hi", "hi", true),
            ("hi", "high", false),
            ("éa", "éab", false),
            ("ring", "bring", false),
        ] {
            assert_eq!((fit(a, b), fit(b, a)), (fits, fits), "{a} {b}");
        }
    }

    #[test]
    fn what_nobody_adds_only_turns_up_by_its_name() {
        for added in [Added::WithItsTrack, Added::WithASend] {
            let mut hidden = node("out", "Way out", "Where sound leaves.");
            hidden.added = added;
            let all = things([Item::node(&hidden)]);
            assert_eq!(ids(&all, "leaves"), (false, vec![]));
            assert_eq!(ids(&all, "way"), (false, vec![]));
            assert_eq!(ids(&all, "way out"), (true, vec!["out"]));
        }
    }
}
