//! `node!` and `choices!`. A mistake in either should be told in words a node's writer understands, so what `node!`
//! can't read goes to `__node_is_wrong!` in `mistakes.rs`, which looks for the first thing that's wrong.
//!
//! The macros that start with `__` are only for these two.

/// Names what a `Choice` can be: `choices!(Shape: Sine, Triangle, Saw, Square);`. They're saved in songs, so a name
/// never changes. Add new ones at the end. One of several words gives them: `choices!(Until: LetGo = "Let go", End);`.
///
/// ```
/// kit::choices!(Until: LetGo = "Let go", TheEnd = "The end");
/// const _: &[&str] = <Until as kit::describe::Choices>::NAMES;
/// ```
/// The build stops at two names that differ only by capitals:
/// ```compile_fail
/// kit::choices!(Until: LetGo = "Let go", TheEnd = "let Go");
/// const _: &[&str] = <Until as kit::describe::Choices>::NAMES;
/// ```
/// At an empty one:
/// ```compile_fail
/// kit::choices!(Until: LetGo = "", TheEnd = "The end");
/// const _: &[&str] = <Until as kit::describe::Choices>::NAMES;
/// ```
/// And at one with a space at either end:
/// ```compile_fail
/// kit::choices!(Until: LetGo = "Let go ", TheEnd = "The end");
/// const _: &[&str] = <Until as kit::describe::Choices>::NAMES;
/// ```
#[macro_export]
macro_rules! choices {
    ($choice:ident: $($name:ident $(= $words:literal)?),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $choice { $($name),+ }
        impl $crate::describe::Choices for $choice {
            const NAMES: &'static [&'static str] = $crate::describe::good_names(&[$($crate::__or!(stringify!($name) $(, $words)?)),+]);
            fn at(place: f32) -> Self {
                const ALL: &[$choice] = &[$($choice::$name),+];
                ALL[(place as usize).min(ALL.len() - 1)]
            }
        }
        impl $crate::AsNumber for $choice {
            fn number(self) -> f32 { self as usize as f32 }
        }
    };
    ($($wrong:tt)*) => { compile_error!("choices are written `choices!(Shape: Sine, Triangle, Saw);`"); };
}

/// Describes a node. Everything about it is made from this. `plan/node-files.md` says what each part means.
///
/// ```
/// # use kit::*;
/// # pub struct State<const V: usize>;
/// # impl<const V: usize> Node<V> for State<V> {
/// #     type Settings<'a> = Settings<'a, V>;
/// #     fn new(_: SampleRate) -> Self { State }
/// #     fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
/// # }
/// node! {
///     id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], gives: Sound,
///     settings: {
///         time:  Ms(0.1..500.0) fast = 100.0, "How long until it repeats.";
///         times: Count(1.0..8.0) = 3.0, "How many times it repeats.";
///     }
/// }
/// # assert_eq!(kit::describe::find("echo").unwrap().settings[1].start, 3.0);
/// ```
/// The build stops at a range that starts at 0 but is moved by doubling:
/// ```compile_fail
/// # use kit::*;
/// # pub struct State<const V: usize>;
/// # impl<const V: usize> Node<V> for State<V> {
/// #     type Settings<'a> = Settings<'a, V>;
/// #     fn new(_: SampleRate) -> Self { State }
/// #     fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
/// # }
/// node! {
///     id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], gives: Sound,
///     settings: {
///         time:  Ms(0.0..500.0) fast = 100.0, "How long until it repeats.";
///         times: Count(1.0..8.0) = 3.0, "How many times it repeats.";
///     }
/// }
/// ```
/// And at a `Count` that's `fast`:
/// ```compile_fail
/// # use kit::*;
/// # pub struct State<const V: usize>;
/// # impl<const V: usize> Node<V> for State<V> {
/// #     type Settings<'a> = Settings<'a, V>;
/// #     fn new(_: SampleRate) -> Self { State }
/// #     fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
/// # }
/// node! {
///     id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], gives: Sound,
///     settings: {
///         time:  Ms(0.1..500.0) fast = 100.0, "How long until it repeats.";
///         times: Count(1.0..8.0) fast = 3.0, "How many times it repeats.";
///     }
/// }
/// ```
/// And at a shown name that only says the id again:
/// ```compile_fail
/// # use kit::*;
/// # pub struct State<const V: usize>;
/// # impl<const V: usize> Node<V> for State<V> {
/// #     type Settings<'a> = Settings<'a, V>;
/// #     fn new(_: SampleRate) -> Self { State }
/// #     fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
/// # }
/// node! {
///     id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], gives: Sound,
///     settings: {
///         time:  Ms(0.1..500.0) fast = 100.0, "How long until it repeats.";
///         how_many as "How many": Count(1.0..8.0) = 3.0, "How many times it repeats.";
///     }
/// }
/// ```
/// And at an id that isn't all small letters, digits and `_`:
/// ```compile_fail
/// # use kit::*;
/// # pub struct State<const V: usize>;
/// # impl<const V: usize> Node<V> for State<V> {
/// #     type Settings<'a> = Settings<'a, V>;
/// #     fn new(_: SampleRate) -> Self { State }
/// #     fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
/// # }
/// node! {
///     id: "echo", name: "Echo", about: "Repeats the sound.", takes: [sound], gives: Sound,
///     settings: {
///         time:  Ms(0.1..500.0) fast = 100.0, "How long until it repeats.";
///         howMany: Count(1.0..8.0) = 3.0, "How many times it repeats.";
///     }
/// }
/// ```
#[macro_export]
macro_rules! node {
    (
        id: $id:literal, name: $name:literal, about: $about:literal, takes: [$($take:ident),* $(,)?],
        gives: $gives:ident $(($how:ident))?,
        $(runs: $runs:ident,)?
        $(delays: $delay:literal ms,)?
        $(late_on_purpose: $late:literal,)?
        $(only_sends: $only_sends:literal,)?
        $(holds_nodes: $holds_nodes:literal,)?
        settings: { $($set:ident $(as $shown:literal)?: $unit:ident $(($($range:tt)*))? $($fast:ident)? = $start:expr, $help:literal;)* } $(,)?
        $(list $list:ident: $list_help:literal {
            $($each:ident $(as $each_shown:literal)?: $each_unit:ident $(($($each_range:tt)*))? = $each_start:expr, $each_help:literal;)*
        } $(,)?)?
        $(shows: { $($show:ident: $show_unit:ident($($show_range:tt)*), $show_help:literal;)* } $(,)?)?
        $(test_with: { $($with:ident: $value:expr),* $(,)? } $(,)?)?
    ) => {
        /// Every setting, for one block.
        pub struct Settings<'a, const V: usize> {
            $(#[doc = $help] pub $set: $crate::__type!('a V $unit $(($($range)*))? $($fast)?),)*
            $(#[doc = $list_help] pub $list: $crate::Entries<'a, Entry<'a>>,)?
            _a: ::std::marker::PhantomData<&'a ()>,
        }

        $(
            /// One entry of the list.
            #[derive(Clone, Copy)]
            pub struct Entry<'a> {
                /// Stays the same while other entries come and go.
                #[allow(dead_code)]
                pub id: u32,
                $(#[doc = $each_help] pub $each: $crate::__entry_type!('a $each_unit $(($($each_range)*))?),)*
                _a: ::std::marker::PhantomData<&'a ()>,
            }

            impl<'a> From<&'a $crate::engine::Row<'a>> for Entry<'a> {
                #[allow(unused_mut, unused_variables)]
                fn from(row: &'a $crate::engine::Row<'a>) -> Self {
                    let mut values = row.values.iter();
                    Entry {
                        id: row.id,
                        $($each: $crate::__entry_read!(
                            $crate::describe::next(&mut values), $each_unit $(($($each_range)*))?
                        ),)*
                        _a: ::std::marker::PhantomData,
                    }
                }
            }
        )?

        $(
            /// What can be sent to the panel with `io.show`.
            #[allow(non_camel_case_types)]
            #[derive(Clone, Copy)]
            pub enum Shows { $(#[doc = $show_help] $show),* }
            impl $crate::engine::Shown for Shows {
                fn index(self) -> usize { self as usize }
            }
        )?

        impl<const V: usize> $crate::engine::Runner<V> for State<V> {
            #[allow(unused_mut, unused_variables)]
            fn play<'a>(
                &mut self,
                given: &'a [$crate::engine::Given<'a, V>],
                list: &'a [$crate::engine::Row<'a>],
                io: &mut $crate::Io<V>,
            ) {
                let mut given = given.iter();
                let set = Settings {
                    $($set: $crate::__read!(
                        $crate::describe::next(&mut given), $unit $(($($range)*))? $($fast)?
                    ),)*
                    $($list: $crate::engine::entries(list),)?
                    _a: ::std::marker::PhantomData,
                };
                $crate::Node::run(self, &set, io)
            }

            fn clear_voices(&mut self, which: $crate::Which<V>) {
                $crate::Node::clear(self, which)
            }
        }

        #[$crate::linkme::distributed_slice($crate::describe::NODES)]
        #[linkme(crate = $crate::linkme)]
        static DEF: $crate::describe::Def = {
            if !$crate::describe::good_id($id) {
                panic!(concat!("the id \"", $id, "\" can only have small letters, digits and _, and starts with a letter"));
            }
            let shows: &'static [$crate::describe::Setting] = &[$($(
                $crate::__setting!($show $show_unit($($show_range)*), ($($show_range)*).start, $show_help)
            ),*)?];
            $(if !$crate::describe::good_id(stringify!($list)) {
                panic!($crate::__bad_id!($list));
            })?
            if shows.len() > $crate::engine::SHOWS {
                panic!("a node can show 8 numbers at most");
            }
            $crate::describe::Def {
                id: $id,
                name: $name,
                about: $about,
                takes: &[$($crate::__takes!($take)),*],
                gives: $crate::__gives!($gives $($how)?),
                runs: $crate::__or!($crate::describe::Runs::Either $(, $crate::describe::Runs::$runs)?),
                delays: $crate::__or!(0.0 $(, $delay)?),
                late_on_purpose: $crate::__or!(false $(, $late)?),
                only_sends: $crate::__or!(false $(, $only_sends)?),
                holds_nodes: $crate::__or!(false $(, $holds_nodes)?),
                settings: &[$($crate::__setting!($set $unit $(($($range)*))? $($fast)?, $start, $help $(, $shown)?)),*],
                list: $crate::__or!(None $(, Some($crate::describe::List {
                    id: stringify!($list),
                    help: $list_help,
                    each: &[$($crate::__setting!($each $each_unit $(($($each_range)*))?, $each_start, $each_help $(, $each_shown)?)),*],
                }))?),
                shows,
                test_with: &[$($((stringify!($with), || $crate::AsNumber::number($value))),*)?],
                one: |rate| ::std::boxed::Box::new(<State<1> as $crate::Node<1>>::new(rate)),
                eight: $crate::__eight!($($runs)?),
                module: module_path!(),
            }
        };
    };
    ($($wrong:tt)*) => { $crate::__node_is_wrong!(@id $($wrong)*); };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __or {
    ($usual:expr) => {
        $usual
    };
    ($usual:expr, $given:expr) => {
        $given
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __eight {
    (Once) => {
        None
    };
    ($($either:ident)?) => {
        Some(|rate| ::std::boxed::Box::new(<State<8> as $crate::Node<8>>::new(rate)))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __takes {
    (sound) => {
        $crate::describe::Input::Sound
    };
    (trigger) => {
        $crate::describe::Input::Trigger
    };
    (notes) => {
        $crate::describe::Input::Notes
    };
    ($wrong:ident) => {
        compile_error!(concat!(
            "a node can't take `",
            stringify!($wrong),
            "`. `takes` has any of: sound, trigger, notes"
        ))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gives {
    (Sound) => {
        $crate::describe::Gives::Sound
    };
    (Control) => {
        $crate::describe::Gives::Control
    };
    (Control fast) => {
        $crate::describe::Gives::FastControl
    };
    ($($wrong:tt)*) => {
        compile_error!("a node gives one of: `Sound`, `Control`, `Control(fast)`")
    };
}

/// The type a node file sees for a setting.
#[doc(hidden)]
#[macro_export]
macro_rules! __type {
    ($a:lifetime $v:ident Choice($choice:ident)) => { $crate::Steps<$choice> };
    ($a:lifetime $v:ident Switch) => { $crate::Switch<$v> };
    ($a:lifetime $v:ident Sample) => { Option<&$a $crate::Audio> };
    ($a:lifetime $v:ident $unit:ident($($range:tt)*)) => { $crate::Value<$v> };
    ($a:lifetime $v:ident $unit:ident($($range:tt)*) fast) => { $crate::Fast<$v> };
    ($($wrong:tt)*) => { () }; // `__setting!` says what's wrong
}

#[doc(hidden)]
#[macro_export]
macro_rules! __read {
    ($given:expr, Choice($choice:ident)) => {
        $given.steps(<$choice as $crate::describe::Choices>::at)
    };
    ($given:expr, Switch) => {
        $given.switch()
    };
    ($given:expr, Sample) => {
        $given.sample
    };
    ($given:expr, Count($($range:tt)*)) => {
        $given.whole()
    };
    ($given:expr, Pitch($($range:tt)*)) => {
        $given.whole()
    };
    ($given:expr, $unit:ident($($range:tt)*)) => {
        $given.number()
    };
    ($given:expr, $unit:ident($($range:tt)*) fast) => {
        $given.fast()
    };
    ($($wrong:tt)*) => {
        ()
    };
}

/// The same two for a value in a list.
#[doc(hidden)]
#[macro_export]
macro_rules! __entry_type {
    ($a:lifetime Choice($choice:ident)) => { $choice };
    ($a:lifetime Switch) => { bool };
    ($a:lifetime Sample) => { Option<&$a $crate::Audio> };
    ($a:lifetime Text) => { &$a str };
    ($a:lifetime $unit:ident($($range:tt)*)) => { f32 };
    ($($wrong:tt)*) => { () };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __entry_read {
    ($cell:expr, Choice($choice:ident)) => {
        <$choice as $crate::describe::Choices>::at($cell.number())
    };
    ($cell:expr, Switch) => {
        $cell.number() > 0.5
    };
    ($cell:expr, Sample) => {
        $cell.sample()
    };
    ($cell:expr, Text) => {
        $cell.text()
    };
    ($cell:expr, Level($range:expr)) => {
        $crate::engine::multiplier($crate::Wide([$cell.number()]), ($range).start).0[0]
    };
    ($cell:expr, $unit:ident($($range:tt)*)) => {
        $cell.number()
    };
    ($($wrong:tt)*) => {
        ()
    };
}
