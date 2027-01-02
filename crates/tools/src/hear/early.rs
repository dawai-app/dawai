//! When there's no time for all the bars that were asked for, the sound ends at a bar line. This makes the words be of
//! the bars that were measured, and says so first.
use super::found::{Known, Measuring};
use super::{Words, along, called_bars, side, written};
use crate::names::Names;
use serde_json::json;
use song::{Id, Records};
use time::Ticks;

/// What it takes to say fewer bars than were asked for, kept until it's known how many there was time for.
pub(super) struct Shorter {
    /// The song that's played.
    pub records: Records,
    /// The tracks that are listened to.
    pub tracks: Vec<Id>,
    /// Those and the ones that only play, with their names: what's said of each section is of all of them.
    pub every: Vec<(Id, String)>,
    /// All were measured without `what` asking for them, so `main` alone would have gone further.
    pub could_fit_more: bool,
    pub only_these: bool,
    pub from: Ticks,
    /// Those that were asked for.
    pub bars: (i64, i64),
    /// The `bars` that the call to compare with has, if there's one.
    pub asked: Option<String>,
}

impl Shorter {
    /// The words are of the first `many` bars from now on, and this is what's known of those.
    pub fn say(self, words: &mut Words, many: i64) -> Known {
        let names = Names::new(&self.records);
        let (one, asked_to) = self.bars;
        let last = one + many - 1;
        let to = names.bars().start_of(last + 1);
        let to = to.expect("it ended at this bar line");
        let listened = self.every.iter().map(|(id, name)| (*id, &name[..]));
        let listened: Vec<(Id, &str)> = listened.collect();
        words.stretches = along::stretches(
            &names,
            &listened,
            self.only_these,
            (self.from, to),
            self.bars,
        );
        if words.parts.is_some() {
            words.parts = Some(side::parts(&self.records, names.bars(), to, (one, last)));
        }
        let all = called_bars(self.bars);
        let some = called_bars((one, last));
        if let Some(rest) = words.first.strip_prefix(&all) {
            let next = written(last + 1, asked_to.min(last + many));
            let range = match many {
                1 => format!("Bar {one}"),
                _ => some.clone(),
            };
            let more = match self.could_fit_more {
                true => r#" With "what": ["main"] more bars fit."#,
                false => "",
            };
            words.first = format!(
                "{range} of {one}-{asked_to}: there's no time for more in one call. Go on with \"bars\": \"{next}\".{more}\n{some}{rest}"
            );
        }
        if let Some(asked) = &self.asked {
            let was = format!(r#""bars": {}"#, json!(asked));
            let is = format!(r#""bars": {}"#, json!(written(one, last)));
            words.compare = words.compare.replace(&was, &is);
        }
        let mut known = Measuring::new(
            &names,
            self.tracks,
            self.only_these,
            (self.from, to),
            None,
            vec![],
        )
        .known;
        known.lacks(&words.not_loaded);
        known
    }
}
