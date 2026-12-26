//! A macro on the tempo. It's a connection to whoever makes it, but no cable in the song: how far it goes is `tempo` on the macro.
use super::connect::{Make, Work, already, no_tap};
use crate::look::values::Reading;
use crate::tempo::{NAME, adds};
use crate::{Refusal, about};
use song::{Id, Kind, Record, Value};

pub const FIELD: &str = "tempo";
/// As far as the song takes it.
const MOST: f64 = stage::TEMPOS.1 - stage::TEMPOS.0;

/// How far this one moves the tempo, if it does.
pub fn is_on(reading: &Reading, from: Id) -> Option<f64> {
    reading.song.get(from)?.get(FIELD)?.number()
}

pub fn connect(
    reading: &Reading,
    from: Id,
    by: Option<&str>,
    tap: Option<&str>,
) -> Result<Work, Refusal> {
    let name = reading.names.name(from);
    let owner = reading.song.get(from).and_then(Record::owner);
    let is_macro = about::info(reading.song, from).is_some_and(|info| info.knob.is_some());
    if !is_macro || owner != Some(Id::SONG) {
        let wrong =
            format!("{name} can't move the tempo. Only a macro can, never an LFO or a sound");
        let fix = "Add a macro and connect that, or move the tempo with `cue`: {\"ramp\": \"song.tempo\", \"to\": 96, \"over\": \"8 bars\"}";
        return Err(Refusal::new(wrong, fix));
    }
    no_tap(tap)?;
    let fix = "Use \"by\": \"-20 bpm\"";
    let Some(by) = by else {
        let wrong = format!("\"connect\" needs \"by\" here: how far {name} moves the tempo");
        return Err(Refusal::new(wrong, fix));
    };
    let number = by.trim().to_lowercase().replace('\u{2212}', "-");
    let number = number.strip_suffix("bpm").unwrap_or(&number).trim();
    let amount = match number.parse::<f64>() {
        // Never -0.
        Ok(amount) if amount.abs() <= MOST => amount + 0.0,
        Ok(amount) if amount.is_finite() => {
            let wrong = format!("\"{by}\" is too far for the tempo");
            let fix = format!("Use -{MOST} to {MOST} bpm");
            return Err(Refusal::new(wrong, fix));
        }
        _ => {
            let wrong = format!("\"{by}\" can't be how far the tempo moves");
            return Err(Refusal::new(wrong, fix));
        }
    };
    let was = is_on(reading, from);
    if was == Some(amount) {
        return Ok(already(&name, NAME));
    }
    let mut says = match was {
        None => format!("Connected {name} to {NAME}, {} at full", adds(amount)),
        Some(was) => format!(
            "{name} moves {NAME} {} at full. It was {}",
            adds(amount),
            adds(was)
        ),
    };
    says.push_str(match moves_by_itself(reading, from) {
        (false, false) => ". The tempo follows when it's next turned",
        (true, false) => {
            ". Only a turn or a ramp of it moves the tempo, and its automation doesn't"
        }
        (false, true) => ". Only a turn or a ramp of it moves the tempo, and its player doesn't",
        (true, true) => {
            ". Only a turn or a ramp of it moves the tempo, and its automation and its player don't"
        }
    });
    Ok(Work::Steps(
        vec![Make::Set(from, FIELD, amount.into())],
        says,
    ))
}

/// Whether it has automation, and a player.
fn moves_by_itself(reading: &Reading, from: Id) -> (bool, bool) {
    let knob = reading.names.knob(from).unwrap_or_default();
    let mut players = reading.song.naming_of(from, Kind::Player);
    let is_on_it = |player: Id| {
        reading
            .song
            .value(player, "on")
            .as_ref()
            .and_then(Value::id)
    };
    (
        reading.curves(from, knob).next().is_some(),
        players.any(|player| is_on_it(player) == Some(from)),
    )
}
