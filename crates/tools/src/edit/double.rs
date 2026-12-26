//! `{"double": "drums/Beat"}`: the core's `double_loop`, and what the reply says of it.
use super::act::Told;
use super::step::{Fields, clip_called, needed, only};
use crate::Refusal;
use crate::about::{counted, time_in};
use crate::look::values::Reading;
use crate::places::Bars;
use song::{Id, Outcome, SongDraft};
use time::Ticks;

const DOUBLE: &str = "Use {\"double\": \"drums/Beat\"}, with the clip's name";

pub struct Doubled {
    pub clip: Id,
    /// How long the loop was before.
    was: Ticks,
}

pub fn read(reading: &Reading, fields: &Fields) -> Result<Doubled, Refusal> {
    only(fields, "double", &["double"])?;
    let clip = clip_called(reading, needed(fields, "double", DOUBLE)?)?;
    Ok(Doubled {
        clip,
        was: Ticks(0),
    })
}

impl Doubled {
    pub fn put(&self, draft: &mut SongDraft) -> Result<Doubled, song::Refusal> {
        let was = time_in(draft.records(), self.clip, "loop").unwrap_or_default();
        draft.double_loop(self.clip)?;
        Ok(Doubled { was, ..*self })
    }

    /// `unheard` is what's said of a clip that nobody hears as things are.
    pub fn lines(
        &self,
        reading: &Reading,
        outcome: &Outcome,
        told: &mut Told,
        unheard: &str,
    ) -> Vec<String> {
        let (song, was) = (reading.song, self.was.0);
        if song.get(self.clip).is_none() {
            return vec![];
        }
        let bars = Bars::of_clip(song, self.clip);
        let name = song.name(self.clip).map(str::to_string);
        let name = name.unwrap_or_else(|| reading.names.name(self.clip));
        let copy = match bars.whole_bars(self.was) {
            Some(1) => "Bar 2 is a copy of bar 1".into(),
            Some(n) => format!("Bars {}-{} are a copy of bars 1-{n}", n + 1, 2 * n),
            None => "Its second half is a copy of the first".into(),
        };
        let now = bars.length(Ticks(2 * was));
        let mut lines = vec![format!("{name}'s loop is {now} now. {copy}{unheard}")];
        // Once for a clip, however often the edit doubled it.
        if told.removed.insert(self.clip) {
            lines.extend(removed(outcome, self.clip));
        }
        // On the timeline it plays from `from` in its loop, for `for`. A later step may have changed any of these.
        let time = |field| time_in(song, self.clip, field).map(|time| time.0);
        let is_still = time("loop") == Some(2 * was);
        let ends = time("at").and(time("for"));
        let ends = ends.map(|long| long.saturating_add(time("from").unwrap_or(0)));
        if is_still && ends.is_some_and(|end| end <= was) {
            let field = format!("{}.for", reading.names.name(self.clip));
            let step = serde_json::json!({"set": {field: now}});
            lines.push(format!(
                "It ends before the second half: {step} makes it longer"
            ));
        }
        lines
    }
}

/// `3 notes and 2 points of automation past its old end were removed`, as the core counted them.
fn removed(outcome: &Outcome, clip: Id) -> Option<String> {
    let all = outcome.past_end.iter().filter(|past| past.clip == clip);
    let (notes, points) = all.fold((0, 0), |(notes, points), past| {
        (notes + past.notes, points + past.points)
    });
    let mut what = vec![];
    if notes > 0 {
        what.push(counted(notes, "note"));
    }
    if points > 0 {
        what.push(format!("{} of automation", counted(points, "point")));
    }
    let was = if notes + points == 1 { "was" } else { "were" };
    let what = what.join(" and ");
    (!what.is_empty()).then(|| format!("{what} past its old end {was} removed"))
}
