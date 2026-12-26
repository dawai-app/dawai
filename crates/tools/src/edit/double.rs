//! `{"double": "drums/Beat"}`: the core's `double_loop`, and what the reply says of it.
use super::shape::clip_called;
use super::step::{Fields, needed, only};
use crate::Refusal;
use crate::about::{counted, time_in};
use crate::look::values::Reading;
use crate::places::Bars;
use song::{Id, Kind, SongDraft};
use time::Ticks;

const DOUBLE: &str = "Use {\"double\": \"drums/Beat\"}, with the clip's name";

pub struct Doubled {
    pub clip: Id,
    /// How long the loop was before.
    was: Ticks,
    /// The notes that were past its end, which the core takes away.
    gone: usize,
}

pub fn read(reading: &Reading, fields: &Fields) -> Result<Doubled, Refusal> {
    only(fields, "double", &["double"])?;
    let clip = clip_called(reading, needed(fields, "double", DOUBLE)?)?;
    Ok(Doubled {
        clip,
        was: Ticks(0),
        gone: 0,
    })
}

impl Doubled {
    pub fn put(&self, draft: &mut SongDraft) -> Result<Doubled, song::Refusal> {
        let records = draft.records();
        let was = time_in(records, self.clip, "loop").unwrap_or_default();
        let notes = records.naming_of(self.clip, Kind::Note);
        let gone = notes.filter(|note| time_in(records, *note, "at") >= Some(was));
        let gone = gone.count();
        draft.double_loop(self.clip)?;
        Ok(Doubled { was, gone, ..*self })
    }

    /// `unheard` is what's said of a clip that nobody hears as things are.
    pub fn lines(&self, reading: &Reading, unheard: &str) -> Vec<String> {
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
        match self.gone {
            0 => {}
            1 => lines.push("1 note past its old end was removed".into()),
            n => lines.push(format!(
                "{} past its old end were removed",
                counted(n, "note")
            )),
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
