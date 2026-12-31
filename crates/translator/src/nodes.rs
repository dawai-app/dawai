//! Which nodes exist, for the song.
use kit::describe::{self, Def, Gives, Input, Moves, Runs, Unit};
use song::{Hold, List, NodeInfo, Nodes, Scale, Setting, TrackNodes, Value, Written};
use std::sync::Arc;

/// Where the voices of a Notes box leave. It's the box's one input.
pub(crate) const VOICES_LEAVE: &str = "out";
pub(crate) const SOUND: &str = "sound";
pub(crate) const TRIGGER: &str = "trigger";

/// The one node that's for the whole song and never on a track.
pub const MACRO: &str = "macro";
const MACROS_KNOB: &str = "value";

/// What every track has.
pub(crate) const TRACK: TrackNodes = TrackNodes {
    arrives: "in",
    mute: "mute",
    level: "level",
    leaves: "out",
};

/// Every node in the program, as the song needs to know them, and which of them every track and a new song's final mix
/// have. Panics if those aren't there: whoever builds a program or a test says `use nodes as _;` once.
pub fn nodes() -> Arc<Nodes> {
    let all = describe::nodes().into_iter().map(info).collect();
    let nodes = Nodes::new(all).with_track(TRACK);
    Arc::new(nodes.with_final_mix("limiter", "Limiter", "push"))
}

fn info(def: &'static Def) -> NodeInfo {
    // Sound comes first: that's where a track's own nodes are joined up.
    let takes = [(Input::Sound, SOUND), (Input::Trigger, TRIGGER)];
    let inputs = if def.holds_nodes {
        vec![VOICES_LEAVE]
    } else {
        let taken = takes.into_iter().filter(|(input, _)| def.takes(*input));
        taken.map(|(_, name)| name).collect()
    };
    let list = |list: &'static describe::List| List {
        id: list.id,
        values: list.each.iter().map(setting).collect(),
    };
    NodeInfo {
        id: def.id,
        holds_nodes: def.holds_nodes,
        only_sends_on: def.only_sends,
        late_on_purpose: def.late_on_purpose,
        delays: def.delays.into(),
        runs_once: def.runs == Runs::Once,
        plays_notes: def.takes(Input::Notes),
        gives_sound: def.gives == Gives::Sound,
        knob: (def.id == MACRO).then_some(MACROS_KNOB),
        inputs,
        settings: def.settings.iter().map(setting).collect(),
        lists: def.list.iter().map(list).collect(),
        shows: def.shows.iter().map(setting).collect(),
    }
}

fn setting(s: &'static describe::Setting) -> Setting {
    let [low, high] = [s.lowest, s.highest].map(f64::from);
    let number = Hold::Number { low, high };
    let whole = Hold::Whole {
        low: low as i64,
        high: high as i64,
    };
    let (holds, start) = match s.unit {
        Unit::Count | Unit::Pitch => (whole, Some(Value::Whole(s.start as i64))),
        Unit::Choice => {
            let start = s.choices.get(s.start as usize);
            (
                Hold::Choice(s.choices),
                start.map(|name| Value::from(*name)),
            )
        }
        Unit::Switch => (Hold::Switch, Some(Value::Switch(s.start > 0.5))),
        Unit::Sample => (Hold::Recording, None),
        Unit::Text => {
            let line = Hold::Text {
                longest: 200,
                lines: false,
            };
            (line, Some(Value::from("")))
        }
        _ => (number, Some(Value::Number(s.start.into()))),
    };
    Setting {
        id: s.id,
        shown: s.shown,
        holds,
        scale: match s.unit.moves() {
            Moves::BySemitones | Moves::ByTimes => Scale::ByTimes,
            Moves::Evenly => Scale::Evenly,
            Moves::Never => Scale::Never,
        },
        start,
        unit: s.unit.word(),
        fast: s.fast,
        amount: amount(s),
        written: Written::new(|x| s.written(x as f32)).and_read(|text| s.read(text)),
        amount_written: Written::new(|x| s.amount_written(x as f32).unwrap_or_default())
            .and_read(|text| s.read_amount(text)),
    }
}

/// How far a cable may move it: from one end of its range to the other, either way. So when a range grows, every amount
/// in an old song still fits.
fn amount(s: &describe::Setting) -> Option<Hold> {
    let [low, high] = [s.lowest, s.highest].map(f64::from);
    let most = match s.unit.moves() {
        Moves::Never => return None,
        Moves::BySemitones => outward(12.0 * (high / low).log2()),
        Moves::Evenly => outward(high - low),
        Moves::ByTimes => {
            let times = high / low;
            let down = 10f64.powi(5 - (1.0 / times).log10().floor() as i32);
            return Some(Hold::Number {
                low: (down / times).floor() / down,
                high: outward(times),
            });
        }
    };
    Some(Hold::Number {
        low: -most,
        high: most,
    })
}

/// Up to six digits, as the song keeps numbers, so that the end itself is always allowed.
fn outward(x: f64) -> f64 {
    let digits = 10f64.powi(5 - x.log10().floor() as i32);
    (x * digits).ceil() / digits
}
