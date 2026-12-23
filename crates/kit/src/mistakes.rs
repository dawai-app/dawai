//! What the build says about a mistake in `node!`. Each message names the part or the setting that's wrong, and shows
//! how it's written.

/// A setting's description. The build stops here when it can't work.
#[doc(hidden)]
#[macro_export]
macro_rules! __setting {
    ($id:ident Choice($choice:ident), $start:expr, $help:literal) => { {
        const START: $choice = $start;
        const NAMES: &[&str] = <$choice as $crate::describe::Choices>::NAMES;
        $crate::__setting!(@ $id Choice, 0.0, (NAMES.len() - 1) as f32, START as usize as f32, NAMES, false, $help)
    } };
    ($id:ident Switch, $start:expr, $help:literal) => { {
        const START: bool = $start;
        $crate::__setting!(@ $id Switch, 0.0, 1.0, START as u8 as f32, &["off", "on"], false, $help)
    } };
    ($id:ident Sample, $start:expr, $help:literal) => { {
        const _: () = $start;
        $crate::__setting!(@ $id Sample, 0.0, 0.0, 0.0, &[], false, $help)
    } };
    ($id:ident Text, $start:expr, $help:literal) => { {
        const START: &str = $start;
        if !START.is_empty() {
            panic!(concat!("`", stringify!($id), "`: text starts empty, so write `= \"\"`"));
        }
        $crate::__setting!(@ $id Text, 0.0, 0.0, 0.0, &[], false, $help)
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
    ($id:ident $unit:ident $($fast:ident)?, $start:expr, $help:literal) => {
        compile_error!(concat!("`", stringify!($id), ": ", stringify!($unit), "` needs a range, as in `Percent(0.0..100.0)`. Only Switch, Sample and Text have none, and those can't be `fast`"))
    };
    ($id:ident $unit:ident($range:expr), $start:expr, $help:literal) => {
        $crate::__setting!(@range $id $unit $range, $start, false, $help)
    };
    ($id:ident $unit:ident($range:expr) fast, $start:expr, $help:literal) => {
        $crate::__setting!(@range $id $unit $range, $start, true, $help)
    };
    (@range $id:ident $unit:ident $range:expr, $start:expr, $fast:expr, $help:literal) => { {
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
        $crate::__setting!(@ $id $unit, RANGE.start, RANGE.end, START, &[], $fast, $help)
    } };
    (@ $id:ident $unit:ident, $lowest:expr, $highest:expr, $start:expr, $choices:expr, $fast:expr, $help:literal) => { {
        if !$crate::describe::good_id(stringify!($id)) {
            panic!($crate::__bad_id!($id));
        }
        $crate::describe::Setting {
            id: stringify!($id),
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
    (@id $($rest:tt)*) => { $crate::__expected!("`id: \"lfo\",` first", $($rest)*); };
    (@name name: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@about $($rest)*); };
    (@name $($rest:tt)*) => { $crate::__expected!("`name: \"LFO\",` after `id`", $($rest)*); };
    (@about about: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@takes $($rest)*); };
    (@about $($rest:tt)*) => { $crate::__expected!("`about: \"One line about it.\",` after `name`", $($rest)*); };
    (@takes takes: [$($x:ident),* $(,)?], $($rest:tt)*) => { $crate::__node_is_wrong!(@gives $($rest)*); };
    (@takes $($rest:tt)*) => { $crate::__expected!("`takes: [sound],` after `about`, or `takes: [],` for nothing", $($rest)*); };
    (@gives gives: $x:ident $(($y:ident))?, $($rest:tt)*) => { $crate::__node_is_wrong!(@runs $($rest)*); };
    (@gives $($rest:tt)*) => { $crate::__expected!("`gives: Sound,` after `takes`", $($rest)*); };
    (@runs runs: $x:ident, $($rest:tt)*) => { $crate::__node_is_wrong!(@delays $($rest)*); };
    (@runs runs $($rest:tt)*) => { $crate::__expected!("it as `runs: Once,`", runs $($rest)*); };
    (@runs $($rest:tt)*) => { $crate::__node_is_wrong!(@delays $($rest)*); };
    (@delays delays: $x:literal ms, $($rest:tt)*) => { $crate::__node_is_wrong!(@only_sends $($rest)*); };
    (@delays delays $($rest:tt)*) => { $crate::__expected!("it as `delays: 3.0 ms,`", delays $($rest)*); };
    (@delays $($rest:tt)*) => { $crate::__node_is_wrong!(@only_sends $($rest)*); };
    (@only_sends only_sends: $x:literal, $($rest:tt)*) => { $crate::__node_is_wrong!(@holds_nodes $($rest)*); };
    (@only_sends only_sends $($rest:tt)*) => { $crate::__expected!("it as `only_sends: true,`", only_sends $($rest)*); };
    (@only_sends $($rest:tt)*) => { $crate::__node_is_wrong!(@holds_nodes $($rest)*); };
    (@holds_nodes holds_nodes $($rest:tt)*) => { compile_error!("`holds_nodes` is only for the Notes box, which is in the kit"); };
    (@holds_nodes $($rest:tt)*) => { $crate::__node_is_wrong!(@settings $($rest)*); };
    (@settings settings: { $($lines:tt)* } $(,)? $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @list $($rest)*); };
    (@settings $($rest:tt)*) => {
        $crate::__expected!("`settings: { ... }` after `gives`, with only `runs`, `delays` and `only_sends` between them, in that order", $($rest)*);
    };
    (@list list $x:ident: $y:literal { $($lines:tt)* } $(,)? $($rest:tt)*) => { $crate::__node_is_wrong!(@line [$($lines)*] @shows $($rest)*); };
    (@list list $($rest:tt)*) => { $crate::__expected!("it as `list samples: \"What the list is.\" { ... }`", list $($rest)*); };
    (@list $($rest:tt)*) => { $crate::__node_is_wrong!(@shows $($rest)*); };
    (@shows shows: { $($x:ident: $y:ident($($r:tt)*), $z:literal;)* } $(,)? $($rest:tt)*) => { $crate::__node_is_wrong!(@test_with $($rest)*); };
    (@shows shows $($rest:tt)*) => { $crate::__expected!("it as `shows: { turned_down: Db(0.0..24.0), \"One line of help.\"; }`, each ending with `;`", shows $($rest)*); };
    (@shows $($rest:tt)*) => { $crate::__node_is_wrong!(@test_with $($rest)*); };
    (@test_with test_with: { $($x:ident: $y:expr),* $(,)? } $(,)? $($rest:tt)+) => { $crate::__expected!("nothing after `test_with`", $($rest)*); };
    (@test_with test_with $($rest:tt)*) => { $crate::__expected!("it as `test_with: { hold: true }`", test_with $($rest)*); };
    (@test_with $($rest:tt)*) => {
        $crate::__expected!("only `list`, `shows` and `test_with` after `settings`, in that order", $($rest)*);
    };

    // One line of the settings, or of a list. Then it goes on to the part after.
    (@line [] @$next:ident $($rest:tt)*) => { $crate::__node_is_wrong!(@$next $($rest)*); };
    (@line [$id:ident: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr, $help:literal; $($more:tt)*] $($rest:tt)*) => {
        $crate::__node_is_wrong!(@line [$($more)*] $($rest)*);
    };
    (@line [$id:ident: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr, $help:literal $($more:tt)*] $($rest:tt)*) => {
        $crate::__line_is_wrong!($id, "needs a `;` after its help");
    };
    (@line [$id:ident: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr; $($more:tt)*] $($rest:tt)*) => {
        $crate::__line_is_wrong!($id, "needs one line of help after its start");
    };
    (@line [$id:ident: $unit:ident $(($($range:tt)*))? $($fast:ident)?, $($more:tt)*] $($rest:tt)*) => {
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

#[doc(hidden)]
#[macro_export]
macro_rules! __expected {
    ($what:literal, $found:tt $($rest:tt)*) => {
        compile_error!(concat!(
            "`node!` expected ",
            $what,
            ", and found `",
            stringify!($found),
            "`. Each part ends with a comma, and plan/node-files.md has them in order"
        ));
    };
    ($what:literal,) => {
        compile_error!(concat!(
            "`node!` expected ",
            $what,
            ". Each part ends with a comma, and plan/node-files.md has them in order"
        ));
    };
}
