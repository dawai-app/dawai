//! `look`: reads the song. Without `at` it gives the outline, and with it the things in full.
//!
//! - `outline` is the whole song in one reply, and what others changed.
//! - `full` and `others` are one thing with everything it has.
//! - `page` cuts a reply that's too long, and says what's missing.
use crate::about::plain_spaces;
use crate::heard::WHILE_PLAYING;
use crate::{Call, Refusal, Seen, Shown};
use song::Who;
use stage::Stage;
use time::Ticks;

mod flow;
pub(crate) mod full;
mod others;
pub(crate) mod outline;
pub(crate) mod page;
#[cfg(test)]
mod tests;
pub(crate) mod values;

use values::Reading;

/// The most things one call can ask for.
const MOST: usize = 50;

/// The song, and what's around it.
pub struct Room<'a> {
    pub stage: &'a Stage,
    pub is_playing: bool,
    pub at: Ticks,
    /// Whether a change is heard while the song plays. If not, a reply says nothing of what lands when: what's in the
    /// song is all there is.
    pub while_playing: bool,
    /// The names of the agents that are here.
    pub here: &'a [String],
    pub name_of: &'a dyn Fn(&Who) -> String,
}

/// What's asked for.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub at: Vec<String>,
    pub bars: Option<String>,
    pub earlier: Earlier,
}

/// What there is to compare with, for saying what others changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Earlier {
    #[default]
    Look,
    /// It's this agent's first look ever.
    New,
    /// It was here before dawai was started again, and what it had seen wasn't kept.
    Forgotten,
}

pub fn look(call: &mut Call) -> Result<String, Refusal> {
    let text = |name| call.fields.get(name).and_then(|field| field.as_str());
    let at = call.fields.get("at").and_then(|at| at.as_array());
    let at = at.into_iter().flatten().filter_map(|name| name.as_str());
    let at = at.map(str::to_string).collect();
    let bars = text("bars").map(str::to_string);
    let seen = call.dawai.take_seen(call.by);
    let earlier = match (&seen, call.is_new) {
        (Some(_), _) => Earlier::Look,
        (None, true) => Earlier::New,
        (None, false) => Earlier::Forgotten,
    };
    let asked = Asked { at, bars, earlier };
    let song = call.dawai.stage().song();
    let mut seen = seen.unwrap_or_else(|| match call.is_new {
        // Everything from before its first look counts as seen.
        true => Seen::from_now(song),
        false => Seen::forgotten(song),
    });
    let playback = call.dawai.playback();
    let room = Room {
        stage: call.dawai.stage(),
        is_playing: playback.is_playing,
        at: playback.at,
        while_playing: WHILE_PLAYING,
        here: call.here,
        name_of: &|who| call.name_of(who),
    };
    let reply = read(&room, call.by, &mut seen, &asked);
    call.dawai.keep_seen(call.by, seen);
    reply
}

/// The same, with nothing of the connection in it.
pub fn read(room: &Room, me: &Who, seen: &mut Seen, asked: &Asked) -> Result<String, Refusal> {
    let reading = Reading::new(room);
    let song = room.stage.song();
    let bars = asked.bars.as_deref();
    if asked.at.is_empty() {
        let stretch = bars.map(|bars| reading.names.bars().read_stretch(bars));
        let stretch = stretch.transpose()?;
        let news = outline::news(room, seen, me);
        let text = outline::outline(room, &reading, me, &news, asked.earlier, stretch);
        match news.up_to {
            _ if news.is_whole => seen.has_listed_all(song),
            Some(number) => seen.has_listed(number),
            None => {}
        }
        return Ok(plain_spaces(&text));
    }
    if asked.at.len() > MOST {
        let wrong = format!("That's {} things at once", asked.at.len());
        return Err(Refusal::new(wrong, format!("Ask for {MOST} at most")));
    }
    let mut blocks: Vec<page::Block> = vec![];
    for at in &asked.at {
        // A track has its clips and nodes with it, and an agent may ask for those too. Each is shown once.
        for block in full::full(&reading, at, bars)? {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
    }
    let (text, shown): (String, Shown) = page::fit(&blocks);
    seen.has_shown(song, shown);
    Ok(plain_spaces(&text))
}
