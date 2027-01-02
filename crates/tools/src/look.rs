//! `look`: reads the song. Without `at` it gives the outline, and with it the things in full.
//!
//! - `outline` is the whole song in one reply, and what others changed.
//! - `full` and `others` are one thing with everything it has.
//! - `ramps`, `players` and `landings` are for one that waits until something of its own ends or lands.
//! - `going` is for what's still heard while its removal waits.
//! - `chosen` is what the person has chosen in the window.
//! - `written` is the short text about the song.
//! - `page` cuts a reply that's too long, and says what's missing.
use crate::about::plain_spaces;
use crate::edit::private;
use crate::heard::WHILE_PLAYING;
use crate::places::plain;
use crate::{Busy, Call, Failed, NotHere, Refusal, Seen, Shown, Volume};
use song::{Id, Song, Who};
use stage::Stage;
use time::Ticks;

mod chosen;
mod flow;
pub(crate) mod full;
mod going;
pub(crate) mod landings;
pub(crate) mod notes_changed;
mod others;
pub(crate) mod outline;
pub(crate) mod page;
mod played;
mod players;
pub(crate) mod ramps;
#[cfg(test)]
mod tests;
pub(crate) mod values;
mod versions;
pub(crate) mod written;

pub use chosen::Chosen;
use values::Reading;

/// The most things one call can ask for.
pub(crate) const MOST: usize = 50;

/// The least room for what `at` names, however much stands before it.
const LEAST_FOR_THINGS: usize = 2_000;

/// The song, and what's around it.
pub struct Room<'a> {
    pub stage: &'a Stage,
    pub is_playing: bool,
    /// How loud the person has dawai here, if that's known. It's nothing of the song's.
    pub volume: Option<Volume>,
    pub at: Ticks,
    /// The running tick that's heard now.
    pub heard_up_to: Ticks,
    /// The agent's own edits that landed and that the player couldn't take.
    pub unheard: &'a [u64],
    /// Why the song can't be saved right now, if it can't.
    pub cant_save: Option<String>,
    /// The agent's own private tries, in short.
    pub tries: Option<String>,
    /// The song's versions and which it's on, in a line. Nothing while there are none.
    pub versions: Option<String>,
    /// Whether a change is heard while the song plays. If not, a reply says nothing of what lands when: what's in the
    /// song is all there is.
    pub while_playing: bool,
    /// The nodes that are switched off because they failed.
    pub failed: &'a [Failed],
    /// The samples whose recording can't be heard now.
    pub not_loaded: &'a [(Id, NotHere)],
    /// Whether the Mac can keep up with the song. Nothing while it can.
    pub busy: Option<Busy>,
    /// What the person has chosen in the window.
    pub chosen: Option<Chosen>,
    /// The names of the agents that are here.
    pub here: &'a [String],
    pub name_of: &'a dyn Fn(&Who) -> String,
}

/// What's asked for.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub at: Vec<String>,
    pub bars: Option<String>,
    /// Whether this is the agent's first look ever, so there's nothing to compare with.
    pub is_first: bool,
    /// What others changed goes before the things it asked for too. The outline always has it.
    pub with_news: bool,
}

/// Whether others have changed something since an agent last looked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum News {
    None,
    Some,
    /// It hasn't looked at this song since dawai was started, so the song itself is news.
    First,
}

pub fn look(call: &mut Call) -> Result<String, Refusal> {
    if let Some(name) = call.fields.get("try").and_then(|name| name.as_str()) {
        return private::reads::look(call, name).map(|text| plain_spaces(&text));
    }
    let seen = call.dawai.take_seen(call.by);
    let is_first = seen.is_none() && call.is_new;
    let song = call.dawai.stage().song();
    let mut seen = seen.unwrap_or_else(|| match call.is_new {
        // Everything from before its first look counts as seen.
        true => Seen::from_now(song),
        false => Seen::forgotten(song),
    });
    let reply = read_with(call, &mut seen, is_first);
    if reply.is_ok() {
        landings::forget(&mut seen, call.dawai.stage(), call.by);
    }
    call.dawai.keep_seen(call.by, seen);
    let unheard = unheard(&call.dawai.unheard(call.by));
    reply.map(|text| unheard.map_or(String::new(), |line| line + "\n\n") + &text)
}

/// The agent was told that these landed, and it would wonder why nothing sounds different.
fn unheard(numbers: &[u64]) -> Option<String> {
    let more = numbers.len().saturating_sub(3);
    let mut all: Vec<String> = numbers[more..].iter().map(|n| format!("#{n}")).collect();
    if more > 0 {
        all.push(format!("{more} more"));
    }
    let (last, others) = all.split_last()?;
    let (which, is, them) = match others {
        [] => (last.clone(), "isn't", "it"),
        _ => (
            format!("{} and {last}", others.join(", ")),
            "aren't",
            "them",
        ),
    };
    let is_there = if them == "it" { "It's" } else { "They're" };
    Some(format!(
        "{which} {is} heard yet: dawai couldn't put {them} in while the song plays. {is_there} in the song, and heard the next time Play is pressed. If the person is waiting to hear {them}, tell them so."
    ))
}

/// What an agent has going itself. When one of these ends or lands, a `look` that waits is over.
#[derive(Default)]
pub(crate) struct Own {
    landings: landings::Landings,
    ramps: ramps::Ramps,
    players: players::Players,
}

impl Own {
    fn under_way(call: &Call) -> Own {
        let stage = call.dawai.stage();
        Own {
            landings: landings::under_way(stage, call.by),
            ramps: ramps::under_way(stage, call.by),
            players: players::under_way(stage, call.by),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.landings.is_empty() && self.ramps.is_empty() && self.players.is_empty()
    }

    /// What became of the first of these to end, or nothing while all of them go on. And what's under way now.
    pub fn ended(&self, call: &Call) -> (Option<String>, Own) {
        let (landed, landings) = landings::ended(call, &self.landings);
        let (player, players) = players::ended(call, &self.players);
        let (ramp, ramps) = ramps::ended(call, &self.ramps);
        let said = Vec::from_iter(landed.into_iter().chain(player).chain(ramp));
        let said = (!said.is_empty()).then(|| said.join(" and "));
        let now = Own {
            landings,
            ramps,
            players,
        };
        (said, now)
    }
}

/// Whether this agent has an edit or a cue waiting, or a ramp or a player that runs. It's asked often, so it never works out
/// the whole list of what waits.
pub fn has_something_going(stage: &Stage, who: &Who) -> bool {
    stage.has_waiting(who)
        || ramps::running(stage, who).next().is_some()
        || players::running(stage, who).next().is_some()
}

/// The same question [`news`] answers, what landed since the agent's last call, and what it has going itself, or the refusal
/// that `look` would give. Nothing counts as seen.
pub(crate) fn before_waiting(call: &mut Call) -> Result<(News, Option<String>, Own), Refusal> {
    if call.fields.contains_key("try") {
        let wrong = "Nobody else changes a try, so there's nothing to wait for in it";
        return Err(Refusal::new(wrong, "Leave out `wait` or `try`"));
    }
    let found = news(call);
    let landed = landings::before_looking(call);
    let mut seen = Seen::from_now(call.dawai.stage().song());
    read_with(call, &mut seen, false)?;
    let told = call.dawai.has_to_tell(call.by);
    let landed = landed.or_else(|| told.then(|| "there's something to tell you first".into()));
    Ok((found, landed, Own::under_way(call)))
}

pub(crate) fn news(call: &mut Call) -> News {
    let Some(seen) = call.dawai.take_seen(call.by) else {
        return News::First;
    };
    let is_some = !seen.news(call.dawai.stage().song(), call.by).is_empty();
    call.dawai.keep_seen(call.by, seen);
    match is_some {
        true => News::Some,
        false => News::None,
    }
}

fn read_with(call: &mut Call, seen: &mut Seen, is_first: bool) -> Result<String, Refusal> {
    let failed = call.dawai.failed();
    let own = call.dawai.take_tries(call.by);
    let tries = own.in_short();
    call.dawai.keep_tries(call.by, own);
    let call = &*call;
    let text = |name| call.fields.get(name).and_then(|field| field.as_str());
    let at = call.fields.get("at").and_then(|at| at.as_array());
    let at = at.into_iter().flatten().filter_map(|name| name.as_str());
    let at = at.map(str::to_string).collect();
    let bars = text("bars").map(str::to_string);
    let with_news = call.fields.contains_key("wait") && !is_first;
    let asked = Asked {
        at,
        bars,
        is_first,
        with_news,
    };
    let playback = call.dawai.playback();
    let unheard = call.dawai.unheard(call.by);
    let room = Room {
        cant_save: call.dawai.cant_save(),
        tries,
        versions: call
            .dawai
            .song_versions()
            .and_then(|all| versions::of(&all)),
        stage: call.dawai.stage(),
        is_playing: playback.is_playing,
        volume: call.dawai.volume(),
        at: playback.at,
        heard_up_to: call.dawai.heard_up_to(),
        unheard: &unheard,
        while_playing: WHILE_PLAYING,
        failed: &failed,
        not_loaded: &call.dawai.not_loaded(),
        busy: call.dawai.busy(),
        chosen: call.dawai.chosen(),
        here: call.here,
        name_of: &|who| call.name_of(who),
    };
    read(&room, call.by, seen, &asked)
}

/// The same, with nothing of the connection in it.
pub fn read(room: &Room, me: &Who, seen: &mut Seen, asked: &Asked) -> Result<String, Refusal> {
    let reading = Reading::new(room);
    let song = room.stage.song();
    let bars = asked.bars.as_deref();
    if asked.at.is_empty() {
        let stretch = bars.map(|bars| reading.names.bars().read_stretch(bars));
        let stretch = stretch.transpose()?;
        let about = written::for_look(room, me, seen, asked.is_first, (false, true));
        let news = outline::news(room, &reading.names, seen, me, about.as_deref());
        let first = (asked.is_first, &*seen);
        let text = outline::outline(room, &reading, me, (about, &news), first, stretch);
        has_listed(&news, song, seen);
        seen.has_read(song);
        return Ok(plain_spaces(&text));
    }
    if asked.at.len() > MOST {
        let wrong = format!("That's {} things at once", asked.at.len());
        return Err(Refusal::new(wrong, format!("Ask for {MOST} at most")));
    }
    // `now` isn't a thing in the song: it's how an outline begins, and it comes first.
    let (now, things): (Vec<&String>, Vec<&String>) =
        asked.at.iter().partition(|at| plain(at) == "now");
    let is_now = !now.is_empty();
    let mut blocks: Vec<page::Block> = vec![];
    for at in &things {
        // A track has its clips and nodes with it, and an agent may ask for those too. Each is shown once.
        for block in full::full(&reading, at, bars)? {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
    }
    page::once(&mut blocks);
    let is_asked = blocks.iter().any(|block| block.shows.contains(&Id::SONG));
    // `now` by itself never has the text about the song, so it doesn't count as having read it either.
    let is_only_now = is_now && things.is_empty();
    let about = match is_only_now {
        true => written::for_now(room, me, seen, asked.is_first),
        false => written::for_look(room, me, seen, asked.is_first, (is_asked, false)),
    };
    let news = (asked.with_news || is_now)
        .then(|| outline::news(room, &reading.names, seen, me, about.as_deref()));
    let first: String = match &news {
        Some(news) if is_now => {
            outline::now(room, &reading, me, (about, news), asked.is_first) + "\n\n"
        }
        news => {
            let said = news.as_ref().and_then(|news| news.said());
            let first = about.into_iter().chain(said);
            first.map(|said| said + "\n\n").collect()
        }
    };
    // What's going on can be long, and what else was asked for still gets some room.
    let room_for = page::LONGEST
        .saturating_sub(first.chars().count())
        .max(LEAST_FOR_THINGS);
    let (text, shown): (String, Shown) = match blocks.is_empty() {
        true => Default::default(),
        false => page::fit_in(&blocks, room_for),
    };
    if let Some(news) = news {
        has_listed(&news, song, seen);
    }
    seen.has_shown(song, shown);
    if !is_only_now {
        seen.has_read(song);
    }
    let reply = match blocks.is_empty() {
        true => first.trim_end().to_string(),
        false => first + &text,
    };
    Ok(plain_spaces(&reply))
}

fn has_listed(news: &outline::News, song: &Song, seen: &mut Seen) {
    match news.up_to {
        _ if news.is_whole => seen.has_listed_all(song),
        Some(number) => seen.has_listed(number),
        None => {}
    }
    seen.has_said_forgotten();
}
