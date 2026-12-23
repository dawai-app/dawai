//! `look`: reads the song. A stand-in until #101, which shows all of it.
use crate::{Call, Refusal};
use song::Kind;
use std::fmt::Write;

/// How many tracks it lists, so that the reply stays short.
const MOST: usize = 50;

pub fn look(call: &mut Call) -> Result<String, Refusal> {
    let playback = call.dawai.playback();
    let plays = if playback.is_playing {
        "It's playing"
    } else {
        "Nothing is playing"
    };
    let records = call.dawai.stage().song().records();
    let tracks: Vec<_> = records.of(Kind::Track).map(|(id, _)| id).collect();
    let mut text = match tracks.len() {
        0 => format!("The song has no tracks yet. {plays}."),
        1 => format!("The song has 1 track. {plays}."),
        many => format!("The song has {many} tracks. {plays}."),
    };
    for id in tracks.iter().take(MOST) {
        // A name can be anything, also several lines.
        let name = records.name(*id).unwrap_or("(no name)");
        let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
        let _ = write!(text, "\n{name} ({id})");
    }
    if tracks.len() > MOST {
        let _ = write!(text, "\nand {} more", tracks.len() - MOST);
    }
    Ok(text)
}
