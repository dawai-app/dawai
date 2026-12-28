//! The one search, for agents and the window: everything there is to find, in any words. So far that's the nodes, the
//! note tools, the song's samples, the sounds that come with dawai and, for agents, the saved racks and pages of help. It names none of them, so a new one turns up by itself.
//!
//! **For another source to join:** a line in [`Is`] and its words there, and its items in [`Things::of`].
//! The matching never asks what an item is. `tools` then has a heading for it, and tools.json its word for `kind`.
use note_tools::{Setting, Tool, tools};
use song::saving::Sound;
use song::{Id, Kind, Records};
use translator::{About, AboutSetting, Added, Sort, about_nodes};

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
    /// Its words, the places that count most first: names, what it is, and what it does.
    places: [Vec<String>; 3],
    /// What it has, by name, with the words for that. This counts least.
    has: Vec<(String, Vec<String>)>,
}

/// A note tool, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutTool {
    pub id: &'static str,
    /// As it's asked for: `octave up`.
    pub name: String,
    pub about: &'static str,
    /// The id of its main setting, if it has one, and a value of that for an example.
    pub amount: Option<(&'static str, String)>,
    pub settings: Vec<AboutSetting>,
}

/// What an item is, for asking for only those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Node(Sort),
    NoteTool,
    Sample,
    /// One that comes with dawai, made of several nodes.
    Sound,
    /// One that's kept for every song.
    SavedRack,
    Help,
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
    /// Only after an exact name: the nodes and pages that have every word of it in a name, in what they are or in what
    /// they do, the best first.
    pub also: Vec<&'a Item>,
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
    /// The nodes by id, the note tools by id, then the song's samples in the order they came.
    pub fn of(song: &Records) -> Things {
        let nodes = about_nodes().into_iter().map(|node| Item::node(&node));
        let tools = tools().iter().map(|tool| Item::tool(&about(tool)));
        let samples = song.of(Kind::Sample).map(|(id, _)| {
            let name = song.name(id).unwrap_or_default();
            let item = Item::new(Is::Sample, &id.to_string(), name, "", []);
            Item {
                record: Some(id),
                ..item
            }
        });
        Things {
            all: nodes.chain(tools).chain(samples).collect(),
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
        let mut words = words(asked);
        words.sort();
        words.dedup();
        let shown = self.all.iter().filter(|item| !item.is_hidden);
        if !items.is_empty() {
            // With no words left, such as for `in`, every word would fit everything.
            let also = shown.filter(|item| {
                let says_it =
                    |word: &String| item.place(word).is_some_and(|at| at < item.places.len());
                !words.is_empty()
                    && matches!(item.is, Is::Node(_) | Is::Help)
                    && !items.iter().any(|found| std::ptr::eq(*found, *item))
                    && words.iter().all(says_it)
            });
            let also = best_first(also.map(|item| (item.fits(&words), item)).collect());
            return Found {
                is_exact: true,
                items,
                also,
            };
        }
        let fits = shown.map(|item| (item.fits(&words), item));
        let fits = fits.filter(|(places, _)| !places.is_empty()).collect();
        Found {
            is_exact: false,
            items: best_first(fits),
            also: vec![],
        }
    }
}

/// Each with the places its words were found in: more of them first, then better places, then by name.
fn best_first(mut fits: Vec<(Vec<usize>, &Item)>) -> Vec<&Item> {
    fits.sort_by(|(a, one), (b, other)| {
        let most = b.len().cmp(&a.len());
        // Records first, because a10 comes after a9.
        most.then_with(|| a.cmp(b))
            .then_with(|| one.exact[1].written.cmp(&other.exact[1].written))
            .then_with(|| one.record.cmp(&other.record))
            .then_with(|| one.id.cmp(&other.id))
    });
    fits.into_iter().map(|(_, item)| item).collect()
}

impl Item {
    /// `has` is what else it can be found by, such as its settings: the name of each, and what it says of itself.
    fn new<'a>(
        is: Is,
        id: &str,
        name: &str,
        about: &str,
        has: impl IntoIterator<Item = (&'a str, String)>,
    ) -> Item {
        let has = has.into_iter();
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
            ],
            has: has
                .map(|(name, says)| (name.into(), words(&format!("{name} {says}"))))
                .collect(),
        }
    }

    /// A page of help. `also` has more words to find it by.
    pub fn help(name: &str, about: &str, also: &str) -> Item {
        let mut item = Item::new(Is::Help, name, name, about, []);
        item.places[1].extend(words(also));
        item
    }

    /// A sound that comes with dawai. Whoever can add one puts these with the rest.
    pub fn sound(sound: &Sound) -> Item {
        let mut item = Item::new(Is::Sound, &sound.id, &sound.name, &sound.about, []);
        item.places[1].extend(words(sound.sort.word()));
        item.places[1].extend(words(&sound.words.join(" ")));
        item.places[2].extend(words(&sound.short));
        item
    }

    /// A rack that's saved for every song. Only agents look for these here.
    pub fn saved_rack(number: u64, name: &str, about: &str) -> Item {
        let id = format!("saved rack {number}");
        Item::new(Is::SavedRack, &id, name, about, [])
    }

    fn node(node: &About) -> Item {
        let settings = node.settings.iter();
        let says = |one: &AboutSetting| {
            let shown = one.shown.unwrap_or_default();
            format!("{shown} {} {}", one.help, one.choices.join(" "))
        };
        let settings = settings.map(|setting| (setting.id, says(setting)));
        // A list has settings of its own, for each entry.
        let list = node.list.iter().map(|list| {
            let each = list.each.iter();
            let each: String = each
                .map(|one| format!(" {} {}", one.id, says(one)))
                .collect();
            (list.id, format!("{}{each}", list.help))
        });
        let has = settings.chain(list);
        Item {
            is_hidden: !matches!(node.added, Added::ByAnyone | Added::ToTheSong),
            ..Item::new(Is::Node(node.sort), node.id, node.name, node.about, has)
        }
    }

    fn tool(tool: &AboutTool) -> Item {
        let settings = tool.settings.iter();
        let has = settings.map(|setting| (setting.id, setting.help.to_string()));
        Item::new(Is::NoteTool, tool.id, &tool.name, tool.about, has)
    }

    /// The first place a word fits in. What it has comes after all of those.
    fn place(&self, word: &str) -> Option<usize> {
        let fits = |own: &[String]| own.iter().any(|own| fit(own, word));
        let place = self.places.iter().position(|own| fits(own));
        let has = || self.has.iter().any(|(_, own)| fits(own));
        place.or_else(|| has().then_some(self.places.len()))
    }

    /// That of each word, in order. A word that fits nowhere gives nothing.
    fn fits(&self, words: &[String]) -> Vec<usize> {
        let mut places: Vec<usize> = words.iter().filter_map(|word| self.place(word)).collect();
        places.sort();
        places
    }

    /// Which of its settings a search found it by, in its own order: those that fit a word that fits nothing else in it.
    pub fn found_by(&self, asked: &str) -> Vec<&str> {
        let mut words = words(asked);
        words.retain(|word| self.place(word) == Some(self.places.len()));
        self.has_with(&words)
    }

    /// Those of its settings that have one of these words, in a name, a choice or what they say of themselves.
    fn has_with(&self, words: &[String]) -> Vec<&str> {
        let fits = |own: &[String]| {
            words
                .iter()
                .any(|word| own.iter().any(|own| fit(own, word)))
        };
        let has = self.has.iter().filter(|(_, own)| fits(own));
        has.map(|(name, _)| name.as_str()).collect()
    }
}

/// The settings of this node that someone who wrote `written` may have meant. None if there are more than three, because
/// then it says nothing.
pub fn meant(node: &str, written: &str) -> Vec<String> {
    let all = about_nodes();
    let Some(node) = all.iter().find(|one| one.id == node) else {
        return vec![];
    };
    // By the name a person sees, it can only be that one.
    let asked = Exact::new(written).words;
    let shown = |one: &&AboutSetting| one.shown.is_some_and(|it| Exact::new(it).words == asked);
    if let Some(one) = node.settings.iter().find(shown) {
        return vec![one.id.into()];
    }
    let item = Item::node(node);
    let meant = item.has_with(&words(written));
    match meant.len() {
        1..=3 => meant.into_iter().map(String::from).collect(),
        _ => vec![],
    }
}

impl Is {
    /// What it's called when only these are asked for.
    pub fn kind(self) -> &'static str {
        match self {
            Is::Node(_) => "node",
            Is::NoteTool => "note tool",
            Is::Sample => "sample",
            // Either makes a sound at once.
            Is::Sound | Is::SavedRack => "sound",
            Is::Help => "help",
        }
    }

    /// The words it's found by.
    fn words(self) -> &'static str {
        match self {
            Is::Node(Sort::Source) => "node source",
            Is::Node(Sort::Effect) => "node effect",
            Is::Node(Sort::Control) => "node control",
            Is::NoteTool => "note tool",
            Is::Sample => "sample",
            Is::Sound => "sound",
            Is::SavedRack => "saved rack racks browser",
            Is::Help => "help",
        }
    }
}

impl Found<'_> {
    /// Every node there is, by id, with all it says about itself.
    pub fn every_node() -> Vec<About> {
        about_nodes()
    }

    /// Every note tool there is, by id, with all it says about itself.
    pub fn every_tool() -> Vec<AboutTool> {
        tools().iter().map(about).collect()
    }
}

fn about(tool: &'static Tool) -> AboutTool {
    let example = || {
        let (id, value) = (tool.amount?, tool.example.as_ref()?);
        Some((id, tool.setting(id)?.written(value)))
    };
    AboutTool {
        id: tool.id,
        name: tool.called(),
        about: tool.help,
        amount: example(),
        settings: tool.settings.iter().map(about_setting).collect(),
    }
}

fn about_setting(setting: &Setting) -> AboutSetting {
    AboutSetting {
        id: setting.id,
        shown: None,
        range: setting.range(),
        start: format!("Starts at {}", setting.written(&setting.start)),
        help: setting.help,
        choices: &[],
        fast: false,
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
    use translator::AboutList;

    fn setting(id: &'static str, help: &'static str) -> AboutSetting {
        AboutSetting {
            id,
            shown: None,
            range: "0 to 1".into(),
            start: "Starts at 0".into(),
            help,
            choices: &[],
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
            ..Item::new(Is::Sample, id, name, "", [])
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
    fn it_says_which_settings_it_was_found_by() {
        let mut made_up = node("wobbler", "Wobbler", "Bends the tone.");
        made_up.settings = vec![
            setting("depth", "How far the tone goes."),
            setting("speed", "How fast."),
            setting("shape", "How it goes."),
        ];
        made_up.list = Some(AboutList {
            id: "wheels",
            help: "Which reels turn.",
            each: vec![setting("grip", "Whether it slips.")],
        });
        let item = Item::node(&made_up);
        for (asked, by) in [
            ("shape", vec!["shape"]),
            ("fast", vec!["speed"]),
            ("goes speed", vec!["depth", "speed", "shape"]),
            ("slips", vec!["wheels"]),
            // Its own line has this one already.
            ("tone", vec![]),
            ("tone speed", vec!["speed"]),
            ("reverb", vec![]),
        ] {
            assert_eq!(item.found_by(asked), by, "{asked}");
        }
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
        assert_eq!(ids(&all, "free lfos").1, ["free_lfo", "lfo", "a1"]);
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
