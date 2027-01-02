//! The outline: the whole song in one reply, so that an agent that has nothing else knows what's here.
use super::page::{LONGEST, quoted};
use super::played;
use super::values::Reading;
use super::{Room, chosen, going, notes_changed};
use crate::about::{
    MOST_LISTED, counted, few, in_names_edit_takes, in_order, info, inside, listed, shortened,
    shown_name, time_in, timeline, title_of,
};
use crate::cue::{how_to_restart, solo};
use crate::edit::{is_macro, members};
use crate::heard::while_looping;
use crate::names::Names;
use crate::performed::{self, Playing, away, recording, together};
use crate::places::Bars;
use crate::players;
use crate::seen::Seen;
use crate::tempo;
use crate::volume::Volume;
use crate::{Busy, HowBusy, NotHere};
use song::{Change, Fact, Id, Kind, Part, Records, Value, Who};
use stage::{Act, OnTrack, Waiting, bars_in_words};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use time::Ticks;

const FORGOTTEN: &str = "dawai doesn't know what you've seen of this song, so it can't say what others changed \
                         before now. Look at what you'll change in full before you change it.";
/// How much of a reply what others changed can take, so that the song is always in it too.
const FOR_CHANGES: usize = 3_000;
/// The least of that, when the text about the song needs the room.
const FEWEST_FOR_CHANGES: usize = 1_000;
/// The most characters for one change.
const ONE_CHANGE: usize = 500;
/// The most things that are waiting it lists.
const MOST_WAITING: usize = 10;
/// The same for players.
const MOST_PLAYERS: usize = 10;
/// The most characters for what's waiting.
/// The most nodes that failed it names.
const MOST_FAILED: usize = 5;
/// The most recordings that aren't there it names.
const MOST_NOT_LOADED: usize = 5;
/// The most characters for them.
const FOR_WAITING: usize = 1_500;
/// The most tracks that `now` says the playing of.
const MOST_PLAYING: usize = 10;
/// The most for the list of who's soloed.
const MOST_SOLOED: usize = 250;
/// The most for one track's name in it, so that the count at its end isn't cut off.
const ONE_NAME: usize = 40;
/// The most for everything before the tracks. Macros and what else is around them get what's left of it.
const FOR_THE_START: usize = 6_500;
/// The least that's left of it for them.
const FOR_AROUND: usize = 500;
/// What a line of it has besides what it lists, at most.
const AROUND_A_LIST: usize = 100;
/// The most for who changed something and what they call it, and for what's in a line about the song itself.
const ONE_TITLE: usize = 300;
const ONE_LINE: usize = 600;
/// Kept free for saying which tracks are missing.
const FOR_THE_REST: usize = 1_300;
/// How long the list of names in that can get.
const MOST_NAMES: usize = 900;

/// What others did, and the number of the last change that's in it. Nothing if they did nothing.
pub struct News {
    text: String,
    pub up_to: Option<u64>,
    pub is_whole: bool,
    /// There's more that can't be told: what it had seen before dawai was started again wasn't kept.
    forgotten: bool,
}

impl News {
    /// What there is to say of it, if there's anything.
    pub fn said(&self) -> Option<String> {
        let some = !self.text.is_empty();
        let changed =
            some.then(|| format!("Changed by others since you last looked:\n{}", self.text));
        let forgotten = self.forgotten.then(|| FORGOTTEN.to_string());
        let said: Vec<String> = forgotten.into_iter().chain(changed).collect();
        (!said.is_empty()).then(|| said.join("\n\n"))
    }
}

/// `names` are those of the whole song. `about` is what the reply says of the text about it: that's never cut, so what doesn't
/// fit beside it is in the next look.
pub fn news(room: &Room, names: &Names, seen: &Seen, me: &Who, about: Option<&str>) -> News {
    let about = about.map_or(0, |about| about.chars().count());
    let most = FOR_CHANGES.saturating_sub(about).max(FEWEST_FOR_CHANGES);
    let changes = seen.news(room.stage.song(), me);
    let mut lines: Vec<String> = vec![];
    let (mut length, mut up_to) = (0, None);
    for change in &changes {
        let line = one_change(room, names, change);
        length += line.chars().count() + 1;
        if length > most && !lines.is_empty() {
            break;
        }
        lines.push(line);
        up_to = Some(change.number);
    }
    let left = changes.len() - lines.len();
    if left > 0 {
        lines.push(format!(
            "and {}, which your next look goes on with",
            counted(left, "more change")
        ));
    }
    News {
        text: lines.join("\n"),
        up_to,
        is_whole: left == 0,
        forgotten: seen.has_to_say_forgotten(),
    }
}

/// `#12 Robin: a darker bass. Bass/Filter.cutoff: 900 Hz → 400 Hz`
fn one_change(room: &Room, names: &Names, change: &Change) -> String {
    let who = (room.name_of)(&change.by.who);
    let lines = in_names_edit_takes(names, change, change.lines.clone());
    let title = match &lines[..] {
        // Without anyone's own words, the one line says it all. An undo's title has the number of what it undid.
        [one] if change.by.title.is_none() && change.undoes.is_empty() && lines != change.lines => {
            one.clone()
        }
        _ => title_of(room.stage.song(), change),
    };
    let text = format!("#{} {who}: {title}", change.number);
    let mut text = shortened(&text, ONE_TITLE);
    // With one line, dawai's own title says the same. But an undo's is about what it undid, in words for people. If the line has a
    // name and a value that `edit` takes, that's said too.
    let undo_set_it = !change.undoes.is_empty() && lines != change.lines;
    if change.by.title.is_some() || lines.len() > 1 || undo_set_it {
        for (n, line) in lines.iter().enumerate() {
            let left = lines.len() - n;
            if text.chars().count() + line.chars().count() > ONE_CHANGE {
                text.push_str(&format!("; and {left} more"));
                break;
            }
            text.push_str(if n == 0 { ". " } else { "; " });
            text.push_str(line);
        }
    }
    if let Some(undo) = room.stage.song().undone_by(change.number) {
        text.push_str(&format!(" (undone by #{undo})"));
    }
    for line in notes_changed::lines(room.stage.song(), names, change) {
        text.push_str("\n  ");
        text.push_str(&line);
    }
    text
}

/// How an outline begins, and all that `look` at `now` says: what's playing and where, what's wrong, what others changed, and
/// what's going on and waiting.
fn going_on(
    room: &Room,
    reading: &Reading,
    me: &Who,
    (about, news): (Option<String>, &News),
    is_first: bool,
) -> Vec<String> {
    let head = head(room, reading, me).into_iter();
    let head: Vec<String> = head.map(|line| shortened(&line, ONE_LINE)).collect();
    let mut start = vec![head.join("\n")];
    start.extend(about);
    if let Some(said) = news.said() {
        start.push(said);
    } else if !is_first {
        start.push("Nobody else has changed anything since you last looked.".into());
    }
    let waiting = waiting(reading);
    if !waiting.is_empty() {
        start.push(format!("Waiting to land:\n{}", waiting.join("\n")));
    }
    let players = all_players(room, reading);
    if !players.is_empty() {
        start.push(players.join("\n"));
    }
    if let Some(tries) = &room.tries {
        start.push(format!("Your private tries, not in the song: {tries}"));
    }
    start
}

/// `look` at `now`. An outline says what a track plays on its line, so here each that doesn't play the timeline has one.
pub fn now(
    room: &Room,
    reading: &Reading,
    me: &Who,
    said: (Option<String>, &News),
    is_first: bool,
) -> String {
    let mut all = going_on(room, reading, me, said, is_first);
    let away = away(room.stage);
    let mut plays: Vec<String> = away
        .iter()
        .take(MOST_PLAYING)
        .map(|line| shortened(with_what_it_plays(reading, line.track).trim_end(), ONE_LINE))
        .collect();
    if away.len() > plays.len() {
        plays.push(format!(
            "and {} more that don't play the timeline",
            away.len() - plays.len()
        ));
    }
    if !plays.is_empty() {
        // Right after where the song is.
        all.insert(1, plays.join("\n"));
    }
    all.join("\n\n")
}

/// All of it, in one reply. `bars` keeps to the clips on the timeline that play in them. `seen` is from before this reply.
pub fn outline(
    room: &Room,
    reading: &Reading,
    me: &Who,
    said: (Option<String>, &News),
    (is_first, seen): (bool, &Seen),
    bars: Option<(Ticks, Ticks)>,
) -> String {
    let mut start = going_on(room, reading, me, said, is_first);
    if let Some(versions) = &room.versions {
        // Right after where the song is.
        start.insert(1, versions.clone());
    }
    let length: usize = start.iter().map(|part| part.chars().count() + 2).sum();
    let left_for_around = FOR_THE_START.saturating_sub(length).max(FOR_AROUND);
    let around = around_the_tracks(reading, left_for_around);
    if !around.is_empty() {
        start.push(around.join("\n"));
    }
    let start = start.join("\n\n");
    let tracks = in_order(reading.song, Kind::Track);
    // Nothing is worked out after the first track that's too much for one reply. So a song with hundreds of them takes no longer
    // than what's said of it.
    let all = |clips| -> (Vec<String>, bool) {
        let (mut lines, mut length) = (vec![], start.chars().count() + 1);
        for id in &tracks {
            let line = track(reading, *id, clips, bars);
            length += line.chars().count() + 1;
            lines.push(line);
            if length > LONGEST {
                return (lines, false);
            }
        }
        (lines, true)
    };
    let whole = |tracks: &[String]| format!("{start}\n\n{}", tracks.join("\n"));
    let (with_clips, fits) = all(true);
    if fits {
        return whole(&with_clips);
    }
    // Clips go first: then each track only says how many it has.
    let (without_clips, may_fit) = all(false);
    let quoted_name = |id: &Id| quoted(&reading.names.name(*id));
    let without = format!(
        "{}\n\nThe clips are left out, because this is too long for one reply. look {{\"at\": [{}]}} shows a track's.",
        whole(&without_clips),
        tracks.first().map_or("\"main\"".into(), quoted_name),
    );
    if may_fit && without.chars().count() <= LONGEST {
        return without;
    }
    // Then tracks get one line each.
    let soloed: Vec<Id> = room.stage.soloed().into_iter().map(|one| one.0).collect();
    let (mut short, mut length, mut all_fit) = (vec![], start.chars().count() + 1, true);
    for id in &tracks {
        let line = short_track(reading, *id, &soloed, bars);
        length += line.chars().count() + 1;
        short.push(line);
        if length > LONGEST {
            all_fit = false;
            break;
        }
    }
    let short_note = |of: &Id| {
        format!(
            "\n\nSome tracks have a short line, with only their level and clips, and no clips are listed, because this is too long for one reply. look {{\"at\": [{}]}} shows a track in full.",
            quoted_name(of)
        )
    };
    let longest_note = tracks.iter().map(|id| short_note(id).chars().count()).max();
    let room_for_lines =
        LONGEST.saturating_sub(start.chars().count() + 2 + longest_note.unwrap_or(0));
    let size = |lines: &[String]| {
        lines
            .iter()
            .map(|line| line.chars().count() + 1)
            .sum::<usize>()
    };
    let mut length = size(&short);
    if all_fit && length <= room_for_lines + 1 {
        // As many as fit stay as they were. Those that others haven't changed are the first to be shortened, from the end.
        let changed = touched(reading.song, &seen.news(room.stage.song(), me));
        let mut lines: Vec<String> = tracks
            .iter()
            .map(|id| track(reading, *id, false, bars))
            .collect();
        length = size(&lines);
        let (theirs, others): (Vec<usize>, Vec<usize>) = (0..tracks.len())
            .rev()
            .partition(|n| changed.contains(&tracks[*n]));
        let mut first_short = tracks.len();
        for n in others.into_iter().chain(theirs) {
            if length <= room_for_lines + 1 {
                break;
            }
            length = length + short[n].chars().count() - lines[n].chars().count();
            lines[n] = short[n].clone();
            first_short = first_short.min(n);
        }
        let of = tracks.get(first_short).unwrap_or(&Id::MAIN);
        return whole(&lines) + &short_note(of);
    }
    // Far too many: the last ones are only named.
    let mut length = start.chars().count() + 1;
    let fits = short.iter().take_while(|track| {
        length += track.chars().count() + 1;
        length <= LONGEST - FOR_THE_REST
    });
    let fits = fits.count();
    let left: Vec<String> = tracks[fits..]
        .iter()
        .map(|id| reading.names.name(*id))
        .collect();
    format!(
        "{}\n\nCut here, because this is too long for one reply. The tracks above have a short line, with only their level and clips. {} left out: {}. look {{\"at\": [{}]}} shows one.",
        whole(&short[..fits]),
        counted(left.len(), "track"),
        shortened(&listed(&left), MOST_NAMES),
        left.first().map_or(String::new(), |name| quoted(name)),
    )
}

/// The tracks that these changes did something to.
fn touched(records: &Records, changes: &[&Change]) -> HashSet<Id> {
    let facts = changes.iter().flat_map(|change| &change.facts);
    let ids = facts.flat_map(|fact| {
        // What's gone is only known by what it was.
        let (id, was) = match fact {
            Fact::Gone(id, was) => (*id, Some(was)),
            fact => (fact.id(), records.get(fact.id())),
        };
        // A cable is on no track itself.
        let ends = ["in", "from", "to"].map(|field| was.and_then(|was| was.get(field)?.id()));
        ends.into_iter().flatten().chain([id])
    });
    ids.filter_map(|id| records.track_of(id)).collect()
}

/// A track in one line: what it plays, its level, whether it's muted or soloed, how many clips it has, and what's wrong. It
/// shows nothing in full, so it never counts as having seen the track.
fn short_track(reading: &Reading, id: Id, soloed: &[Id], bars: Option<(Ticks, Ticks)>) -> String {
    let mut parts = mix_parts(reading, id, true);
    if soloed.contains(&id) {
        parts.push("soloed".into());
    }
    if id != Id::MAIN {
        let where_from = if bars.is_some() { " in these bars" } else { "" };
        parts.push(match clips_on(reading, id, bars).len() {
            0 => format!("no clips{where_from}"),
            n => format!("{}{where_from}", counted(n, "clip")),
        });
    }
    let mut line = with_what_it_plays(reading, id) + &parts.join(", ");
    let failed = reading
        .failed()
        .filter(|one| reading.song.track_of(one.node) == Some(id))
        .map(|one| {
            let name = reading.names.name(one.node);
            format!("{name} failed, and is switched off")
        });
    let sound = connections(reading, id);
    for wrong in silent(reading, id, &sound)
        .into_iter()
        .map(String::from)
        .chain(failed)
    {
        line += ". ";
        line += &wrong;
    }
    line
}

/// The song itself, where it is, and who's here.
fn head(room: &Room, reading: &Reading, me: &Who) -> Vec<String> {
    let song = reading.song;
    let bars = reading.names.bars();
    let mut about = vec![];
    for kind in [Kind::Tempo, Kind::Signature] {
        let mut all: Vec<Id> = song.of(kind).map(|(id, _)| id).collect();
        all.sort_by_key(|id| time_in(song, *id, "at"));
        let each = all.iter().enumerate().map(|(n, id)| {
            let what = time_change(reading, *id);
            match n {
                0 => what,
                _ => format!("{what} from {}", reading.starts(*id)),
            }
        });
        let each: Vec<String> = each.collect();
        about.push(listed(&each));
    }
    let key = song.get(Id::SONG).and_then(|song| song.get("key")?.text());
    about.push(key.map_or("no key set".into(), str::to_string));
    let last = song.last_clip_ends();
    let mut end = match last {
        None => "Its timeline is empty".into(),
        Some(last) => format!("Its last clip ends at {}", bars.place(last)),
    };
    if let Some(set) = song.set_end() {
        let cut = match last > Some(set) {
            true => ", and nothing on the timeline is heard after that",
            false => "",
        };
        end = format!("Its end is set at {}{cut}. {end}", bars.place(set));
    }
    let at = bars.place(room.at);
    let playing = match room.is_playing {
        true => format!("Playing, at {at}"),
        // Where it stands is only worth a word if Play begins elsewhere.
        false => {
            let begins = room.stage.play_begins_at();
            let place = bars.place(begins);
            let marker = match begins == room.stage.play_marker() {
                true => ", the person's play marker",
                false => "", // the marker is after the end
            };
            match place == at {
                true => format!("Not playing. It would start at {at}"),
                false => {
                    format!("Not playing. It stands at {at}, and would start at {place}{marker}")
                }
            }
        }
    };
    let mut lines = vec![
        format!("{}: {}", shown_name(song, Id::SONG), about.join(", ")),
        format!("{playing}. {end}."),
    ];
    lines.extend(room.busy.as_ref().map(|busy| keeps_up(reading, busy)));
    lines.extend(played::since_your_last(room, me));
    lines.extend(room.volume.map(Volume::line));
    let unsaved = room.cant_save.as_ref();
    lines.extend(unsaved.map(|why| format!("Not being saved. {why}")));
    lines.extend(not_loaded(room, reading));
    lines.extend(failed(room, reading));
    lines.extend(looping(room, reading));
    lines.extend(going::lines(reading));
    // So that what's only still heard is called by its name below.
    let heard = (!reading.waiting.is_empty()).then(|| Names::and_heard(room.stage));
    let heard = heard.as_ref().unwrap_or(&reading.names);
    // An agent that reads only the top would take the timeline for what's heard.
    let away = away(room.stage);
    let names: Vec<String> = away
        .iter()
        .map(|line| shown_name(heard.records_with(line.track), line.track))
        .collect();
    if !names.is_empty() {
        let dont = if names.len() == 1 { "doesn't" } else { "don't" };
        lines.push(format!(
            "{} {dont} play the timeline now.",
            together(&names)
        ));
    }
    lines.extend(soloed(room, me));
    let chosen = room.chosen.as_ref();
    lines.extend(chosen.and_then(|chosen| chosen::line(room, reading, chosen)));
    lines.extend(recorded(room, heard));
    let moved = reading.taken.iter();
    let moved: Vec<String> = moved
        .map(|line| heard.setting(line.node, &line.setting))
        .collect();
    if !moved.is_empty() {
        lines.push(format!(
            "Moved live, so not as the song has it now: {}.",
            together(&moved)
        ));
    }
    lines.extend(tempo::moved(room.stage, room.name_of));
    if !room.here.is_empty() {
        let me = (room.name_of)(me);
        let here = room
            .here
            .iter()
            .map(|name| match me.strip_suffix(" (you)") {
                Some(mine) if mine == name => me.clone(),
                _ => name.clone(),
            });
        let here: Vec<String> = here.collect();
        lines.push(format!("Agents here: {}", here.join(", ")));
    }
    lines
}

/// `The person is recording knob moves into automation: Drums/Filter.cutoff in the song and Bass/Filter.cutoff in Answer.`
fn recorded(room: &Room, names: &Names) -> Option<String> {
    let now = room.stage.recording()?;
    let who = crate::about::capital(&(room.name_of)(&now.who));
    let each = now.writing.iter().map(|one| {
        let place = one.clip.map_or("the song".into(), |clip| names.name(clip));
        format!("{} in {place}", names.setting(one.node, &one.setting))
    });
    let each: Vec<String> = each.collect();
    Some(match each.is_empty() {
        true => format!(
            "{who} is recording knob moves into automation. None is being recorded right now."
        ),
        false => format!(
            "{who} is recording knob moves into automation: {}.",
            together(&each)
        ),
    })
}

/// Who's soloed, so that nobody takes what's heard for the whole song.
fn soloed(room: &Room, me: &Who) -> Option<String> {
    let all = solo::in_order(room.stage.soloed(), me);
    if all.is_empty() {
        return None;
    }
    let names = Names::and_heard(room.stage);
    let track = |id| shortened(&shown_name(names.records_with(id), id), ONE_NAME);
    let list = solo::listed(&all, track, |who| (room.name_of)(who));
    let mut line = format!(
        "Soloed: {}. {} `hear` measures the song as if nothing were soloed.",
        shortened(&list, MOST_SOLOED),
        solo::only(all.len())
    );
    if let Some(muted) = solo::muted(&names, &all) {
        line += &format!(" {muted}");
    }
    Some(line)
}

/// That the Mac can hardly keep up, or not at all. What to do about it is for the person to choose, so an agent is told to tell them.
fn keeps_up(reading: &Reading, busy: &Busy) -> String {
    let there = busy
        .tracks
        .iter()
        .filter(|id| reading.song.get(**id).is_some());
    let names: Vec<String> = there
        .map(|id| shortened(&reading.names.name(*id), ONE_NAME))
        .collect();
    let most = match names.len() {
        0 => String::new(),
        1 => format!(" {} uses the most.", names[0]),
        _ => format!(" {} use the most.", together(&names)),
    };
    match busy.how {
        HowBusy::Nearly => format!(
            "This Mac can hardly keep up with the song.{most} If more is added, the sound may break up."
        ),
        HowBusy::Breaking => format!(
            "The sound is breaking up, because this Mac can't keep up with the song.{most} Tell the person, and offer to switch off an effect or take out a track: that uses less."
        ),
        HowBusy::NotTheSong => "The sound is breaking up, but not because of the song: it uses less than half of what this Mac can give it. Tell the person that another app may be the cause. Don't change the song because of it.".into(),
    }
}

/// The samples whose recording can't be heard, so that nobody has to guess why a drum is silent. First those that won't come by
/// themselves.
fn not_loaded(room: &Room, reading: &Reading) -> Vec<String> {
    let all = room.not_loaded.iter();
    let (loading, gone): (Vec<_>, Vec<_>) = all.partition(|(_, why)| *why == NotHere::Loading);
    let some = |mut names: Vec<String>| {
        if names.len() > MOST_NOT_LOADED {
            let more = names.split_off(MOST_NOT_LOADED).len();
            names.push(format!("{more} more"));
        }
        few(&names)
    };
    let name = |id| shortened(&shown_name(reading.song, id), ONE_NAME);
    let mut lines = vec![];
    if !gone.is_empty() {
        let mut line = match gone[..] {
            [(id, why)] => format!("The sample {} can't be heard: {}.", name(*id), why.it_is()),
            _ => {
                let named = gone.iter();
                let named = named.map(|(id, why)| format!("{} ({})", name(*id), why.word()));
                let named = some(named.collect());
                format!("These samples can't be heard: {named}.")
            }
        };
        if gone.iter().any(|(_, why)| *why == NotHere::Missing) {
            line += " Ask the person where the file is, and bring it in again: see \"sound file\" in find.";
        }
        lines.push(line);
    }
    if !loading.is_empty() {
        let names = loading.iter().map(|(id, _)| name(*id)).collect();
        lines.push(format!("Still loading: {}.", some(names)));
    }
    lines
}

/// The nodes that nobody hears, because they failed.
fn failed(room: &Room, reading: &Reading) -> Option<String> {
    let mut names: Vec<String> = reading
        .failed()
        .map(|one| reading.names.name(one.node))
        .collect();
    let again = how_to_restart(names.first()?);
    if names.len() > MOST_FAILED {
        let more = names.split_off(MOST_FAILED).len();
        names.push(format!("{more} more"));
    }
    let failed = format!("Failed while it played, and switched off: {}.", few(&names));
    // The next Play gives them all another try anyway.
    Some(match room.is_playing {
        true => format!("{failed} {again}"),
        false => failed,
    })
}

/// The bars that go round, or did, and those that will.
fn looping(room: &Room, reading: &Reading) -> Vec<String> {
    let stage = room.stage;
    let bars = |band| bars_in_words(stage.time_map(), band);
    let now = stage.looping().map(|now| {
        let (bars, by) = (bars((now.from, now.to)), (room.name_of)(&now.by));
        let goes_round = || stage.goes_round_now().is_some();
        match now.is_on {
            true if goes_round() => format!("Looping {bars}, set by {by}."),
            true => {
                let is = match stage.course().goes_round() {
                    Some(_) => "before",
                    None => "after",
                };
                format!("The loop of {bars} is on, set by {by}. The song is {is} it.")
            }
            false => format!("The loop of {bars} is off. {by} set it."),
        }
    });
    let next = reading.waiting.iter().find_map(|one| {
        let loops = one.acts.iter().find_map(|act| match act {
            Act::Loop(loops) if loops.starts() => Some(*loops),
            _ => None,
        })?;
        let bars = bars(stage.band_of(loops)?);
        let starts = if bars.starts_with("bars") {
            "start"
        } else {
            "starts"
        };
        let at = Bars::of_song(reading.sound).bar(one.lands?.song);
        let by = (room.name_of)(&one.who);
        let first = bars.replacen('b', "B", 1);
        Some(format!(
            "{first} {starts} looping at bar {at}, asked for by {by}."
        ))
    });
    now.into_iter().chain(next).collect()
}

/// `124 bpm`, or `7/8`.
pub fn time_change(reading: &Reading, id: Id) -> String {
    let field = |field| reading.song.value(id, field);
    let shown = |name| field(name).map_or(String::new(), |value| value.to_string());
    if id.kind() == Kind::Signature {
        return format!("{}/{}", shown("top"), shown("bottom"));
    }
    let glides = field("then").as_ref().and_then(Value::text) == Some("line");
    let glides = if glides { " gliding to the next" } else { "" };
    format!("{} bpm{glides}", shown("bpm"))
}

/// Where a clip on the timeline ends.
pub fn ends(reading: &Reading, clip: Id) -> Option<Ticks> {
    let time = |field| time_in(reading.song, clip, field);
    Some(Ticks(time("at")?.0 + time("for")?.0))
}

/// One line for each change that isn't heard yet.
pub fn waiting(reading: &Reading) -> Vec<String> {
    // Nothing waits in a song that has no room around it.
    let mut all: Vec<&Waiting> = reading.waiting.iter().collect();
    if let Some(room) = reading.room {
        all.retain(|one| !room.stage.is_settled(one.number));
        // So one that's undone already never pushes out one that's still coming.
        all.sort_by_key(|one| one.undone_by.is_some());
    }
    let lines = reading.room.into_iter().flat_map(|room| {
        let some = all.iter().take(MOST_WAITING);
        some.map(|one| waits(room, reading, one))
    });
    let mut length = 0;
    let lines = lines.take_while(|line| {
        length += line.chars().count() + 1;
        length <= FOR_WAITING
    });
    let mut lines: Vec<String> = lines.collect();
    if all.len() > lines.len() {
        lines.push(format!("and {} more", all.len() - lines.len()));
    }
    lines
}

/// `#415 Juniper: a darker bass, at 33|1, in 1.97 s, undone by #417`
fn waits(room: &Room, reading: &Reading, one: &Waiting) -> String {
    let when = match one.lands {
        Some(place) => {
            // The bars that are sounding, because that's where it lands.
            let bars = Bars::of_song(reading.sound).place(place.song);
            let seconds = room.stage.seconds_until(place).max(0.0);
            match room.is_playing {
                true => format!("at {bars}, in {} s", (seconds * 100.0).round() / 100.0),
                false => format!("at {bars}, once it plays"),
            }
        }
        None if one.ends_first.is_some() => format!("{}, after the song's end", one.asked),
        None if one.held => {
            let changes = one.needs.iter().map(|number| format!("#{number}"));
            let records = room.stage.song().records();
            let files = one.loading.iter();
            let files = files.map(|file| format!("{} to load", recording(records, file)));
            let all: Vec<String> = changes.chain(files).collect();
            format!("waiting for {}", listed(&all))
        }
        None => match while_looping(room.stage) {
            Some(bars) => format!("{}, not {bars}", one.asked),
            None => one.asked.to_string(),
        },
    };
    let who = (room.name_of)(&one.who);
    let song = room.stage.song();
    let change = song.change(one.number);
    // A cue is waiting too, and isn't a change.
    let title = change.map_or_else(|| one.title.clone(), |change| title_of(song, change));
    let title = shortened(&format!("#{} {who}: {title}", one.number), ONE_TITLE);
    let undo = one.undone_by.as_ref();
    let undone = undo.map_or(String::new(), |undo| {
        format!(", undone by #{}", undo.number)
    });
    format!("{title}, {}{undone}", shortened(&when, ONE_TITLE))
}

/// `gaps, a player on Drums/Four: running`, for each of them.
fn all_players(room: &Room, reading: &Reading) -> Vec<String> {
    let song = reading.song;
    let all: Vec<Id> = song.of(Kind::Player).map(|(id, _)| id).collect();
    let line = |id: &Id| {
        let on = players::on_called(song, &reading.names, *id);
        let is = players::in_short(room.stage, *id);
        format!("{}, a player on {on}: {is}", shown_name(song, *id))
    };
    let mut lines: Vec<String> = all.iter().take(MOST_PLAYERS).map(line).collect();
    if all.len() > MOST_PLAYERS {
        let more = all.len() - MOST_PLAYERS;
        lines.push(format!(
            "And {more} more: look {{\"at\": [\"players\"]}} shows them all"
        ));
    }
    lines
}

/// Macros, sections, rows and samples: a line for each sort there is, and no more characters than `room`.
fn around_the_tracks(reading: &Reading, mut room: usize) -> Vec<String> {
    let song = reading.song;
    let of = |kind| song.of(kind).map(|(id, _)| reading.short(id)).collect();
    let macros = inside(song, Id::SONG, Kind::Node).map(|id| knob(reading, id));
    let rows = in_order(song, Kind::Row).into_iter();
    let rows = rows.map(|id| reading.short(id)).collect();
    // `at` is what shows all of them, if there are too many for a line.
    let sorts: [(&str, &str, Vec<String>); 4] = [
        ("Macros", "macros", macros.collect()),
        ("Sections", "song", sections(reading)),
        ("Rows of the grid", "song", rows),
        ("Samples", "samples", of(Kind::Sample)),
    ];
    let mut lines = vec![];
    for (n, (name, at, all)) in sorts.iter().enumerate() {
        if all.is_empty() {
            continue;
        }
        let share = room / (sorts.len() - n);
        let mut line = format!(
            "{name}: {}",
            some_of(all, at, share.saturating_sub(AROUND_A_LIST))
        );
        // Or "in Row 1" would sound as if it's heard. If something plays, its track says so.
        let any = |room: &Room| {
            let mut lines = away(room.stage).into_iter();
            lines.any(|line| matches!(line.plays, OnTrack::Clip { .. }) && !line.is_gone)
        };
        if *name == "Rows of the grid" && !reading.room.is_some_and(any) {
            line.push_str(". Nothing in the grid is playing.");
        }
        room = room.saturating_sub(line.chars().count() + 1);
        lines.push(line);
    }
    lines
}

/// `Energy, Space and 3 more: look {"at": ["macros"]}`: as many as fit in this many characters.
fn some_of(all: &[String], at: &str, most: usize) -> String {
    let mut length = 0;
    let fits = all.iter().take(MOST_LISTED).take_while(|one| {
        length += one.chars().count() + 2;
        length <= most
    });
    let fits = fits.count();
    let more = format!(": look {{\"at\": [\"{at}\"]}}");
    match all.len() - fits.max(1) {
        // The first is too long by itself.
        0 if fits == 0 => format!("{}{more}", shortened(&all[0], most.max(1))),
        left if fits == 0 => {
            format!("{} and {left} more{more}", shortened(&all[0], most.max(1)))
        }
        0 => all.join(", "),
        left => format!("{} and {left} more{more}", all[..fits].join(", ")),
    }
}

/// `Verse (s5) from 17|1`
pub fn sections(reading: &Reading) -> Vec<String> {
    let mut all: Vec<Id> = reading.song.of(Kind::Section).map(|(id, _)| id).collect();
    all.sort_by_key(|id| time_in(reading.song, *id, "at"));
    let all = all.into_iter();
    all.map(|id| format!("{} from {}", reading.short(id), reading.starts(id)))
        .collect()
}

/// `Energy (n77) 35 %, moves Bass/Filter.cutoff +12 st`
pub fn knob(reading: &Reading, id: Id) -> String {
    let settings = info(reading.song, id).map_or(&[][..], |info| &info.settings);
    let value = match settings {
        [one] => reading.state(id, one),
        several => {
            let each = several.iter().map(|setting| reading.setting(id, setting));
            each.collect::<Vec<_>>().join(", ")
        }
    };
    let moves = match &reading.moves(id)[..] {
        [] => "moves nothing yet".into(),
        some => format!("moves {}", listed(some)),
    };
    format!("{} {value}, {moves}", reading.short(id))
}

/// `level -6 dB, pan 20 %, muted, goes to Drum bus`: only what isn't as it usually is.
pub fn mix(reading: &Reading, track: Id) -> String {
    mix_parts(reading, track, false).join(", ")
}

/// With `short`, only its level, and that it's muted or goes nowhere.
fn mix_parts(reading: &Reading, track: Id, short: bool) -> Vec<String> {
    let mut parts = vec![];
    for part in [Part::Level, Part::Mute] {
        let Some(node) = reading.song.own_node(track, part) else {
            continue;
        };
        let info = info(reading.song, node);
        for setting in info.iter().flat_map(|info| &info.settings) {
            let words = reading.setting(node, setting);
            let start = reading.value(Some(setting), setting.start.as_ref());
            // Its level is always worth saying.
            if words == "mute on" {
                parts.push("muted".into());
            } else if setting.id == "level" || !short && words != format!("{} {start}", setting.id)
            {
                parts.push(words);
            }
        }
    }
    if reading.song.goes_nowhere(track) {
        parts.push("goes nowhere, so nobody hears it".into());
    }
    let to = reading.goes_to(track);
    let elsewhere = to.iter().any(|to| *to != Id::MAIN);
    if elsewhere && !short {
        let names: Vec<String> = to.iter().map(|to| reading.names.name(*to)).collect();
        parts.push(format!("goes to {}", listed(&names)));
    }
    if reading.is_new(track) && !short {
        parts.push("not heard yet".into());
    }
    parts
}

/// What a track does, a line for each part of it.
fn track(reading: &Reading, id: Id, clips: bool, bars: Option<(Ticks, Ticks)>) -> String {
    let mut lines = vec![with_what_it_plays(reading, id) + &mix(reading, id)];
    lines.extend(patch(reading, id));
    let automated: Vec<String> = settings_with_curves(reading, id);
    if !automated.is_empty() {
        lines.push(format!("Automated: {}", automated.join("; ")));
    }
    let all = clips_on(reading, id, bars);
    if clips && !all.is_empty() {
        let each: Vec<String> = all
            .iter()
            .map(|clip| clip_in_short(reading, *clip))
            .collect();
        lines.push(format!("Clips: {}", each.join("; ")));
    } else if id != Id::MAIN {
        let where_from = if bars.is_some() { " in these bars" } else { "" };
        lines.push(match all.len() {
            0 => format!("No clips{where_from}"),
            n => format!("{}{where_from}", counted(n, "clip")),
        });
    }
    lines.join("\n  ")
}

/// Its clips: those on the timeline that play in `bars`, and without `bars` those in the grid too.
fn clips_on(reading: &Reading, track: Id, bars: Option<(Ticks, Ticks)>) -> Vec<Id> {
    let plays = |clip: &Id| {
        let start = time_in(reading.song, *clip, "at");
        bars.is_none_or(|(from, to)| start < Some(to) && ends(reading, *clip) > Some(from))
    };
    let on_timeline = timeline(reading.song, track).into_iter();
    let mut all: Vec<Id> = on_timeline.filter(plays).collect();
    if bars.is_none() {
        let grid = inside(reading.song, track, Kind::Clip);
        all.extend(grid.filter(|clip| time_in(reading.song, *clip, "at").is_none()));
    }
    all
}

/// How a track's line begins: `Bass (t1): `, and `plays Answer from the grid since bar 13, by Juniper. ` if it does.
pub fn with_what_it_plays(reading: &Reading, track: Id) -> String {
    let short = reading.short(track);
    let room = reading.room;
    let plays = room.and_then(|room| {
        let playing = reading.playing.get_or_init(|| Playing::of(room.stage));
        performed::on_track(room.stage, playing, track, room.name_of)
    });
    plays.map_or(format!("{short}: "), |plays| format!("{short}: {plays}. "))
}

/// The way sound goes, what's in each box, what moves what, triggers and sends. And what's no use yet.
pub fn patch(reading: &Reading, track: Id) -> Vec<String> {
    let mut lines = connections(reading, track);
    let unused: Vec<String> = unused(reading, track)
        .into_iter()
        .map(|id| reading.short(id))
        .collect();
    if !unused.is_empty() {
        lines.push(format!("Connected to nothing: {}", listed(&unused)));
    }
    let silent = silent(reading, track, &lines);
    lines.extend(silent.into_iter().map(String::from));
    lines
}

/// Why nothing comes out of it, if it's for want of anything to hear. `sound` are its [`connections`].
fn silent(reading: &Reading, track: Id, sound: &[String]) -> Vec<&'static str> {
    let mut why = vec![];
    if !makes_sound(sound) && track != Id::MAIN {
        why.push("Nothing on it makes a sound yet");
    }
    if reading.waits_for_sound(track) {
        why.push("Nothing goes into it, so it's silent");
    }
    why
}

/// Whether these lines of [`connections`] have any sound in them.
pub fn makes_sound(lines: &[String]) -> bool {
    lines.iter().any(|line| line.starts_with("Sound: "))
}

/// Everything on a track, in its boxes too, that's connected to nothing.
pub fn unused(reading: &Reading, track: Id) -> Vec<Id> {
    let boxes = inside(reading.song, track, Kind::Node);
    let boxes = boxes.filter(|id| info(reading.song, *id).is_some_and(|info| info.holds_nodes));
    let all = std::iter::once(track).chain(boxes);
    all.flat_map(|holder| reading.unused(holder)).collect()
}

/// A line for each rack on a track, with its knobs, in the order the sound goes through them. `sound` are the lines
/// that show that.
fn racks(reading: &Reading, track: Id, sound: &[String]) -> Vec<String> {
    let mut racks: Vec<Id> = inside(reading.song, track, Kind::Rack).collect();
    racks.sort_by_key(|rack| (first_in(sound, *rack), *rack));
    let racks = racks.into_iter().map(|rack| {
        let held = members(reading.song, rack).into_iter();
        let (knobs, others): (Vec<Id>, Vec<Id>) = held.partition(|id| is_macro(reading.song, *id));
        let knobs = knobs.into_iter().map(|id| {
            let value = info(reading.song, id).and_then(|info| info.settings.first());
            let value = value.map_or(String::new(), |one| reading.state(id, one));
            let pinned = match reading.song.value(id, "pinned") {
                Some(_) => ", pinned",
                None => "",
            };
            format!("{} {value}{pinned}", reading.short(id))
        });
        let knobs: Vec<String> = knobs.collect();
        let knobs = match knobs.is_empty() {
            true => "no knobs yet".into(),
            false => format!("knobs {}", listed(&knobs)),
        };
        // What no sound goes through isn't in the lines above.
        let unsaid = others
            .iter()
            .filter(|id| first_in(sound, **id) == usize::MAX);
        let unsaid: Vec<String> = unsaid.map(|id| reading.short(*id)).collect();
        let also = match unsaid.is_empty() {
            true => String::new(),
            false => format!(". Also in it: {}", listed(&unsaid)),
        };
        format!("Rack {}: {knobs}{also}", reading.rack_in_flow(rack, true))
    });
    racks.collect()
}

/// Where something is first named in these lines, by its id in brackets.
pub fn first_in(lines: &[String], id: Id) -> usize {
    let all = lines.join("\n");
    let at = [")", ","].map(|end| all.find(&format!("({id}{end}")));
    at.into_iter().flatten().min().unwrap_or(usize::MAX)
}

/// The way sound goes, what's in each box, what moves what, triggers and sends.
pub fn connections(reading: &Reading, track: Id) -> Vec<String> {
    let song = reading.song;
    let mut lines = vec![];
    let mut holders = vec![track];
    while let Some(holder) = holders.pop() {
        for flow in reading.flow(holder) {
            lines.push(match holder == track {
                true => format!("Sound: {flow}"),
                false => format!("In {}: {flow}", shown_name(song, holder)),
            });
        }
        if holder == track {
            lines.extend(racks(reading, track, &lines));
        }
        let mut nodes: Vec<Id> = inside(song, holder, Kind::Node).collect();
        let is_box = |id: &Id| info(song, *id).is_some_and(|info| info.holds_nodes);
        for id in &nodes {
            let moves = reading.moves(*id);
            if !moves.is_empty() {
                lines.push(format!("{} moves {}", reading.short(*id), listed(&moves)));
            }
            let triggers = reading.triggers(*id);
            if !triggers.is_empty() {
                let triggers = listed(&triggers);
                lines.push(format!("{} triggers {triggers}", reading.short(*id)));
            }
        }
        nodes.retain(is_box);
        nodes.sort_by_key(|id| Reverse(*id));
        holders.extend(nodes);
    }
    let moves = reading.moves(track);
    if !moves.is_empty() {
        lines.push(format!("Its sound moves {}", listed(&moves)));
    }
    let triggers = reading.triggers(track);
    if !triggers.is_empty() {
        lines.push(format!("Its sound triggers {}", listed(&triggers)));
    }
    for send in reading.sends(track) {
        let level = info(song, send.node).and_then(|info| info.settings.first());
        let level = level.map_or(String::new(), |level| {
            let value = reading.now(send.node, level);
            format!(
                " at {value}: {}",
                reading.names.setting(send.node, level.id)
            )
        });
        let tap = send.tap.map_or("", |_| ", from before its level");
        lines.push(format!(
            "Sends to {}{level}{tap}",
            reading.names.name(send.to)
        ));
    }
    lines
}

/// `Bass/Filter.cutoff in the song and Bass/Hook`, for each setting on a track that a curve moves.
fn settings_with_curves(reading: &Reading, track: Id) -> Vec<String> {
    // Only the curves of what's on it: going through all of the song's for each track takes long in a large song.
    let (mut nodes, mut next) = (vec![track], 0);
    while let Some(holder) = nodes.get(next).copied() {
        next += 1;
        nodes.extend(inside(reading.song, holder, Kind::Node));
    }
    let curves = nodes.into_iter();
    let curves = curves.flat_map(|node| reading.song.naming_of(node, Kind::Curve));
    let curves: BTreeSet<Id> = curves.collect();
    let (mut all, mut seen) = (vec![], HashSet::new());
    for curve in curves.into_iter().filter_map(|id| reading.song.get(id)) {
        let node = curve.get("node").and_then(Value::id);
        let setting = curve.get("setting").and_then(Value::text);
        // The same setting can have one in each clip.
        if let Some((node, setting)) = node.zip(setting).filter(|one| seen.insert(*one)) {
            let name = reading.names.setting(node, setting);
            let places = few(&reading.automated_in(node, setting));
            let line = format!("{name} in {places}");
            if !all.contains(&line) {
                all.push(line);
            }
        }
    }
    all
}

/// `Loop (c31) 17|1 to 25|1, 12 notes`, or `Idea (c32) in Row 2, 6 notes`.
pub fn clip_in_short(reading: &Reading, id: Id) -> String {
    let notes = reading.song.naming_of(id, Kind::Note).count();
    let end = ends(reading, id).map(|end| reading.names.bars().place(end));
    let place = match end {
        Some(end) => format!("{} to {end}", reading.starts(id)),
        None => reading.names.clip_place(id),
    };
    let new = if reading.is_new(id) {
        ", not heard yet"
    } else {
        ""
    };
    format!(
        "{} {place}, {}{new}",
        reading.short(id),
        counted(notes, "note")
    )
}
