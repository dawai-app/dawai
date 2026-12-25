//! The files that are being made of songs, as windows are told of them.
use serde_json::{Value as Json, json};
use song::Who;

/// One that's asked for, by anyone.
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    /// Its own, for as long as dawai runs.
    pub number: u64,
    /// What the file or the folder is called.
    pub name: String,
    pub by: Who,
    /// They may not be known in the song that's open now.
    pub by_name: String,
    /// The first bar and the last, if only some were asked for.
    pub bars: Option<(i64, i64)>,
    pub how: ExportIs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExportIs {
    Waiting,
    /// From 0 to 1.
    Going(f64),
    Done {
        seconds: f64,
        /// How many samples were over 0 dB and are cut there.
        over: u64,
        /// The first and the last of each run of silent bars.
        silent: Vec<(i64, i64)>,
        /// How many a folder of stems got.
        files: Option<usize>,
        still_sounding: bool,
        /// What broke on the way.
        broke: Vec<String>,
    },
    /// Why, for a person.
    Failed(String),
    Cancelled,
}

/// `you`: the person at this Mac, who needs no name.
pub fn told(all: &[Export], you: &Who) -> Json {
    all.iter().map(|one| line(one, you)).collect()
}

fn line(one: &Export, you: &Who) -> Json {
    let bars = |(first, last): &(i64, i64)| json!({"first": first, "last": last});
    let mut line = json!({"export": one.number, "name": one.name, "by": one.by.id()});
    if one.by != *you {
        line["by_name"] = one.by_name.as_str().into();
    }
    if let Some(some) = &one.bars {
        line["bars"] = bars(some);
    }
    let how = match &one.how {
        ExportIs::Waiting => "waiting",
        ExportIs::Going(done) => {
            // In whole hundredths, so that it isn't news each time.
            line["done"] = ((done.clamp(0.0, 1.0) * 100.0).round() / 100.0).into();
            "going"
        }
        ExportIs::Done {
            seconds,
            over,
            silent,
            files,
            still_sounding,
            broke,
        } => {
            line["seconds"] = (*seconds).into();
            line["over"] = (*over).into();
            if !silent.is_empty() {
                line["silent"] = silent.iter().map(bars).collect();
            }
            if let Some(files) = files {
                line["files"] = (*files).into();
            }
            if *still_sounding {
                line["still_sounding"] = true.into();
            }
            if !broke.is_empty() {
                line["broke"] = broke.clone().into();
            }
            "done"
        }
        ExportIs::Failed(why) => {
            line["why"] = why.as_str().into();
            "failed"
        }
        ExportIs::Cancelled => "cancelled",
    };
    line["how"] = how.into();
    line
}

/// Whether any of these, as they were told, hasn't ended.
pub fn go_on(told: &Json) -> bool {
    let all = told.as_array().into_iter().flatten();
    let mut how = all.filter_map(|one| one["how"].as_str());
    how.any(|how| ["waiting", "going"].contains(&how))
}
