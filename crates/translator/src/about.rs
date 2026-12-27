//! What every node says about itself, in words, for whoever may not use the kit. It's all made from the nodes'
//! descriptions, so a new node turns up by itself. Only those that nobody adds to a track are told by their names.
use crate::nodes::{MACRO, TRACK};
use kit::describe::{self, Def, Gives, Input, Runs, Setting, Unit};

/// One node, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub id: &'static str,
    pub name: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    pub sort: Sort,
    pub takes_notes: bool,
    /// Other nodes go inside it.
    pub holds_nodes: bool,
    /// It can't go in a node that holds nodes.
    pub runs_once: bool,
    /// Sound from anywhere can be connected to it, to say when it acts.
    pub has_trigger: bool,
    pub added: Added,
    pub settings: Vec<AboutSetting>,
    pub list: Option<AboutList>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Makes sound by itself.
    Source,
    /// Changes the sound that goes through it.
    Effect,
    /// Moves settings.
    Control,
}

/// How one comes to be in a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    ByAnyone,
    /// Every track has one from the start, and never another.
    WithItsTrack,
    /// A macro: it's for the whole song, and on no track.
    ToTheSong,
    /// It only sends sound on, so it comes and goes with where that goes.
    WithASend,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutSetting {
    pub id: &'static str,
    /// What a person sees in the window, if that isn't the id in words.
    pub shown: Option<&'static str>,
    /// What it can be: `20 Hz to 20 kHz`, `Low, Band or High`.
    pub range: String,
    /// What it is until it's set: `Starts at 1 kHz`.
    pub start: String,
    pub help: &'static str,
    /// What it can be set to, if that's one of a few: `Low`, `Band`.
    pub choices: &'static [&'static str],
    /// A sound can move it, and not only a control.
    pub fast: bool,
}

/// A setting that's a list, and what each entry has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutList {
    pub id: &'static str,
    pub help: &'static str,
    pub each: Vec<AboutSetting>,
}

/// Every node in the program, by id.
pub fn about_nodes() -> Vec<About> {
    describe::nodes().into_iter().map(about).collect()
}

fn about(def: &'static Def) -> About {
    let sort = match def.gives {
        Gives::Control | Gives::FastControl => Sort::Control,
        Gives::Sound if def.takes(Input::Sound) => Sort::Effect,
        Gives::Sound => Sort::Source,
    };
    // A track can have more than one level, but not more of these.
    let added = if [TRACK.arrives, TRACK.mute, TRACK.leaves].contains(&def.id) {
        Added::WithItsTrack
    } else if def.id == MACRO {
        Added::ToTheSong
    } else if def.only_sends {
        Added::WithASend
    } else {
        Added::ByAnyone
    };
    About {
        id: def.id,
        name: def.name,
        about: def.about,
        sort,
        takes_notes: def.takes(Input::Notes),
        holds_nodes: def.holds_nodes,
        runs_once: def.runs == Runs::Once,
        has_trigger: def.takes(Input::Trigger),
        added,
        settings: def.settings.iter().map(setting).collect(),
        list: def.list.as_ref().map(|list| AboutList {
            id: list.id,
            help: list.help,
            each: list.each.iter().map(setting).collect(),
        }),
    }
}

fn setting(s: &'static Setting) -> AboutSetting {
    let start = s.written(s.start);
    let starts_at = match start.as_str() {
        "off" => "Starts off".into(),
        start => format!("Starts at {start}"),
    };
    let (range, start) = match s.unit {
        Unit::Sample => ("a sample in the song".into(), "Starts with none".into()),
        Unit::Text => ("words".into(), "Starts empty".into()),
        Unit::Switch => {
            let start = if s.start > 0.5 { "on" } else { "off" };
            ("on or off".into(), format!("Starts {start}"))
        }
        Unit::Choice => (either(s.choices), format!("Starts at {start}")),
        _ => {
            let range = format!("{} to {}", s.written(s.lowest), s.written(s.highest));
            (range, starts_at)
        }
    };
    AboutSetting {
        id: s.id,
        shown: s.shown,
        range,
        start,
        help: s.help,
        choices: s.choices,
        fast: s.fast,
    }
}

/// `Low, Band or High`.
fn either(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [one] => one.to_string(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn number(unit: Unit, lowest: f32, highest: f32, start: f32) -> Setting {
        Setting {
            id: "it",
            shown: None,
            unit,
            lowest,
            highest,
            start,
            choices: &[],
            fast: false,
            help: "Help.",
        }
    }

    #[test]
    fn every_unit_is_put_in_words() {
        const CHOICE: Setting = Setting {
            choices: &["Low", "Band", "High"],
            ..number(Unit::Choice, 0.0, 2.0, 1.0)
        };
        for (s, range, start) in [
            (
                &const { number(Unit::Hz, 20.0, 20_000.0, 1_000.0) },
                "20 Hz to 20 kHz",
                "Starts at 1 kHz",
            ),
            (
                &const { number(Unit::Semitones, -48.0, 48.0, 0.0) },
                "-48 st to +48 st",
                "Starts at 0 st",
            ),
            (
                &const { number(Unit::Level, -60.0, 6.0, -6.0) },
                "off to 6 dB",
                "Starts at -6 dB",
            ),
            (
                &const { number(Unit::Level, -60.0, 6.0, -60.0) },
                "off to 6 dB",
                "Starts off",
            ),
            (
                &const { number(Unit::Db, -24.0, 24.0, 0.0) },
                "-24 dB to 24 dB",
                "Starts at 0 dB",
            ),
            (
                &const { number(Unit::Percent, 0.0, 100.0, 10.0) },
                "0 % to 100 %",
                "Starts at 10 %",
            ),
            (
                &const { number(Unit::Ms, 1.0, 5_000.0, 120.0) },
                "1 ms to 5 s",
                "Starts at 120 ms",
            ),
            (
                &const { number(Unit::Beats, 0.25, 16.0, 1.0) },
                "0.25 beats to 16 beats",
                "Starts at 1 beat",
            ),
            (
                &const { number(Unit::Ratio, 1.0, 20.0, 4.0) },
                "1:1 to 20:1",
                "Starts at 4:1",
            ),
            (
                &const { number(Unit::Pitch, 0.0, 127.0, 60.0) },
                "C-1 to G9",
                "Starts at C4",
            ),
            (
                &const { number(Unit::Count, 1.0, 16.0, 8.0) },
                "1 to 16",
                "Starts at 8",
            ),
            (
                &const { number(Unit::Switch, 0.0, 1.0, 1.0) },
                "on or off",
                "Starts on",
            ),
            (
                &const { number(Unit::Sample, 0.0, 0.0, 0.0) },
                "a sample in the song",
                "Starts with none",
            ),
            (
                &const { number(Unit::Text, 0.0, 0.0, 0.0) },
                "words",
                "Starts empty",
            ),
            (&CHOICE, "Low, Band or High", "Starts at Band"),
        ] {
            let about = setting(s);
            assert_eq!((about.range.as_str(), about.start.as_str()), (range, start));
        }
    }
}
