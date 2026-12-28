//! `save rack`: a rack of this song goes to the browser, for every song. An agent only ever adds one. It never renames, replaces
//! or removes a saved rack, whoever saved it, so there's no way to ask for that here.
//!
//! The song's thread only takes the rack as it is now. The rest waits for the disk, so it's done on the agent's own thread. Once
//! the rack is there, and not before, it gets a line in History.
use crate::Refusal;
use crate::about::few;
use crate::find::folders::in_quotes;
use crate::mcp::Turns;
use crate::names::Names;
use crate::saved::called;
use serde_json::{Value, json};
use song::{Kind, StayedBehind};

const GROUP: &str = "Only a rack can be saved. `edit` puts devices in one: {\"group\": [\"bass/filter\", \"bass/drive\"], \"name\": \"Growl\"}";

/// What came of saving one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RackSaved {
    /// The name it got.
    pub name: String,
    /// Another one had the name of the rack already.
    pub was_taken: bool,
    /// What it was connected to, and is saved without.
    pub without: Vec<StayedBehind>,
}

/// Saves a rack beside the others. It waits for the disk, so never on the thread that has the song. After an error nothing of it
/// is there.
pub type SavesRack = Box<dyn FnOnce() -> Result<RackSaved, Refusal> + Send>;

pub(super) fn save_rack(turns: &Turns) -> Result<String, Refusal> {
    let name = turns.fields.get("name").and_then(Value::as_str);
    let name = name.ok_or_else(|| {
        let fix = "Pass the rack as `look` has it, such as \"bass/growl\"";
        Refusal::new("`save rack` needs `name`, the rack to save", fix)
    })?;
    let name = name.to_string();
    let (was, saves) = turns.turn(move |call| {
        let (rack, was) = {
            let records = call.dawai.stage().song().records();
            let names = Names::new(records);
            let rack = names.find(&name)?.id;
            if rack.kind() != Kind::Rack {
                return Err(Refusal::new(
                    format!("{} isn't a rack", names.name(rack)),
                    GROUP,
                ));
            }
            (rack, records.name(rack).unwrap_or_default().to_string())
        };
        Ok((was, call.dawai.saves_rack(rack, call.name)?))
    })??;
    // Whoever has gone wouldn't hear of it.
    turns.goes_on()?;
    let saved = saves()?;

    let mut said = format!(
        "{} is saved to the browser, for every song.",
        called(&saved.name)
    );
    if saved.was_taken {
        said += &format!(
            " There was {} already, and that one is as it was.",
            called(&was)
        );
    }
    if !saved.without.is_empty() {
        let each: Vec<String> = saved.without.iter().map(outside).collect();
        said += &format!(
            "\nSaved without what it was connected to outside the rack: {}.",
            few(&each)
        );
    }
    let step = json!({"add": "rack", "saved": saved.name, "to": "bass"});
    // If another song is open by now, this isn't done: the line belongs to the one that the rack came from. It's the only time
    // this agent is told of the other song, so all of that is said.
    let rack = saved.name;
    if let Err(why) = turns.turn(move |call| call.dawai.a_rack_was_saved(call.by, &rack)) {
        said += &format!("\nOnly its line in History is missing. {why}");
    }
    said += &format!(
        "\nIn any song: {step}. `undo` doesn't take this back. Only the person can rename or remove it, in dawai's window."
    );
    Ok(said)
}

fn outside(one: &StayedBehind) -> String {
    format!("{} ({})", in_quotes(&one.name), one.is.word())
}
