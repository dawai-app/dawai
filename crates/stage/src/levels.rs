//! How loud a source begins, by its `level` in dB. Agents and the window both read it here.
//! And what it becomes when another source comes in its place.
use song::{Hold, Id, Kind, Records, Refusal, SongDraft, Step, Value};

pub const SAW: f64 = -14.5;
pub const TONE: f64 = -16.0;
pub const FM: f64 = -17.0;
pub const PLUCK: f64 = -3.5;
pub const KICK: f64 = -6.0;
pub const METAL_NOISE: f64 = -1.6;
pub const NOISE: f64 = -10.3;
/// Of whatever plays a recording, and of a source that nobody has tuned yet.
pub const RECORDING: f64 = -9.0;

/// Where these begin when they're added by hand beside another source: lower than on a track by themselves.
/// As loud as the first, a second saw on the same note is a hair over 6 dB more.
pub const SAW_BESIDE: f64 = -15.0;
pub const KICK_BESIDE: f64 = -15.0;
pub const METAL_NOISE_BESIDE: f64 = -5.5;
pub const NOISE_BESIDE: f64 = -19.0;

/// So much lower than on a new track, in place of another sound. Nobody has measured the old one, the song may be playing, and
/// the track can have chords or a level turned up for something quiet.
pub const LOWER_INSTEAD: f64 = 6.0;

/// Where the source `is` begins in place of another sound.
pub fn instead(is: &str) -> f64 {
    listed(is).unwrap_or(RECORDING) - LOWER_INSTEAD
}

/// Where the source `is` begins on a new track, if it's one that has been tuned.
pub fn listed(is: &str) -> Option<f64> {
    Some(match is {
        "saw" => SAW,
        "tone" => TONE,
        "fm" => FM,
        "pluck" => PLUCK,
        "kick" => KICK,
        "metal_noise" => METAL_NOISE,
        "noise" => NOISE,
        _ => return None,
    })
}

/// Where the source `is` begins when it's added by hand.
fn by_hand(is: &str) -> Option<f64> {
    match is {
        "saw" => Some(SAW_BESIDE),
        "kick" => Some(KICK_BESIDE),
        "metal_noise" => Some(METAL_NOISE_BESIDE),
        "noise" => Some(NOISE_BESIDE),
        // Its own start is 9 dB louder.
        "sampler" => Some(RECORDING),
        _ => listed(is),
    }
}

/// How loud each source that's [`listed`] is, in LUFS, less its level in dB: one note, measured. The levels
/// there keep the peaks low, so a Pluck and Metal noise, which are mostly peak, are 11 dB quieter than the others.
/// Noise is as it is in a box that doesn't make it fall.
const HOW_LOUD: [(&str, f64); 7] = [
    ("saw", -3.5),
    ("tone", -2.0),
    ("fm", -1.0),
    ("pluck", -25.1),
    ("kick", -13.2),
    ("metal_noise", -28.1),
    ("noise", 0.4),
];

/// What a source's `level` becomes when it's another, and by how much that's up from what was there.
pub struct Level {
    by: f64,
    to: f64,
    low: f64,
    high: f64,
    /// Between two that are [`listed`], their own levels there: the old one's and the new one's.
    own: Option<(f64, f64)>,
}

impl Level {
    /// When `is` comes in the place of `was`, which the node still is in `records`. Nothing for what isn't a source with a level.
    pub fn of(records: &Records, node: Id, was: &str, is: &str) -> Option<Level> {
        let level_of = |is: &str| {
            let info = records.nodes().get(is)?;
            let level = info.settings.iter().find(|setting| setting.id == "level")?;
            let Hold::Number { low, high } = level.holds else {
                return None;
            };
            let start = level.start.as_ref().and_then(Value::number)?;
            (info.gives_sound && !info.takes_sound()).then_some((start, low, high))
        };
        let (start, low, high) = level_of(is)?;
        let set = records.value(node, "set.level");
        let set = set.and_then(|level| level.number());
        let there = set.or_else(|| level_of(was).map(|(start, ..)| start))?;
        let how_loud = |is: &str| {
            HOW_LOUD
                .iter()
                .find(|(id, _)| *id == is)
                .map(|(_, over)| *over)
        };
        let own = listed(was).zip(listed(is));
        let to = match (own, how_loud(was).zip(how_loud(is))) {
            // As loud as the old one was. But never above its own level, or one that's mostly peak would clip. That limit
            // doesn't move with the old one's level, so changing back and forth doesn't end quieter each time.
            (Some((_, limit)), Some((old, new))) => (there + (old - new)).min(limit),
            // Nobody has measured one of the two, so it's never louder than the number that was there.
            _ => there.min(by_hand(is).unwrap_or(start)),
        };
        // The curves move by what was worked out, before the number stops at the bottom of its range: a level stored as off,
        // with a curve that raises it, would otherwise leave the curve as loud as the old one's numbers.
        let by = to - there;
        let to = to.clamp(low, high);
        Some(Level {
            by,
            to,
            low,
            high,
            own,
        })
    }

    /// Sets it, and moves the points of the level's curves by as much, or they'd be as far off as the number.
    /// Gives how many points it moved.
    pub fn put(&self, draft: &mut SongDraft, node: Id) -> Result<usize, Refusal> {
        let records = draft.records();
        let curves = records.naming_of(node, Kind::Curve);
        let of_level = curves.filter(|curve| {
            let setting = records.value(*curve, "setting");
            setting.as_ref().and_then(Value::text) == Some("level")
        });
        let points: Vec<(Id, f64)> = of_level
            .flat_map(|curve| records.naming_of(curve, Kind::Point))
            .filter_map(|point| Some((point, records.value(point, "value")?.number()?)))
            .collect();
        let mut moved = 0;
        for (point, was) in points {
            let mut value = (was + self.by).clamp(self.low, self.high);
            // Nor does a curve end above the new one's own level, unless it was past the old one's.
            if let Some((old, new)) = self.own
                && was <= old
            {
                value = value.min(new);
            }
            if value != was {
                draft.step(Step::set(point, "value", value))?;
                moved += 1;
            }
        }
        draft.step(Step::set(node, "set.level", self.to))?;
        Ok(moved)
    }
}
