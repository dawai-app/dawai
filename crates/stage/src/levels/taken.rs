//! Where nothing could be measured: whether effects in an old sound's Notes boxes took some of it away, such as a Filter. Their
//! settings don't say how much.
use super::{cables_to, is};
use song::{Id, Kind, Records, Value};

/// So many dB it counts as: rather too quiet than too loud.
pub(super) const NOT_MEASURED: f64 = 12.0;

/// What these do is counted from their settings, in `held_back`.
const TOLD: [&str; 2] = ["level", "drive"];

/// The Filters in the ready-made sounds that come from a file: name, kind, cutoff and resonance. They're part of how those
/// sound, so they don't count until somebody moves them. When one changes in `sounds/`, change it here too.
const IN_FILES: [(&str, &str, f64, f64); 4] = [
    ("Highs", "High", 1500.0, 10.0),
    ("Hat highs", "High", 7000.0, 10.0),
    ("Open hat highs", "High", 7000.0, 10.0),
    ("Band", "Band", 1600.0, 20.0),
];

/// Whether it's a [file's own Filter](IN_FILES), and as it came.
fn is_as_it_came(records: &Records, effect: Id) -> bool {
    let value = |field| records.value(effect, field);
    let number = |field| value(field).and_then(|value| value.number());
    let kind = value("set.kind");
    let kind = kind.as_ref().and_then(Value::text);
    let is_one = IN_FILES.iter().any(|(name, its, cutoff, resonance)| {
        records.name(effect) == Some(*name)
            && kind == Some(*its)
            && number("set.cutoff") == Some(*cutoff)
            && number("set.resonance") == Some(*resonance)
    });
    let moved = ["cutoff", "resonance", "kind"];
    let is_moved = [Kind::Curve, Kind::Player]
        .into_iter()
        .any(|kind| records.naming_of(effect, kind).next().is_some())
        || moved
            .iter()
            .any(|setting| !cables_to(records, effect, setting).is_empty());
    is_one && !is_moved
}

/// The effects that all sound of this source goes through in its box, and that don't tell what they take away.
pub(super) fn untold_of(records: &Records, source: Id) -> Vec<Id> {
    let mut all = song::goes_through_in_its_box(records, source);
    all.retain(|id| {
        let is_told = is(records, *id).is_none_or(|is| TOLD.contains(&&*is));
        !is_told && !is_as_it_came(records, *id)
    });
    all
}
