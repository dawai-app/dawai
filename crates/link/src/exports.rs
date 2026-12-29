//! The files that are being made of songs, as windows are told of them.
use crate::performs::setting_called;
use serde_json::{Value as Json, json};
use song::{Id, Kind, Records, Who};
use stage::{InAFile, LeftOut, SettingTaken};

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
    /// What the folder is called that the person picked for it, never where it is. None if it's `Exports`.
    pub folder: Option<String>,
    pub apart: Apart,
    pub how: ExportIs,
}

/// What sounded different from the file when it was asked for. Settings are as a window calls them: `Bass cutoff`. The song
/// they're in can be gone since.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apart {
    /// Their automation was off, and the file follows it.
    pub off: Vec<String>,
    /// Something had moved them, and the file has what the song has.
    pub moved: Vec<String>,
    /// The players that ran and that it leaves out, by name.
    pub players: Vec<String>,
}

impl Apart {
    pub fn new(all: &[SettingTaken], left_out: &[LeftOut], song: &Records) -> Apart {
        let named = |is| {
            let these = all.iter().filter(|one| one.in_a_file == Some(is));
            these.map(|one| called(song, one)).collect()
        };
        Apart {
            off: named(InAFile::Curve),
            moved: named(InAFile::Stored),
            players: {
                let names = left_out.iter().filter_map(|one| song.name(one.player));
                names.map(String::from).collect()
            },
        }
    }
}

/// The same words as `named` in app/link/shown.ts.
fn called(song: &Records, one: &SettingTaken) -> String {
    let of = |id| song.name(id).unwrap_or_default();
    let is = song.get(one.node).and_then(|node| node.get("is")?.text());
    if is == Some("macro") {
        return of(one.node).into();
    }
    let track = song.track_of(one.node).map(of).unwrap_or("Track");
    if is == Some("feed") {
        let mut cables = song.naming_of(one.node, Kind::Cable);
        let to = cables.find_map(|cable| {
            let cable = song.get(cable)?;
            let id = |end| cable.get(end)?.id();
            (id("from")? == one.node).then(|| id("to"))?
        });
        let to = to.filter(|to: &Id| to.kind() == Kind::Track).map(of);
        return to.map_or_else(
            || format!("{track} send"),
            |to| format!("{track} {to} send"),
        );
    }
    format!("{track} {}", setting_called(song, one.node, &one.setting))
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
    if let Some(folder) = &one.folder {
        line["folder"] = folder.as_str().into();
    }
    let Apart {
        off,
        moved,
        players,
    } = &one.apart;
    for (field, names) in [("off", off), ("moved", moved), ("players", players)] {
        if !names.is_empty() {
            line[field] = names.clone().into();
        }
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
