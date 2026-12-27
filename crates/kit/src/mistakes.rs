//! What the build says about a mistake in `node!`. Each message names the part or the setting that's wrong, and shows
//! how it's written.

/// A setting's description. The build stops here when it can't work.
#[doc(hidden)]
#[macro_export]
macro_rules! __setting {
    ($id:ident Choice($choice:ident), $start:expr, $help:literal $(, $shown:literal)?) => { {
        const START: $choice = $start;
        const NAMES: &[&str] = <$choice as $crate::describe::Choices>::NAMES;
        $crate::__setting!(@ $id Choice, 0.0, (NAMES.len() - 1) as f32, START as usize as f32, NAMES, false, $help $(, $shown)?)
    } };
    ($id:ident Switch, $start:expr, $help:literal $(, $shown:literal)?) => { {
        const START: bool = $start;
        $crate::__setting!(@ $id Switch, 0.0, 1.0, START as u8 as f32, &["off", "on"], false, $help $(, $shown)?)
    } };
    ($id:ident Sample, $start:expr, $help:literal $(, $shown:literal)?) => { {
        const _: () = $start;
        $crate::__setting!(@ $id Sample, 0.0, 0.0, 0.0, &[], false, $help $(, $shown)?)
    } };
    ($id:ident Text, $start:expr, $help:literal $(, $shown:literal)?) => { {
        const START: &str = $start;
        if !START.is_empty() {
            panic!(concat!("`", stringify!($id), "`: text starts empty, so write `= \"\"`"));
        }
        $crate::__setting!(@ $id Text, 0.0, 0.0, 0.0, &[], false, $help $(, $shown)?)
    } };
    ($id:ident Count($($range:tt)*) fast, $($rest:tt)*) => {
        compile_error!(concat!("`", stringify!($id), "`: a Count is always whole, and changes between blocks, so it can't be `fast`"))
    };
    ($id:ident Pitch($($range:tt)*) fast, $($rest:tt)*) => {
        compile_error!(concat!("`", stringify!($id), "`: a Pitch can only be set, so it can't be `fast`"))
    };
    ($id:ident Choice $($rest:tt)*) => {
        compile_error!(concat!("`", stringify!($id), "`: a Choice is written `Choice(Shape) = Shape::Sine`, with `choices!(Shape: Sine, Saw);` above `node!`. It can't be `fast`"))
    };
    ($id:ident $unit:ident $($fast:ident)?, $start:expr, $help:literal $(, $shown:literal)?) => {
        compile_error!(concat!("`", stringify!($id), ": ", stringify!($unit), "` needs a range, as in `Percent(0.0..100.0)`. Only Switch, Sample and Text have none, and those can't be `fast`"))
    };
    ($id:ident $unit:ident($range:expr), $start:expr, $help:literal $(, $shown:literal)?) => {
        $crate::__setting!(@range $id $unit $range, $start, false, $help $(, $shown)?)
    };
    ($id:ident $unit:ident($range:expr) fast, $start:expr, $help:literal $(, $shown:literal)?) => {
        $crate::__setting!(@range $id $unit $range, $start, true, $help $(, $shown)?)
    };
    (@range $id:ident $unit:ident $range:expr, $start:expr, $fast:expr, $help:literal $(, $shown:literal)?) => { {
        use $crate::describe::{Problem, Unit};
        const RANGE: ::std::ops::Range<f32> = $range;
        const START: f32 = $start;
        match $crate::describe::problem(Unit::$unit, &RANGE, START) {
            Problem::None => {}
            Problem::Backwards => panic!(concat!(
                "`", stringify!($id), "`: a range goes from its lowest to its highest, not ", stringify!($range))),
            Problem::FromZero => panic!(concat!(
                "`", stringify!($id), "`: a range in ", stringify!($unit), " can't start at 0, because it's moved by doubling, and doubling 0 goes nowhere. Start it at something too small to notice, such as 0.1")),
            Problem::StartOutside => panic!(concat!(
                "`", stringify!($id), "`: it starts at ", stringify!($start), ", which is outside its range, ", stringify!($range))),
            Problem::NotWhole => panic!(concat!(
                "`", stringify!($id), "`: a ", stringify!($unit), " is always whole, so its range and its start must be too")),
            Problem::NoRange => panic!(concat!("`", stringify!($id), "`: a ", stringify!($unit), " has no range")),
        }
        $crate::__setting!(@ $id $unit, RANGE.start, RANGE.end, START, &[], $fast, $help $(, $shown)?)
    } };
    (@ $id:ident $unit:ident, $lowest:expr, $highest:expr, $start:expr, $choices:expr, $fast:expr, $help:literal $(, $shown:literal)?) => { {
        if !$crate::describe::good_id(stringify!($id)) {
            panic!($crate::__bad_id!($id));
        }
        $(if !$crate::describe::good_shown(stringify!($id), $shown) {
            panic!(concat!("`", stringify!($id), " as \"", $shown, "\"`: a shown name starts with a capital, has no space at either end, and says something else than the id does. Without one, it's shown as its id in words"));
        })?
        $crate::describe::Setting {
            id: stringify!($id),
            shown: $crate::__or!(None $(, Some($shown))?),
            unit: $crate::describe::Unit::$unit,
            lowest: $lowest,
            highest: $highest,
            start: $start,
            choices: $choices,
            fast: $fast,
            help: $help,
        }
    } };
    ($id:ident $($wrong:tt)*) => {
        compile_error!(concat!("`", stringify!($id), "`: only `fast` can come after a range, as in `Hz(20.0..20000.0) fast`"))
    };
}

/// The ids of settings, lists and what's shown are saved or read by others, just as a node's is.
#[doc(hidden)]
#[macro_export]
macro_rules! __bad_id {
    ($id:ident) => {
        concat!("`", stringify!($id), "` is an id, so it never changes once it's in main. It can only have small letters, digits and _, as in `turned_down`. If it's a word Rust keeps for itself, such as `type`, choose another, such as `kind`")
    };
}

/// Finds the first thing wrong with a `node!`, going through its parts in order.
#[doc(hidden)]
#[macro_export]
macro_rules! __node_is_wrong {
    (@id id: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@name $($rest)*); };
    (@id $($rest:tt)*) => { $crate::__expected!(comma "`id: \"lfo\",` first", $($rest)*); };
    (@name name: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@about $($rest)*); };
    (@name $($rest:tt)*) => { $crate::__expected!(comma "`name: \"LFO\",` after `id`", $($rest)*); };
    (@about about: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@takes $($rest)*); };
    (@about $($rest:tt)*) => { $crate::__expected!(comma "`about: \"One line about it.\",` after `name`", $($rest)*); };
    (@takes takes: [$($x:ident),* $(,)?], $($rest:tt)*) => { $crate::__node_is_wrong!(@gives $($rest)*); };
    (@takes $($rest:tt)*) => { $crate::__expected!(comma "`takes: [sound],` after `about`, or `takes: [],` for nothing", $($rest)*); };
    (@gives gives: $x:ident $(($y:ident))?, $($rest:tt)*) => { $crate::__node_is_wrong!(@runs $($rest)*); };
    (@gives $($rest:tt)*) => { $crate::__expected!(comma "`gives: Sound,` after `takes`", $($rest)*); };
    (@runs runs: $x:ident, $($rest:tt)*) => { $crate::__node_is_wrong!(@delays $($rest)*); };
    (@runs runs $($rest:tt)*) => { $crate::__expected!(comma "it as `runs: Once,`", runs $($rest)*); };
    (@runs $($rest:tt)*) => { $crate::__node_is_wrong!(@delays $($rest)*); };
    (@delays delays: $x:literal ms, $($rest:tt)*) => { $crate::__node_is_wrong!(@late_on_purpose $($rest)*); };
    (@delays delays $($rest:tt)*) => { $crate::__expected!(comma "it as `delays: 3.0 ms,`", delays $($rest)*); };
    (@delays runs $($rest:tt)*) => { compile_error!("`node!` has two of `runs`. Take one out"); };
    (@delays $($rest:tt)*) => { $crate::__node_is_wrong!(@late_on_purpose $($rest)*); };
    (@late_on_purpose late_on_purpose: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@only_sends $($rest)*); };
    (@late_on_purpose late_on_purpose $($rest:tt)*) => { $crate::__expected!(comma "it as `late_on_purpose: true,`", late_on_purpose $($rest)*); };
    (@late_on_purpose delays $($rest:tt)*) => { compile_error!("`node!` has two of `delays`. Take one out"); };
    (@late_on_purpose $($rest:tt)*) => { $crate::__node_is_wrong!(@only_sends $($rest)*); };
    (@only_sends only_sends: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@holds_nodes $($rest)*); };
    (@only_sends only_sends $($rest:tt)*) => { $crate::__expected!(comma "it as `only_sends: true,`", only_sends $($rest)*); };
    (@only_sends late_on_purpose $($rest:tt)*) => { compile_error!("`node!` has two of `late_on_purpose`. Take one out"); };
    (@only_sends delays $($rest:tt)*) => { $crate::__must_move!("delays", "above `late_on_purpose`"); };
    (@only_sends $($rest:tt)*) => { $crate::__node_is_wrong!(@holds_nodes $($rest)*); };
    (@holds_nodes holds_nodes $($rest:tt)*) => { compile_error!("`holds_nodes` is only for the Notes box, which is in the kit"); };
    (@holds_nodes only_sends $($rest:tt)*) => { compile_error!("`node!` has two of `only_sends`. Take one out"); };
    (@holds_nodes $($rest:tt)*) => { $crate::__node_is_wrong!(@settings $($rest)*); };
    // Two rules for each part from here on, with a comma after it and without: `$(,)?` before what's left could be read
    // two ways, and then Rust says only that.
    (@settings settings: { $($lines:tt)* }, $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @list $($rest)*); };
    (@settings settings: { $($lines:tt)* } $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @list $($rest)*); };
    (@settings list $($rest:tt)*) => { $crate::__must_move!("list", "below `settings`"); };
    (@settings shows $($rest:tt)*) => { $crate::__must_move!("shows", "below `settings`"); };
    (@settings test_with $($rest:tt)*) => { $crate::__must_move!("test_with", "below `settings`"); };
    (@settings runs $($rest:tt)*) => { $crate::__must_move!("runs", "to just after `gives`"); };
    (@settings delays $($rest:tt)*) => { $crate::__must_move!("delays", "above `only_sends`"); };
    (@settings late_on_purpose $($rest:tt)*) => { $crate::__must_move!("late_on_purpose", "above `only_sends`"); };
    (@settings settings $($rest:tt)*) => { $crate::__expected!("it as `settings: { ... }`", settings $($rest)*); };
    (@settings $($rest:tt)*) => {
        $crate::__expected!("`settings: { ... }` after `gives`, with only `runs`, `delays`, `late_on_purpose` and `only_sends` between them, in that order", $($rest)*);
    };
    (@list list $x:ident: $y:literal { $($lines:tt)* }, $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @shows $($rest)*); };
    (@list list $x:ident: $y:literal { $($lines:tt)* } $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @shows $($rest)*); };
    (@list list $($rest:tt)*) => { $crate::__expected!("it as `list samples: \"What the list is.\" { ... }`", list $($rest)*); };
    (@list $($rest:tt)*) => { $crate::__node_is_wrong!(@shows $($rest)*); };
    (@shows shows: { $($x:ident: $y:ident($($r:tt)*), $z:literal;)* }, $($rest:tt)*) => { $crate::__node_is_wrong!(@test_with $($rest)*); };
    (@shows shows: { $($x:ident: $y:ident($($r:tt)*), $z:literal;)* } $($rest:tt)*) => { $crate::__node_is_wrong!(@test_with $($rest)*); };
    (@shows shows $($rest:tt)*) => { $crate::__expected!("it as `shows: { turned_down: Db(0.0..24.0), \"One line of help.\"; }`, each ending with `;`", shows $($rest)*); };
    (@shows list $($rest:tt)*) => { compile_error!("`node!` has two of `list`. A node can have one"); };
    (@shows $($rest:tt)*) => { $crate::__node_is_wrong!(@test_with $($rest)*); };
    (@test_with test_with: { $($x:ident: $y:expr),* $(,)? }, $($rest:tt)*) => { $crate::__node_is_wrong!(@end $($rest)*); };
    (@test_with test_with: { $($x:ident: $y:expr),* $(,)? } $($rest:tt)*) => { $crate::__node_is_wrong!(@end $($rest)*); };
    (@test_with test_with $($rest:tt)*) => { $crate::__expected!("it as `test_with: { hold: true }`", test_with $($rest)*); };
    (@test_with list $($rest:tt)*) => { $crate::__must_move!("list", "above `shows`"); };
    (@test_with shows $($rest:tt)*) => { compile_error!("`node!` has two of `shows`. Put all the numbers in one"); };
    (@test_with $($rest:tt)*) => { $crate::__node_is_wrong!(@end $($rest)*); };
    // After the last part there is.
    (@end list $($rest:tt)*) => { $crate::__must_move!("test_with", "to the end"); };
    (@end shows $($rest:tt)*) => { $crate::__must_move!("test_with", "to the end"); };
    (@end test_with $($rest:tt)*) => { compile_error!("`node!` has two of `test_with`. Put all it sets in one"); };
    (@end settings $($rest:tt)*) => { compile_error!("`node!` has two of `settings`. Put them all in one"); };
    (@end runs $($rest:tt)*) => { $crate::__must_move!("runs", "above `settings`"); };
    (@end delays $($rest:tt)*) => { $crate::__must_move!("delays", "above `settings`"); };
    (@end late_on_purpose $($rest:tt)*) => { $crate::__must_move!("late_on_purpose", "above `settings`"); };
    (@end only_sends $($rest:tt)*) => { $crate::__must_move!("only_sends", "above `settings`"); };
    (@end $($rest:tt)*) => {
        $crate::__expected!("only `list`, `shows` and `test_with` after `settings`, in that order", $($rest)*);
    };

    // One line of the settings, or of a list. Then it goes on to the part after.
    (@line [] @$next:ident $($rest:tt)*) => { $crate::__node_is_wrong!(@$next $($rest)*); };
    (@line [$id:ident $(as $shown:literal)?: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr, $help:literal; $($more:tt)*] $($rest:tt)*) => {
        $crate::__node_is_wrong!(@line [$($more)*] $($rest)*);
    };
    (@line [$id:ident $(as $shown:literal)?: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr, $help:literal $($more:tt)*] $($rest:tt)*) => {
        $crate::__line_is_wrong!($id, "needs a `;` after its help");
    };
    (@line [$id:ident $(as $shown:literal)?: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr; $($more:tt)*] $($rest:tt)*) => {
        $crate::__line_is_wrong!($id, "needs one line of help after its start");
    };
    (@line [$id:ident $(as $shown:literal)?: $unit:ident $(($($range:tt)*))? $($fast:ident)?, $($more:tt)*] $($rest:tt)*) => {
        $crate::__line_is_wrong!($id, "needs a value to start at, after `=`");
    };
    (@line [$id:ident $($more:tt)*] $($rest:tt)*) => { $crate::__line_is_wrong!($id, "can't be read"); };
    (@line [$($more:tt)*] $($rest:tt)*) => {
        $crate::__expected!("a setting, as in `depth: Percent(0.0..100.0) = 100.0, \"One line of help.\";`", $($more)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __line_is_wrong {
    ($id:ident, $what:literal) => {
        compile_error!(concat!(
            "`",
            stringify!($id),
            "` ",
            $what,
            ". It's written `depth: Percent(0.0..100.0) = 100.0, \"One line of help.\";`"
        ));
    };
}

/// A part that's written well, but in the wrong place.
#[doc(hidden)]
#[macro_export]
macro_rules! __must_move {
    ($part:literal, $to:literal) => {
        compile_error!(concat!(
            "in `node!`, `",
            $part,
            "` is in the wrong place. Move it ",
            $to,
            ". After `gives`, the order is: runs, delays, late_on_purpose, only_sends, settings, list, shows, test_with. Only `settings` has to be there, as `settings: {}` if there are none"
        ));
    };
}

/// `comma` is for the parts above `settings`. Those from there on need none.
#[doc(hidden)]
#[macro_export]
macro_rules! __expected {
    (comma $what:literal, $($found:tt)*) => {
        $crate::__expected!(@ $what, "Each part above `settings` ends with a comma. The parts, in order, are in plan/node-files.md", $($found)*);
    };
    (@ $what:literal, $then:literal, $found:tt $($rest:tt)*) => {
        compile_error!(concat!(
            "`node!` expected ",
            $what,
            ", and found `",
            stringify!($found),
            "`. ",
            $then
        ));
    };
    (@ $what:literal, $then:literal,) => {
        compile_error!(concat!(
            "`node!` expected ",
            $what,
            ". ",
            $then
        ));
    };
    ($what:literal, $($found:tt)*) => {
        $crate::__expected!(@ $what, "The parts, in order, are in plan/node-files.md", $($found)*);
    };
}
