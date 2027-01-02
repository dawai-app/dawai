//! `add bars` and `remove bars`: whole bars go into the song, or out of it, and everything after them moves along. The song
//! does it (`insert_bars` and `remove_bars`). Here it's said what was cut on the way.
use super::act::Act;
use super::copy;
use super::step::{Fields, needed, only};
use super::{Making, from_draft};
use crate::Refusal;
use crate::about::{counted, time_in};
use crate::look::values::Reading;
use crate::places::Bars;
use song::{Id, Kind, Outcome, Records, Switched, Value};
use std::collections::HashSet;
use time::Ticks;

const ADD: &str = "Use {\"add\": \"bars\", \"at\": \"17|1\", \"for\": \"4 bars\"}";
pub const REMOVE: &str = "Use {\"remove\": \"bars\", \"bars\": \"17-20\"}";
/// The most fills a reply says one by one.
const MOST_FILLS: usize = 8;

/// What one of these did.
pub struct Done {
    /// How many bars, and what's at which bar now.
    moved: String,
    /// What was split, trimmed or taken away.
    cut: Option<String>,
    /// The clips that were cut. Their players stay with their first part.
    sources: Vec<Id>,
    fills: Vec<String>,
}

impl Done {
    pub fn lines(&self, reading: &Reading, outcome: &Outcome) -> Vec<String> {
        let mut lines = vec![self.moved.clone()];
        lines.extend(self.cut.clone());
        lines.extend(copy::stayed(reading, outcome, &self.sources, None));
        lines.extend(self.fills.clone());
        lines
    }
}

/// One time a fill's switch is held: from there until just before there, or for good.
struct Held {
    node: Id,
    from: Ticks,
    until: Option<Ticks>,
}

/// Every Stutter, as the window gives them to the song: what's held for a moment.
pub(super) fn fills(records: &Records) -> Vec<Switched> {
    let nodes = records.of(Kind::Node);
    let stutters = nodes.filter(|(_, node)| {
        let is = node.get("is").and_then(|is| is.text());
        is == Some("stutter")
    });
    let fills = stutters.map(|(node, _)| Switched {
        node,
        switch: "hold".into(),
        with: vec!["slice".into()],
    });
    fills.collect()
}

/// Every time the song's own automation holds one of them, in order for each.
fn held(records: &Records, fills: &[Switched]) -> Vec<Held> {
    let mut all = vec![];
    for of in fills {
        let curves = records.of(Kind::Curve).filter(|(_, curve)| {
            let node = curve.get("node").and_then(|node| node.id());
            let setting = curve.get("setting").and_then(|setting| setting.text());
            curve.owner().is_none() && node == Some(of.node) && setting == Some(of.switch.as_str())
        });
        for (curve, _) in curves {
            let points = records.naming_of(curve, Kind::Point);
            let mut points: Vec<(Ticks, bool)> = points
                .filter_map(|point| {
                    let is_on = records.value(point, "value") == Some(Value::Switch(true));
                    Some((time_in(records, point, "at")?, is_on))
                })
                .collect();
            points.sort();
            let mut from = None;
            for (n, (at, is_on)) in points.into_iter().enumerate() {
                match (from, is_on) {
                    // What a curve has at its first point it has before that too.
                    (None, true) => from = Some(if n == 0 { Ticks(0) } else { at }),
                    (Some(begun), false) => {
                        all.push(Held {
                            node: of.node,
                            from: begun,
                            until: Some(at),
                        });
                        from = None;
                    }
                    _ => {}
                }
            }
            all.extend(from.map(|from| Held {
                node: of.node,
                from,
                until: None,
            }));
        }
    }
    all
}

/// Whether anything of the song is at this place or after it, so that putting in or taking out bars there moves or cuts it.
fn has_something_from(records: &Records, held: &[Held], from: Ticks) -> bool {
    let clip = records.of(Kind::Clip).any(|(id, _)| {
        let at = time_in(records, id, "at");
        let long = time_in(records, id, "for");
        at.zip(long)
            .is_some_and(|(at, long)| at.0 + long.0 > from.0)
    });
    let marks = [Kind::Tempo, Kind::Signature, Kind::Section];
    let mark = marks.into_iter().any(|kind| {
        records.of(kind).any(|(id, _)| {
            let at = time_in(records, id, "at");
            // The tempo and the signature at the start stay where they are.
            let stays = at == Some(Ticks(0)) && kind != Kind::Section;
            !stays && at.is_some_and(|at| at >= from)
        })
    });
    let point = records.of(Kind::Curve).any(|(curve, record)| {
        let mut points = records.naming_of(curve, Kind::Point);
        record.owner().is_none()
            && points.any(|point| time_in(records, point, "at").is_some_and(|at| at >= from))
    });
    let fill = held
        .iter()
        .any(|held| held.until.is_none_or(|until| until > from));
    clip || mark || point || fill
}

fn nothing_there(bar: i64) -> Vec<Act> {
    let says = format!("Nothing is at bar {bar} or later, so there was nothing to move");
    vec![Act::Said(says)]
}

pub fn add(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    only(fields, "add", &["add", "at", "for"])?;
    let (at, long, bar, many, fills) = {
        let reading = draft.reading();
        let bars = reading.names.bars();
        let at = bars.read_place(needed(fields, "at", ADD)?)?;
        let bar = bars.bar(at);
        if bars.start_of(bar) != Some(at) {
            let wrong = format!(
                "Bars can only be added at the start of a bar, and {} isn't one",
                bars.place(at)
            );
            let fix = format!("Use \"at\": \"{bar}|1\"");
            return Err(Refusal::new(wrong, fix));
        }
        // The new bars have the signature of the bar before them.
        let before = Bars::of_clip_at(reading.song, Ticks((at.0 - 1).max(0)));
        let text = needed(fields, "for", ADD)?;
        let long = before.read_length(text)?;
        let one = before.read_length("1 bar")?;
        if long.0 % one.0 != 0 {
            let wrong = format!(
                "Only whole bars can be added, and \"{}\" isn't that here",
                text.trim()
            );
            let many = long.0 / one.0 + 1;
            let s = if many == 1 { "" } else { "s" };
            let fix = format!("Use \"for\": \"{many} bar{s}\"");
            return Err(Refusal::new(wrong, fix));
        }
        (at, long, bar, long.0 / one.0, fills(reading.song))
    };
    let held = held(draft.records(), &fills);
    let ends = draft.records().set_end();
    if !has_something_from(draft.records(), &held, at) && ends < Some(at) {
        return Ok(nothing_there(bar));
    }
    let (cut, others, fill_lines) = {
        let reading = draft.reading();
        let across = |from: Ticks, until: Ticks| from < at && at < until;
        let (cut, others) = copy::in_the_cut(&reading, across, long);
        let across = held
            .iter()
            .filter(|held| held.from < at && held.until.is_none_or(|until| until > at));
        let lines = across.map(|held| was_cut(&reading, held.node, bar));
        (cut, others, lines.collect::<Vec<_>>())
    };
    from_draft(draft, |draft| draft.insert_bars(at, long, &fills))?;
    let sources = copy::clips_of(&cut);
    draft.bars_cut = Some(sources.iter().copied().collect::<HashSet<Id>>());
    let moved = format!(
        "Added {} at bar {bar}. What was at bar {bar} is at bar {} now, and everything after it is {} later too",
        counted(many as usize, "empty bar"),
        bar + many,
        counted(many as usize, "bar")
    );
    Ok(vec![Act::Bars(Done {
        moved,
        cut: copy::what_was_cut(&draft.reading(), &cut, &others),
        sources,
        fills: at_most(fill_lines),
    })])
}

pub fn remove(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    only(fields, "remove", &["remove", "bars"])?;
    let (from, until, first, last, fills) = {
        let reading = draft.reading();
        let bars = reading.names.bars();
        let (from, until) = bars.read_stretch(needed(fields, "bars", REMOVE)?)?;
        let last = bars.bar(Ticks(until.0 - 1));
        (from, until, bars.bar(from), last, fills(reading.song))
    };
    let held = held(draft.records(), &fills);
    let ends = draft.records().set_end();
    if !has_something_from(draft.records(), &held, from) && ends <= Some(from) {
        return Ok(nothing_there(first));
    }
    let (cut, others, fill_lines) = {
        let reading = draft.reading();
        let within = |at: Ticks, end: Ticks| at < until && end > from;
        let (cut, others) = copy::in_the_cut(&reading, within, Ticks(0));
        let bars = reading.names.bars();
        let lines = held.iter().filter_map(|held| {
            if (from..until).contains(&held.from) {
                let of = fill_name(&reading, held.node);
                let start = bars.bar(held.from);
                let there = match held.until.map(|until| bars.bar(Ticks(until.0 - 1))) {
                    Some(end) if end == start => format!("in bar {start}"),
                    Some(end) => format!("in bars {start}-{end}"),
                    None => format!("from bar {start} on"),
                };
                return Some(format!("The automation of {of} {there} is gone"));
            }
            let is_across = held.from < from && held.until.is_none_or(|end| end > from);
            is_across.then(|| was_cut(&reading, held.node, first))
        });
        (cut, others, lines.collect::<Vec<_>>())
    };
    from_draft(draft, |draft| draft.remove_bars(from, until, &fills))?;
    let sources = copy::clips_of(&cut);
    draft.bars_cut = Some(sources.iter().copied().collect::<HashSet<Id>>());
    let many = last - first + 1;
    let which = match many {
        1 => format!("bar {first}"),
        _ => format!("bars {first}-{last}"),
    };
    let moved = format!(
        "Removed {which}. What was at bar {} is at bar {first} now, and everything after it is {} earlier too",
        last + 1,
        counted(many as usize, "bar")
    );
    Ok(vec![Act::Bars(Done {
        moved,
        cut: copy::what_was_cut(&draft.reading(), &cut, &others),
        sources,
        fills: at_most(fill_lines),
    })])
}

/// A fill by the name of its setting: agents don't know the word "fill".
fn fill_name(reading: &Reading, node: Id) -> String {
    reading.names.setting(node, "hold")
}

fn was_cut(reading: &Reading, node: Id, bar: i64) -> String {
    let of = fill_name(reading, node);
    format!("The automation of {of} was cut at bar {bar}")
}

fn at_most(mut lines: Vec<String>) -> Vec<String> {
    if lines.len() > MOST_FILLS {
        let more = lines.len() - MOST_FILLS;
        lines.truncate(MOST_FILLS);
        lines.push(format!("and {more} more like that"));
    }
    lines
}
