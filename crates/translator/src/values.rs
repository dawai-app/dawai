//! The song's values as the engine's numbers.
use engine::{Point, Then};
use kit::describe::Setting;
use song::{Id, Kind, Record, Records, Value};
use std::sync::Arc;
use time::Ticks;

/// A setting's value in its own unit, a switch as 0 or 1, or which choice. Nothing for a recording or some text. It's kept in
/// range, so the engine never refuses it.
pub fn number(of: &Setting, value: &Value) -> Option<f32> {
    let x = match value {
        Value::Number(x) => *x as f32,
        Value::Whole(n) => *n as f32,
        Value::Switch(on) => f32::from(u8::from(*on)),
        Value::Text(name) => of.choices.iter().position(|c| *c == &**name)? as f32,
        Value::Time(_) | Value::Id(_) => return None,
    };
    // The song keeps the ends of a range in six digits, which can be a hair outside it.
    Some(x.clamp(of.lowest, of.highest))
}

/// The points of a curve, in order.
pub(crate) fn points(records: &Records, curve: Id, of: &Setting) -> Option<Arc<[Point]>> {
    let points = records.naming_of(curve, Kind::Point).map(|point| {
        let record = records.get(point)?;
        Some(Point {
            at: at(record, "at")?,
            value: number(of, record.get("value")?)?,
            then: match record.get("then")?.text()? {
                "line" => Then::Line,
                _ => Then::Hold,
            },
        })
    });
    let mut points: Vec<Point> = points.collect::<Option<_>>()?;
    points.sort_by_key(|p| p.at);
    Some(points.into())
}

pub(crate) fn at(record: &Record, field: &str) -> Option<Ticks> {
    record.get(field)?.time()
}
