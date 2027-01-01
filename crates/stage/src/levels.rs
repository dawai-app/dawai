//! How loud a source begins, by its `level` in dB. Agents and the window both read it here.
//! And what it becomes when another source comes in its place, or when it comes to another track in its box.
//! A ready-made sound of several sources keeps their balance, and is turned down as a whole: see [`Old::turns_down`].
mod heard;
mod rack;
mod taken;

pub(crate) use heard::Heard;
pub use rack::{room, turned_down};
use song::{Hold, Id, Kind, Records, Refusal, SongDraft, Step, Value};
use taken::untold_of;
pub use taken::{MOST_TAKEN, Measured, Measuring, NOT_MEASURED, Tells, reacts_to_loudness, untold};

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

/// The highest level of each source in the ready-made sounds that come from a file, by what it is and its name there.
/// When a level or its cable changes in `sounds/`, change it here too.
const IN_FILES: [(&str, &str, f64); 8] = [
    ("tone", "Skin", -13.0),
    ("noise", "Wires", -15.0),
    ("noise", "Hand 1", -3.0),
    ("noise", "Hand 2", -1.0),
    ("noise", "Hand 3", 1.0),
    ("noise", "Room", -13.0),
    ("noise", "Hat hiss", -16.0),
    ("noise", "Open hat hiss", -22.0),
];

/// The level that the source `node`, which is an `is`, has when nobody has turned it up or down.
fn untouched(records: &Records, node: Id, is: &str) -> f64 {
    let name = records.name(node);
    let mut all = IN_FILES.iter();
    let in_file = all.find(|(kind, called, _)| *kind == is && Some(*called) == name);
    let level = in_file.map(|(.., level)| *level);
    level.or_else(|| listed(is)).unwrap_or(RECORDING)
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

/// The settings of effects that make a sound quieter by as many dB as they're below their start. They act on all of it. A Drive's
/// level starts at -9 dB because its `amount` starts at 12: with less of that, it's quieter too. That's rather too much than too little.
const QUIETER: [(&str, &str); 3] = [("level", "level"), ("drive", "level"), ("drive", "amount")];

/// So many dB past the top of a level's range still count, though nobody heard them. A swap leaves them there: a Noise at the level
/// it's added with gets to 3.5 dB past the top as a Metal noise, and without them it'd come back quieter than it was.
const STILL_COUNTS: f64 = 4.0;

/// What's lifted by a knob that's only partly up needn't get below this much above the bottom of a level's range, where it's hardly
/// heard. To get lower, a low knob would lose all of its lift, and turning it up would give nothing any more.
const HARDLY_HEARD: f64 = 10.0;

fn how_loud(is: &str) -> Option<f64> {
    let mut all = HOW_LOUD.iter();
    all.find(|(id, _)| *id == is).map(|(_, over)| *over)
}

/// Where the `level` of this source starts, and the ends of its range. Nothing for what isn't a source with a level.
fn level_of(records: &Records, is: &str) -> Option<(f64, f64, f64)> {
    let info = records.nodes().get(is)?;
    let level = info.setting("level")?;
    let Hold::Number { low, high } = level.holds else {
        return None;
    };
    let start = level.start.as_ref().and_then(Value::number)?;
    (info.gives_sound && !info.takes_sound()).then_some((start, low, high))
}

/// The points of all curves on its level, also of those in clips.
fn points_of_level(records: &Records, node: Id) -> Vec<(Id, f64)> {
    numbers_of(records, node, "level")
}

fn numbers_of(records: &Records, node: Id, setting: &str) -> Vec<(Id, f64)> {
    let points = points_of(records, node, setting).into_iter();
    let numbers = points.filter_map(|(point, value)| Some((point, value.number()?)));
    numbers.collect()
}

fn points_of(records: &Records, node: Id, setting: &str) -> Vec<(Id, Value)> {
    let curves = records.naming_of(node, Kind::Curve);
    let of_it = curves.filter(|curve| {
        let of = records.value(*curve, "setting");
        of.as_ref().and_then(Value::text) == Some(setting)
    });
    of_it
        .flat_map(|curve| records.naming_of(curve, Kind::Point))
        .filter_map(|point| Some((point, records.value(point, "value")?)))
        .collect()
}

/// What a source's `level` becomes when it's another, and by how much that's up from what was there.
pub struct Level {
    /// The old one's level.
    there: f64,
    by: f64,
    /// By how much it may be up where something lifts it, so that it's as loud as the old one.
    as_loud: f64,
    to: f64,
    low: f64,
    high: f64,
    /// Between two that are [`listed`], their own levels there: the old one's and the new one's.
    own: Option<(f64, f64)>,
}

impl Level {
    /// When `is` comes in the place of `was`, which the node still is in `records`. Nothing for what isn't a source with a level.
    pub fn of(records: &Records, node: Id, was: &str, is: &str) -> Option<Level> {
        let (start, low, high) = level_of(records, is)?;
        let set = records.value(node, "set.level");
        let set = set.and_then(|level| level.number());
        let there = set.or_else(|| level_of(records, was).map(|(start, ..)| start))?;
        let own = listed(was).zip(listed(is));
        let measured = how_loud(was).zip(how_loud(is));
        let to = match (own, measured) {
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
            there,
            by,
            as_loud: measured.map_or(by, |(old, new)| old - new),
            to,
            low,
            high,
            own,
        })
    }

    /// Sets it, and moves the points of the level's curves by as much, or they'd be as far off as the number. What the bottom of
    /// the range doesn't let it go down by, what lifts it goes down by: a level can be stored as off, with an envelope that
    /// lifts it.
    pub fn put(&self, draft: &mut SongDraft, node: Id) -> Result<Moved, Refusal> {
        let points = points_of_level(draft.records(), node);
        let mut moved = 0;
        // A curve in the arrangement covers the number all along, so that isn't heard.
        let covered = is_covered(draft.records(), node);
        let (mut was_top, mut top) = match covered {
            true => (f64::NEG_INFINITY, f64::NEG_INFINITY),
            false => (self.there, self.to),
        };
        for (point, was) in points {
            let mut value = (was + self.by).clamp(self.low, self.high);
            // Nor does a curve end above the new one's own level, unless it was past the old one's.
            if let Some((old, new)) = self.own
                && was <= old
            {
                value = value.min(new);
            }
            was_top = was_top.max(was);
            top = top.max(value);
            if value != was {
                draft.step(Step::set(point, "value", value))?;
                moved += 1;
            }
        }
        let all_lifts = |records: &Records| -> f64 {
            let all = cables_to_level(records, node).into_iter();
            all.map(|(cable, amount)| lifts(records, cable, amount))
                .sum()
        };
        let lifted = all_lifts(draft.records());
        let (tops, range) = ((was_top, top), (self.low, self.high));
        let less = lifted_less(draft.records(), node, tops, self.as_loud, Some(range));
        let less_lift = !less.is_empty();
        less.into_iter().try_for_each(|step| draft.step(step))?;
        // Without its curve the number is heard, and what lifts it was only made smaller for the curve. So it goes down by the rest.
        let most = (self.there + lifted).min(self.high + STILL_COUNTS) + self.as_loud;
        let to = match covered && most < self.high {
            true => self.to.min(most - all_lifts(draft.records())).max(self.low),
            false => self.to,
        };
        draft.step(Step::set(node, "set.level", to))?;
        Ok(Moved {
            points: moved,
            less_lift,
        })
    }
}

/// What moved with a source's level.
pub struct Moved {
    /// How many points of its curves.
    pub points: usize,
    /// Whether what lifts it lifts it less now.
    pub less_lift: bool,
}

/// The most that a Notes box whose notes die away takes off what's in it, in LU. That's one with a sustain of 0.
const DIES_AWAY: f64 = 11.0;

/// How loud a track's whole instrument was, for what comes in its place.
pub struct Old {
    /// The loudest of its sources that are in [`HOW_LOUD`], in LUFS.
    loud: Option<f64>,
    /// The highest level of all its sources, in dB.
    number: Option<f64>,
    /// How far below its [`untouched`] level the least lowered of its sources is, in dB. Below 0 when that one was turned up.
    turned_down: Option<f64>,
    /// Effects took away some of it, and nobody measured how much.
    is_a_guess: bool,
}

impl Old {
    /// Read it before the old instrument goes. Only what can be heard counts. `measured`: what [`untold`] effects took away. It
    /// only counts for the sources that go through them, and as [`NOT_MEASURED`] says without it.
    pub fn of(records: &Records, track: Id, measured: Option<&Measured>) -> Old {
        let untold = untold(records, track);
        let by = measured.filter(|its| its.of == untold);
        let by = by.and_then(|its| its.by);
        let taken = by.unwrap_or(NOT_MEASURED).clamp(0.0, MOST_TAKEN);
        let heard = song::heard_sources(records, track).into_iter();
        let heard = heard.filter_map(|node| {
            let is = records.get(node)?.get("is")?.text()?;
            let set = highest_level(records, node, is)?;
            let taken = match untold_of(records, node).is_empty() {
                true => 0.0,
                false => taken,
            };
            let level = set - held_back(records, node)? - taken;
            let loud = how_loud(is).map(|over| level + over - fall(records, node, is));
            let down = untouched(records, node, is) - level;
            Some((level, loud, down))
        });
        let heard: Vec<(f64, Option<f64>, f64)> = heard.collect();
        Old {
            loud: heard
                .iter()
                .filter_map(|(_, loud, _)| *loud)
                .reduce(f64::max),
            number: heard.iter().map(|(level, ..)| *level).reduce(f64::max),
            turned_down: heard.iter().map(|(.., down)| *down).reduce(f64::min),
            is_a_guess: by.is_none() && !untold.is_empty(),
        }
    }

    /// Whether effects took away some of it that nobody measured, so what comes may be quieter than it was.
    pub fn is_a_guess(&self) -> bool {
        self.is_a_guess
    }

    /// Where the source `node`, which is an `is`, begins in the old one's place: no louder than that was, and never above
    /// [`instead`]. `records` have it already, in its box if it has one.
    pub fn begins(&self, records: &Records, node: Id, is: &str) -> f64 {
        let most = instead(is);
        let as_loud = match how_loud(is).zip(self.loud) {
            Some((over, old)) => old - (over - fall(records, node, is)),
            // Nobody has measured one of the two, so only their numbers can be compared.
            None => self.number.unwrap_or(most),
        };
        // In whole tenths, because agents are shown it. Down, so it's never louder, but one that's a hair under a tenth is that tenth.
        let begins = (as_loud.min(most) * 10.0 + 1e-6).floor() / 10.0;
        level_of(records, is).map_or(begins, |(_, low, high)| begins.clamp(low, high))
    }

    /// Turns down all sources of a sound that has just come in the old one's place, by as much as the old one was turned down.
    /// But never to below how loud that was, or going to a plain Saw and back would end quieter each time.
    /// Gives by how many dB. At 0 it changes nothing.
    pub fn turns_down(&self, draft: &mut SongDraft, track: Id) -> Result<f64, Refusal> {
        let records = draft.records();
        let down = self.turned_down.unwrap_or(0.0);
        // Where nobody has measured one of the two, only the old one's numbers count.
        let louder = Old::of(records, track, None).loud.zip(self.loud);
        let by = louder.map_or(down, |(new, old)| down.min(new - old));
        let by = (by * 10.0).round() / 10.0;
        if by <= 0.0 {
            return Ok(0.0);
        }
        let mut steps = vec![];
        for node in song::heard_sources(records, track) {
            let is = records.get(node).and_then(|record| record.get("is"));
            let range = is
                .and_then(Value::text)
                .and_then(|is| level_of(records, is));
            let Some((start, low, high)) = range else {
                continue;
            };
            let set = records.value(node, "set.level");
            let set = set.and_then(|level| level.number()).unwrap_or(start);
            if set > low {
                let level = (set - by).clamp(low, high);
                steps.push(Step::set(node, "set.level", level));
                continue;
            }
            // It's off until something lifts it, so it's the lift that gets smaller.
            for (cable, amount) in cables_to_level(records, node) {
                if amount > 0.0 {
                    steps.push(Step::set(cable, "amount", (amount - by).max(0.0)));
                }
            }
        }
        for step in steps {
            draft.step(step)?;
        }
        Ok(by)
    }
}

/// The most this cable can lift the level it goes to. What goes below 0 as well as above lifts it with either sign: a Touch does by
/// pitch, for notes below C4. It counts also when its control is switched off: it can be switched on.
fn lifts(records: &Records, cable: Id, amount: f64) -> f64 {
    let from = records.value(cable, "from").and_then(|from| from.id());
    let is = from.and_then(|from| is(records, from)).unwrap_or_default();
    let both_ways = ["lfo", "free_lfo", "random", "touch"].contains(&is.as_str());
    match both_ways || from.is_some_and(|from| gives_sound(records, from)) {
        true => amount.abs(),
        false => amount.max(0.0),
    }
}

/// Which node this is.
fn is(records: &Records, id: Id) -> Option<String> {
    Some(records.value(id, "is")?.text()?.to_string())
}

/// A track does too.
fn gives_sound(records: &Records, id: Id) -> bool {
    let info = is(records, id).and_then(|is| records.nodes().get(&is));
    id.kind() == Kind::Track || info.is_some_and(|info| info.gives_sound)
}

/// The highest this node's `level` gets, with its curves and with all that lifts it. It can be past the top of its range.
fn highest(records: &Records, id: Id, start: f64) -> f64 {
    highest_of(records, id, "level", start)
}

fn highest_of(records: &Records, id: Id, setting: &str, start: f64) -> f64 {
    let set = records.value(id, &format!("set.{setting}"));
    let set = set.and_then(|set| set.number()).unwrap_or(start);
    let points = numbers_of(records, id, setting).into_iter();
    let highest = points.map(|(_, value)| value).fold(set, f64::max);
    let cables = cables_to(records, id, setting).into_iter();
    let lifts = cables.map(|(cable, amount)| lifts(records, cable, amount));
    highest + lifts.sum::<f64>()
}

/// Turns down a Notes box that comes to a track beside another source. `all` is the box and what's in it. No source in it may get
/// above where one begins that's added there by hand, with its curves and with all that lifts it. An effect in it whose own
/// `level` is above its start makes the sources louder, so that counts too. If one is too loud, all of them go down by as
/// much, and stay as loud beside each other as they were. Gives by how many dB. At 0 it changes nothing.
///
/// `enough`: by how many dB it has to go down to be no louder than it was heard on its old track, if [`Heard`] knows. It never
/// goes down by more than that.
pub(crate) fn comes_beside(
    draft: &mut SongDraft,
    all: &[Id],
    enough: Option<f64>,
) -> Result<f64, Refusal> {
    let records = draft.records();
    let mut sources = vec![];
    let mut lifted = 0.0;
    for id in all {
        let Some(is) = is(records, *id) else {
            continue;
        };
        if let Some((start, ..)) = level_of(records, &is) {
            let most = by_hand(&is).unwrap_or(start);
            sources.push((*id, highest(records, *id, start) - most));
            continue;
        }
        let level = records.nodes().get(&is).and_then(|n| n.setting("level"));
        let start = level.and_then(|level| level.start.as_ref()?.number());
        lifted += start.map_or(0.0, |start| (highest(records, *id, start) - start).max(0.0));
    }
    let too_loud = sources.iter().map(|(.., over)| over + lifted);
    // In whole tenths, because agents are shown it. Up, so it's never louder.
    let by = too_loud.fold(0.0, f64::max);
    let by = by.min(enough.unwrap_or(f64::INFINITY));
    let by = (by * 10.0 - 1e-6).ceil() / 10.0;
    if by <= 0.0 {
        return Ok(0.0);
    }
    let steps = lowered(records, sources.into_iter().map(|(id, _)| id), by);
    steps.into_iter().try_for_each(|step| draft.step(step))?;
    Ok(by)
}

/// The steps that turn each of these sources down by so many dB, with its curves and with what lifts it.
fn lowered(records: &Records, sources: impl Iterator<Item = Id>, by: f64) -> Vec<Step> {
    let mut steps = vec![];
    for id in sources {
        let Some((start, low, high)) = is(records, id).and_then(|is| level_of(records, &is)) else {
            continue;
        };
        let set = records.value(id, "set.level");
        let set = set.and_then(|level| level.number()).unwrap_or(start);
        let lower = |level: f64| (level - by).clamp(low, high);
        steps.push(Step::set(id, "set.level", lower(set)));
        let points = points_of_level(records, id);
        let top = points.iter().map(|(_, value)| *value).fold(set, f64::max);
        for (point, value) in points {
            steps.push(Step::set(point, "value", lower(value)));
        }
        // What the bottom of the range didn't let the number go down by, what lifts it goes down by.
        // The number counts here also when a curve covers it.
        let tops = (top, lower(top));
        steps.extend(lifted_less(records, id, tops, -by, None));
    }
    steps
}

/// The steps for what lifts this source's level, once the highest of its number and curves went from `was` to `now`: together
/// they lift it to `by` dB above where they did, at most.
///
/// `range`: the bottom and the top of its level. What was far past the top, nobody heard: see [`STILL_COUNTS`]. And of a macro
/// that's half up only half is heard. Without a range, as for a moved box, everything counts in full.
///
/// What surely lifts it now goes first, and of that the largest. So a small tremolo beside a fade-in stays, and one that's off or
/// at 0 doesn't take the cut from the others. Nor can it be louder than it would have been, once everything is turned up.
fn lifted_less(
    records: &Records,
    id: Id,
    (was, now): (f64, f64),
    by: f64,
    range: Option<(f64, f64)>,
) -> Vec<Step> {
    let cables = cables_to_level(records, id).into_iter();
    let mut all: Vec<_> = cables
        .map(|(cable, amount)| {
            let (surely, part) = match range {
                Some(_) => lifts_now(records, id, cable),
                None => (lifts_now(records, id, cable).0, 1.0),
            };
            let lift = lifts(records, cable, amount);
            (surely, part, lift, cable, amount)
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then((b.1 * b.2).total_cmp(&(a.1 * a.2))));
    let (low, high) = range.unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
    let mut steps = vec![];
    // As it's heard now, and with everything turned up.
    let mut both = [(was, now); 2];
    for (_, part, lift, cable, amount) in all {
        let mut less: f64 = 0.0;
        let parts = [(part, low + HARDLY_HEARD), (1.0, f64::NEG_INFINITY)];
        for ((was, now), (part, least)) in both.iter_mut().zip(parts) {
            *was += lift * part;
            let most = (was.min(high + STILL_COUNTS) + by).max(least);
            if part > 0.0 && most < high {
                less = less.max((*now + lift * part - most) / part);
            }
        }
        let less = less.min(lift);
        if less > 1e-6 {
            steps.push(Step::set(cable, "amount", amount - less * amount.signum()));
        }
        for ((_, now), part) in both.iter_mut().zip([part, 1.0]) {
            *now += (lift - less) * part;
        }
    }
    steps
}

/// Whether what this cable comes from surely moves this source's level as things are, and how much of the amount comes through: a
/// macro does as much as its knob is up, and any other control as its depth says. What moves those isn't known, so then it's all.
fn lifts_now(records: &Records, source: Id, cable: Id) -> (bool, f64) {
    let from = records.value(cable, "from").and_then(|from| from.id());
    let Some(from) = from.filter(|from| !gives_sound(records, *from)) else {
        return (false, 1.0);
    };
    if !is_on_with(records, source, from) {
        return (false, 0.0);
    }
    let info = is(records, from).and_then(|is| records.nodes().get(&is));
    let is_played = records.naming_of(from, Kind::Player).next().is_some();
    let mut part = 1.0;
    for setting in ["value", "depth"] {
        let its = info.and_then(|info| info.setting(setting));
        let Some(start) = its.and_then(|its| its.start.as_ref()?.number()) else {
            continue;
        };
        let moved = !numbers_of(records, from, setting).is_empty()
            || !cables_to(records, from, setting).is_empty();
        if is_played || moved {
            return (false, 1.0);
        }
        let set = records.value(from, &format!("set.{setting}"));
        let set = set.and_then(|set| set.number()).unwrap_or(start);
        part *= (set / 100.0).clamp(0.0, 1.0);
    }
    (part > 0.0, part)
}

/// Whether this control is on when the source is heard. One that's switched off moves nothing. But one in the same rack does
/// whenever the source is heard.
fn is_on_with(records: &Records, source: Id, control: Id) -> bool {
    let holder = records.get(source).and_then(|source| source.owner());
    let rack = [Some(source), holder].into_iter().flatten();
    let rack = rack.filter_map(|id| records.value(id, "rack")).next();
    let with_it = rack.is_some() && records.value(control, "rack") == rack;
    let is_off = records.value(control, "on") == Some(false.into());
    song::is_on(records, control) || with_it && !is_off
}

/// Whether its level has a curve in the arrangement. That holds its first value before its first point and its last after its last.
fn is_covered(records: &Records, node: Id) -> bool {
    records.naming_of(node, Kind::Curve).any(|curve| {
        let of = records.value(curve, "setting");
        let is_level = of.as_ref().and_then(Value::text) == Some("level");
        let along_the_song = records.get(curve).is_some_and(|it| it.owner().is_none());
        is_level && along_the_song && records.naming_of(curve, Kind::Point).next().is_some()
    })
}

/// By how many dB the effects in its box make this source quieter, as far as [`QUIETER`] says. What others take away has to be
/// measured: see [`untold`].
/// Nothing if one of them lets no sound through.
fn held_back(records: &Records, source: Id) -> Option<f64> {
    let mut by = 0.0;
    for id in song::goes_through_in_its_box(records, source) {
        let its = is(records, id)?;
        for (_, setting) in QUIETER.iter().filter(|(is, _)| *is == its) {
            let setting = records.nodes().get(&its)?.setting(setting)?;
            let start = setting.start.as_ref()?.number()?;
            let highest = highest_of(records, id, setting.id, start);
            let is_least = matches!(setting.holds, Hold::Number { low, .. } if highest <= low);
            if is_least && setting.id == "level" {
                return None;
            }
            by += (start - highest).max(0.0);
        }
    }
    Some(by)
}

/// The cables that move this source's level, and by how much.
fn cables_to_level(records: &Records, node: Id) -> Vec<(Id, f64)> {
    cables_to(records, node, "level")
}

fn cables_to(records: &Records, node: Id, setting: &str) -> Vec<(Id, f64)> {
    let cables = records.naming_of(node, Kind::Cable);
    let to_level = cables.filter_map(|id| {
        let cable = records.get(id)?;
        let here = cable.get("to")?.id()? == node && cable.get("into")?.text()? == setting;
        let amount = cable.get("amount")?.number()?;
        here.then_some((id, amount))
    });
    to_level.collect()
}

/// The highest that this source's level gets, with its curves and with what's connected to it. Nothing if that's the bottom of
/// its range, where it's silent.
fn highest_level(records: &Records, node: Id, is: &str) -> Option<f64> {
    let (start, low, high) = level_of(records, is)?;
    let set = records.value(node, "set.level");
    let set = set.and_then(|level| level.number()).unwrap_or(start);
    let points = points_of_level(records, node).into_iter();
    let highest = points.map(|(_, value)| value).fold(set, f64::max);
    let cables = cables_to_level(records, node).into_iter();
    let lifts = cables.filter_map(|(cable, amount)| {
        let from = records.get(cable)?.get("from")?.id()?;
        is_on_with(records, node, from).then_some(amount.max(0.0))
    });
    let level = (highest + lifts.sum::<f64>()).min(high);
    (level > low).then_some(level)
}

/// How much quieter this source is because the notes of its box die away, in LU. The others die away by themselves.
fn fall(records: &Records, node: Id, is: &str) -> f64 {
    if !["saw", "tone", "fm", "noise"].contains(&is) {
        return 0.0;
    }
    let sustain = || {
        let around = records.get(node)?.owner()?;
        let is_box = records.get(around)?.get("is")?.text()? == "notes";
        let sustain = records.value(around, "set.sustain")?.number()?;
        is_box.then_some(sustain)
    };
    let sustain = sustain().unwrap_or(100.0);
    (-20.0 * (sustain / 100.0).log10()).min(DIES_AWAY)
}
