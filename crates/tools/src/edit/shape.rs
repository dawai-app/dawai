//! Changing the notes of a clip with a note tool. What the tools are, what they do and what they can be set to comes
//! from the tools, so a new one works here by itself.
use super::act::Act;
use super::step::{Fields, clip_called, maybe, needed, only};
use super::values::{one_value, text_of};
use super::{Making, from_draft};
use crate::Refusal;
use crate::about::{counted, few};
use crate::places::{Bars, plain};
use serde_json::Value as Json;
use song::{Id, NoteNames, Value};
use stage::{
    MOST_SHAPED, NotShaped, NoteTool, Shaped, ToolRefusal, ToolSetting, Which, note_tools,
};

const SHAPE: &str = "Use {\"shape\": \"bass/Line\", \"with\": \"octave up\"}";
/// The pitches there are. Both are white keys, so no key of a song spells them another way.
const LOWEST: i64 = 0;
const HIGHEST: i64 = 127;

/// What a tool did to a clip.
pub struct Shape {
    pub clip: Id,
    /// `Transpose +12 st`.
    with: String,
    changed: usize,
    went: usize,
}

impl Shape {
    pub fn did_nothing(&self) -> bool {
        self.changed == 0 && self.went == 0
    }

    /// `Transpose +12 st changed 16 notes. 1 landed on another and was taken out`
    pub fn written(&self) -> String {
        let changed = match self.changed {
            0 => "nothing".into(),
            n => counted(n, "note"),
        };
        let went = match self.went {
            0 => String::new(),
            1 => ". 1 landed on another and was taken out".into(),
            n => format!(". {n} landed on others and were taken out"),
        };
        format!("{} changed {changed}{went}", self.with)
    }
}

type Settings = Vec<(&'static str, Value)>;

pub fn shape(draft: &mut Making, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "shape", &["shape", "with", "amount", "bars", "set"])?;
    let tool = tool_called(needed(fields, "with", SHAPE)?)?;
    let settings = settings(tool, fields)?;
    let bars = maybe(fields, "bars")?;
    let (clip, name, which) = {
        let reading = draft.reading();
        let clip = clip_called(&reading, needed(fields, "shape", SHAPE)?)?;
        let which = match bars {
            Some(bars) => {
                let (from, to) = Bars::of_clip(reading.song, clip).read_stretch(bars)?;
                Which::Stretch(from, to)
            }
            None => Which::All,
        };
        (clip, reading.names.name(clip), which)
    };
    // What the song refuses is said by `from_draft`, as for every step, and what the tool refuses here.
    let done = from_draft(draft, |draft| {
        match stage::shape(draft, clip, &which, tool, &settings) {
            Ok(shaped) => Ok(Ok(shaped)),
            Err(NotShaped::Tool(no)) => Ok(Err(no)),
            Err(NotShaped::Song(no)) => Err(no),
        }
    })?;
    let Shaped {
        given,
        changed,
        went,
    } = done.map_err(|no| refused(tool, &name, bars, no))?;
    // Counted as the steps are done, so that the one that goes over is the last.
    draft.shaped += given;
    if draft.shaped > MOST_SHAPED {
        let wrong = format!("That's {} notes for note tools in one edit", draft.shaped);
        let fix = format!("Shape {MOST_SHAPED} at most: fewer bars, or the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    // Its main setting is always said, also when it was left where it starts.
    let amount = tool.amount.and_then(|id| tool.setting(id)).map(|main| {
        let given = settings.iter().find(|(id, _)| *id == main.id);
        let value = given.map_or(&main.start, |(_, value)| value);
        format!(" {}", main.written(value))
    });
    Ok(Act::Shape(Shape {
        clip,
        with: format!("{}{}", tool.name, amount.unwrap_or_default()),
        changed,
        went: went.len(),
    }))
}

fn tool_called(name: &str) -> Result<&'static NoteTool, Refusal> {
    NoteTool::find(name).ok_or_else(|| {
        let name: String = name.trim().chars().take(40).collect();
        let all: Vec<String> = note_tools().iter().map(NoteTool::called).collect();
        let wrong = format!("There's no note tool called \"{name}\"");
        Refusal::new(wrong, format!("There are: {}", all.join(", ")))
    })
}

/// `amount`, and whatever is in `set`.
fn settings(tool: &'static NoteTool, fields: &Fields) -> Result<Settings, Refusal> {
    let mut all: Settings = vec![];
    if let Some(amount) = fields.get("amount").filter(|amount| !amount.is_null()) {
        let Some(main) = tool.amount.and_then(|id| tool.setting(id)) else {
            let wrong = format!("{} takes no \"amount\"", tool.name);
            let fix = match tool.settings.is_empty() {
                true => "Leave it out".into(),
                false => format!("Leave it out. {}", in_set(tool)),
            };
            return Err(Refusal::new(wrong, fix));
        };
        all.push((main.id, read(tool, main, amount)?));
    }
    let Some(set) = fields.get("set").filter(|set| !set.is_null()) else {
        return Ok(all);
    };
    let Some(set) = set.as_object() else {
        return Err(Refusal::new("\"set\" takes names and values", in_set(tool)));
    };
    for (name, to) in set {
        let Some(setting) = tool.setting(&plain(name)) else {
            let name: String = name.chars().take(40).collect();
            let wrong = format!("{} has no \"{name}\"", tool.name);
            return Err(Refusal::new(wrong, in_set(tool)));
        };
        if all.iter().any(|(before, _)| *before == setting.id) {
            let wrong = format!("This sets {} of {} twice", setting.id, tool.name);
            let fix = match tool.amount == Some(setting.id) {
                true => "It's what \"amount\" is, so use one of the two",
                false => "Set it once",
            };
            return Err(Refusal::new(wrong, fix));
        }
        all.push((setting.id, read(tool, setting, to)?));
    }
    Ok(all)
}

fn in_set(tool: &NoteTool) -> String {
    let all: Vec<String> = tool.settings.iter().map(|one| one.id.into()).collect();
    match all.is_empty() {
        true => "It has no settings, so leave \"set\" out".into(),
        false => format!("\"set\" can have {}", few(&all)),
    }
}

fn read(tool: &NoteTool, setting: &ToolSetting, to: &Json) -> Result<Value, Refusal> {
    let name = format!("{} of {}", setting.id, tool.name);
    let text = text_of(to).ok_or_else(|| one_value(&name))?;
    let value = setting.of_song().read(&text);
    value.map_err(|fix| Refusal::new(format!("\"{text}\" can't be {name}"), fix))
}

/// Why the tool did nothing, in the words an agent sent.
fn refused(tool: &NoteTool, name: &str, bars: Option<&str>, no: ToolRefusal) -> Refusal {
    match no {
        ToolRefusal::OutOfRange { too_high, too_low } => {
            let above = format!("above {}", NoteNames::default().write(HIGHEST));
            let below = format!("below {}", NoteNames::default().write(LOWEST));
            let wrong = match (too_high, too_low) {
                (high, 0) => format!("{} would go {above}", counted(high, "note")),
                (0, low) => format!("{} would go {below}", counted(low, "note")),
                (high, low) => {
                    let high = counted(high, "note");
                    format!("{high} would go {above}, and {low} {below}")
                }
            };
            let fix = match tool.amount {
                Some(_) => "Use a smaller \"amount\", or other bars",
                None => "Use other bars",
            };
            Refusal::new(wrong, fix)
        }
        ToolRefusal::NoNotes => match bars {
            Some(bars) => {
                let bars: String = bars.trim().chars().take(40).collect();
                Refusal::new(
                    format!("{name} has no notes in bars {bars}"),
                    "Bars count from the clip's start. Change `bars`, or leave it out for the whole clip",
                )
            }
            None => {
                let wrong = format!("{name} has no notes");
                let example = r#"{"notes": "bass/Line", "are": "1|1 C2 .5 v96"}"#;
                Refusal::new(wrong, format!("Write some first: {example}"))
            }
        },
        // The rest is checked before the tool is asked, and what it says ends as every refusal does.
        other => {
            let wrong = other.to_string();
            let wrong = wrong.trim_end_matches(" Nothing was changed.");
            Refusal::new(wrong.trim_end_matches('.'), SHAPE)
        }
    }
}
