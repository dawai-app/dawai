//! The one table that says what a song can hold. The rules, the random edits and the window's types
//! are all made from it.
use crate::{List, Scale, Setting, Value, Written};
use Hold::*;
use std::fmt;
use std::sync::LazyLock;

/// Describes every kind once. A new kind is one more entry here, and so is a new field. A kind comes
/// after the ones that decide what's allowed in it, so a mistake is reported where it was made.
macro_rules! kinds {
    ($($kind:ident $name:literal $letter:literal $(($flag:ident))? { $($field:expr,)* })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Kind { $($kind),* }

        pub static KINDS: &[KindInfo] = &[$(KindInfo {
            $($flag: true,)?
            ..KindInfo::plain(Kind::$kind, $name, $letter, &[$($field),*])
        }),*];
    };
}

kinds! {
    Song "song" "song" {
        must("name", NAME),
        may("key", Key),
        may("aim", Number { low: -60.0, high: 0.0 }),
        may("about", TEXT),
        // Never at the start: that would be a song in which nothing plays.
        may("end", LENGTH),
    }
    Tempo "tempo" "b" (one_at_the_start) {
        must("at", TIME),
        must("bpm", Number { low: 20.0, high: 400.0 }),
        must("then", THEN),
    }
    Signature "signature" "g" (one_at_the_start) {
        must("at", TIME),
        must("top", TOP),
        must("bottom", BOTTOM),
    }
    Section "section" "s" {
        must("at", TIME),
        must("name", NAME),
    }
    Track "track" "t" {
        must("name", NAME),
        must("colour", Whole { low: 1, high: 12 }),
        must("order", Order),
    }
    Rack "rack" "k" {
        must("in", Names(&[Kind::Track])).decides(),
        must("name", NAME),
        may("on", Off),
    }
    Row "row" "r" {
        must("name", NAME),
        must("order", Order),
    }
    Sample "sample" "a" (kept_while_used) {
        must("name", NAME),
        must("file", File),
        may("source", TEXT),
        must("rate", Whole { low: 1, high: 1_000_000 }),
        must("frames", Whole { low: 1, high: MOST }).decides(),
        must("channels", Whole { low: 1, high: 64 }),
        may("root", Number { low: 0.0, high: 127.0 }),
        may("beats", Number { low: 0.001, high: 1e6 }),
        together(&["loop_from", "loop_to"], None, "loop_from", COUNT),
        together(&["loop_from", "loop_to"], None, "loop_to", COUNT),
    }
    Clip "clip" "c" {
        must("in", Names(&[Kind::Track])).decides(),
        must("name", NAME),
        must("loop", LENGTH),
        must("from", TIME),
        place(0, "row", Names(&[Kind::Row])),
        place(1, "at", TIME),
        place(1, "for", LENGTH),
        together(&["top", "bottom"], Some("row"), "top", TOP),
        together(&["top", "bottom"], Some("row"), "bottom", BOTTOM),
    }
    Note "note" "x" {
        must("in", Names(&[Kind::Clip])),
        must("at", TIME),
        must("pitch", Whole { low: 0, high: 127 }),
        must("len", LENGTH),
        must("vel", Whole { low: 1, high: 127 }),
    }
    Node "node" "n" {
        must("in", NamesHolder(&[Kind::Song, Kind::Track, Kind::Node])).decides(),
        must("is", NodeId).decides(),
        may("own", Own),
        must("name", NAME),
        must("on", Switch),
        may("x", PLACE),
        may("y", PLACE),
        may("tempo", Number { low: -380.0, high: 380.0 }),
        may("rack", Names(&[Kind::Rack])),
        may("pinned", Own),
        may("set", Settings),
    }
    Entry "entry" "i" {
        must("in", Names(&[Kind::Node, Kind::Sample])).decides(),
        must("list", ListOf("in")),
        only_if(If::Names("in", Kind::Node), "order", Order),
        may("set", ListValues),
    }
    Cable "cable" "w" {
        must("from", Names(&[Kind::Node, Kind::Track])),
        only_if(If::Names("from", Kind::Track), "tap", Choice(&["raw", "before", "after"])),
        must("to", Names(&[Kind::Node, Kind::Track])),
        only_if(If::Names("to", Kind::Node), "into", InputOf("to")),
        only_if(If::Moves { node: "to", input: "into" }, "amount", AmountFor { node: "to", input: "into" }),
    }
    Curve "curve" "v" {
        may("in", Names(&[Kind::Clip])),
        must("node", Names(&[Kind::Node])).decides(),
        must("setting", SettingOf("node")).decides(),
    }
    Point "point" "p" {
        must("in", Names(&[Kind::Curve])),
        must("at", TIME),
        must("value", ValueOf("in")),
        must("then", ThenOf("in")),
    }
    Player "player" "y" {
        must("name", NAME),
        must("on", Names(&[Kind::Clip, Kind::Node, Kind::Song])),
        only_if(If::Names("on", Kind::Node), "setting", SettingOf("on")),
        must("code", CODE),
        must("seed", COUNT),
        must("by", NAME),
    }
}

/// Ten million quarter notes: two months at 120.
pub const LONGEST: i64 = 10_000_000 * time::TICKS_PER_QUARTER;

/// What a key can be, after its note.
pub const MODES: [&str; 7] = [
    "major",
    "minor",
    "dorian",
    "phrygian",
    "lydian",
    "mixolydian",
    "locrian",
];

const TIME: Hold = Time { from: 0 };
const LENGTH: Hold = Time { from: 1 };
const NAME: Hold = Text {
    longest: 200,
    lines: false,
};
const TEXT: Hold = Text {
    longest: 2_000,
    lines: true,
};
const CODE: Hold = Text {
    longest: 100_000,
    lines: true,
};
const THEN: Hold = Choice(&["hold", "line"]);
const TOP: Hold = Whole { low: 1, high: 32 };
const BOTTOM: Hold = OneOf(&[1, 2, 4, 8, 16, 32]);
const PLACE: Hold = Number {
    low: -1e6,
    high: 1e6,
};
const COUNT: Hold = Whole { low: 0, high: MOST };
/// The highest number JavaScript also reads exactly.
const MOST: i64 = (1 << 53) - 1;

/// The lists a sample has. A node's come with the node.
pub static SAMPLE_LISTS: LazyLock<Vec<List>> = LazyLock::new(|| {
    vec![List {
        id: "slices",
        // A slice lasts until the next one, so where it starts is all it needs.
        values: vec![Setting {
            id: "at",
            shown: None,
            holds: Below {
                of: "in",
                field: "frames",
            },
            scale: Scale::Never,
            start: Some(Value::Whole(0)),
            unit: "frames",
            fast: false,
            amount: None,
            written: Written::default(),
            amount_written: Written::default(),
        }],
    }]
});

#[derive(Debug)]
pub struct KindInfo {
    pub kind: Kind,
    pub name: &'static str,
    /// What its ids start with.
    pub letter: &'static str,
    /// A field comes after the ones it depends on.
    pub fields: &'static [FieldInfo],
    /// There's always one at the start of the song, and never two at one time.
    pub one_at_the_start: bool,
    /// It can't be removed while something uses it. Other kinds take what names them along.
    pub kept_while_used: bool,
}

#[derive(Debug)]
pub struct FieldInfo {
    pub name: &'static str,
    pub holds: Hold,
    pub needed: Needed,
    /// Whether what's allowed in the records that name this one depends on it.
    pub decides: bool,
}

/// What a field may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Whole ticks, no fewer than this, up to [`LONGEST`].
    Time {
        from: i64,
    },
    /// A whole number, with both ends allowed. Never rounded.
    Whole {
        low: i64,
        high: i64,
    },
    OneOf(&'static [i64]),
    /// A number, with both ends allowed. Rounded to six digits.
    Number {
        low: f64,
        high: f64,
    },
    /// Where something is among others like it. It isn't rounded, so there's always room between two.
    Order,
    /// Up to so many characters, on one line or several.
    Text {
        longest: usize,
        lines: bool,
    },
    /// The name of a file, never a path.
    File,
    Choice(&'static [&'static str]),
    Switch,
    /// A record of one of these kinds.
    Names(&'static [Kind]),
    /// The same, but a node has to be one that holds nodes, and nothing can end up inside itself.
    NamesHolder(&'static [Kind]),
    /// A sample, or a slice of one. For a node's settings and lists.
    Recording,
    /// A note and a mode, such as `F minor`.
    Key,
    /// On, such as for the nodes a track always has. It's never off, only left out.
    Own,
    /// Off, for a whole rack. It's never on, only left out, so a song where none is off is saved as it always was.
    Off,
    /// One of the nodes that exist.
    NodeId,
    /// `set`: the settings of the node in `is`.
    Settings,
    /// `set`: the values in one line of the list in `list`.
    ListValues,
    /// A list of the record in this field.
    ListOf(&'static str),
    /// An input of the node in this field, or a setting of it that a cable can move.
    InputOf(&'static str),
    /// A setting of the node in this field, if it can be automated.
    SettingOf(&'static str),
    /// Whatever the setting moved by the curve in this field may hold.
    ValueOf(&'static str),
    /// `hold`, or `line` too if that setting can be partway between two values.
    ThenOf(&'static str),
    /// A whole number from 0 to less than a field of another record.
    Below {
        of: &'static str,
        field: &'static str,
    },
    /// How far a cable may move that setting.
    AmountFor {
        node: &'static str,
        input: &'static str,
    },
}

/// When a field has to be there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Needed {
    Must,
    May,
    /// Part of one of several places. A record is in exactly one, with all of that one's fields.
    Place(u8),
    /// All of these or none, and only next to `beside`.
    Together {
        all: &'static [&'static str],
        beside: Option<&'static str>,
    },
    /// Needed if this is so, and refused if not.
    OnlyIf(If),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum If {
    /// This field names a record of this kind.
    Names(&'static str, Kind),
    /// A cable goes into a setting, not an input.
    Moves {
        node: &'static str,
        input: &'static str,
    },
}

impl Hold {
    /// The fields of the same record that this depends on.
    pub(crate) fn depends_on(self) -> [Option<&'static str>; 2] {
        match self {
            ListOf(of) | InputOf(of) | SettingOf(of) | ValueOf(of) | ThenOf(of) => [Some(of), None],
            Below { of, .. } => [Some(of), None],
            AmountFor { node, input } => [Some(node), Some(input)],
            _ => [None, None],
        }
    }
}

impl Kind {
    pub fn info(self) -> &'static KindInfo {
        &KINDS[self as usize]
    }

    /// What a sentence calls it, as the window does. In song files and agents' tools it keeps its own name.
    pub fn called(self) -> &'static str {
        match self {
            Kind::Node => "device",
            Kind::Row => "scene",
            _ => self.info().name,
        }
    }

    /// `a clip`, `an entry`.
    pub(crate) fn with_article(self) -> String {
        let called = self.called();
        let vowel = called.starts_with(['a', 'e', 'i', 'o', 'u']);
        format!("{} {called}", if vowel { "an" } else { "a" })
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.info().name)
    }
}

impl KindInfo {
    const fn plain(
        kind: Kind,
        name: &'static str,
        letter: &'static str,
        fields: &'static [FieldInfo],
    ) -> KindInfo {
        KindInfo {
            kind,
            name,
            letter,
            fields,
            one_at_the_start: false,
            kept_while_used: false,
        }
    }

    pub fn field(&self, name: &str) -> Option<&'static FieldInfo> {
        self.fields.iter().find(|f| f.name == name)
    }
}

impl FieldInfo {
    const fn decides(self) -> FieldInfo {
        FieldInfo {
            decides: true,
            ..self
        }
    }
}

const fn field(name: &'static str, holds: Hold, needed: Needed) -> FieldInfo {
    FieldInfo {
        name,
        holds,
        needed,
        decides: false,
    }
}

const fn must(name: &'static str, holds: Hold) -> FieldInfo {
    field(name, holds, Needed::Must)
}

const fn may(name: &'static str, holds: Hold) -> FieldInfo {
    field(name, holds, Needed::May)
}

const fn place(number: u8, name: &'static str, holds: Hold) -> FieldInfo {
    field(name, holds, Needed::Place(number))
}

const fn together(
    all: &'static [&'static str],
    beside: Option<&'static str>,
    name: &'static str,
    holds: Hold,
) -> FieldInfo {
    field(name, holds, Needed::Together { all, beside })
}

const fn only_if(so: If, name: &'static str, holds: Hold) -> FieldInfo {
    field(name, holds, Needed::OnlyIf(so))
}
