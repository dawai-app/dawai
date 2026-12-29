//! What a change did, in words: a title and a line for each thing changed.
//!
//! One maker for every change. It only knows the kinds of record and what the list of nodes says, so
//! a new node gets its words for free. A new kind may need a word or two in `made` and `subject`.
use crate::value::Field;
use crate::{Change, Deed, Fact, Hold, Id, KINDS, Kind, Part, Records, Setting};
use std::collections::HashSet;

mod deeds;
mod items;
mod names;
mod room;
use items::{Did, Item, Items, Small};
pub(crate) use names::Side::{self, After, Before};
pub(crate) use names::Sides;
pub(crate) use names::capital;
pub(crate) use names::short;
use names::{cut_at, in_words};

const LONGEST: usize = 200;
const MOST_LINES: usize = 10;

/// What a change did, for a person or an agent. No title or line is over 200 characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// It goes after a person's name: `changed Bass Cutoff from 400 Hz to 900 Hz`.
    pub title: String,
    /// Such as `Bass/Answer: 4 notes → 16`. At most ten, and then how many more there are.
    pub lines: Vec<String>,
}

/// Puts facts in words, from them and the song just after them. The facts can be those of several
/// changes, one after the other: only what's different in the end is told.
pub fn what_changed(records: &Records, facts: &[Fact]) -> Words {
    what_was_done(records, facts, None)
}

/// The title for facts from longer ago. What they set is told as they left it.
pub(crate) fn what_changed_then(records: &Records, facts: &[Fact]) -> String {
    let items = Items::between(Sides::as_they_left_it(records, facts), facts, false);
    cut(&items.title_of_all())
}

/// The title for facts that made this one thing and then only set it, whether or not it's still there. Nothing if they made or
/// changed anything else that's told, or if what it was on is gone.
pub(crate) fn what_was_made(records: &Records, facts: &[Fact], id: Id) -> Option<String> {
    let items = Items::between(Sides::as_they_left_it(records, facts), facts, false);
    let is_it = match items.all[..] {
        [Item::Made(made)] => made == id,
        [Item::Small(small)] => (small.added, small.changed, small.deleted) == (1, 0, 0),
        _ => false,
    };
    let owner = items.sides.owner(After, id);
    let is_on_something = owner.is_none_or(|owner| records.get(owner).is_some());
    (is_it && is_on_something).then(|| cut(&items.title_of_all()))
}

/// The title for facts that gave a track a new sound that plays a sample, and a clip: `added Chop to Track 2, with its clip`. It's
/// one drop of a sample on an empty slot. Nothing if they did anything else that's told, or if the track is gone.
pub(crate) fn what_sound_and_clip(records: &Records, facts: &[Fact]) -> Option<String> {
    let items = Items::between(Sides::as_they_left_it(records, facts), facts, false);
    let sides = &items.sides;
    let mut clips = sides.touched().filter(|id| id.kind() == Kind::Clip);
    let (Some(clip), None) = (clips.next(), clips.next()) else {
        return None;
    };
    // With no scenes yet, it got a new one.
    let its = [Some(clip), sides.named(After, clip, "row")];
    let is_the_clip = |item: &Item| matches!(item, Item::Made(id) if its.contains(&Some(*id)));
    if !items.all.iter().any(is_the_clip) {
        return None;
    }
    let rest = items.all.iter().filter(|item| !is_the_clip(item));
    let rest: Vec<&Item> = rest.collect();
    let node = match rest[..] {
        [Item::Made(node)] => *node,
        [one, two] => items.sound_with_its_sample(one, two)?,
        _ => return None,
    };
    let sample = *items.samples_in(node).first()?;
    let track = sides.owner(After, node)?;
    let is_on_it = node.kind() == Kind::Node && sides.owner(After, clip) == Some(track);
    (is_on_it && records.get(track).is_some()).then(|| {
        let [sample, track] = [sample, track].map(|id| sides.name(After, id));
        cut(&format!("added {sample} to {track}, with its clip"))
    })
}

/// As [`what_changed`], for an edit that was one larger action, if it's known which.
pub(crate) fn what_was_done(records: &Records, facts: &[Fact], deed: Option<&Deed>) -> Words {
    let items = Items::new(records, facts, false);
    let title = deed.and_then(|deed| items.title_of_deed(deed));
    let title = title.unwrap_or_else(|| items.title_of_all());
    Words {
        title: cut(&title),
        lines: items.lines(facts),
    }
}

/// The lines for an undo. Its title is about what it undoes, and what it brings back isn't a copy,
/// even if there's another just like it.
pub(crate) fn what_an_undo_changed(records: &Records, facts: &[Fact]) -> Vec<String> {
    Items::new(records, facts, true).lines(facts)
}

/// The same without what it did to cables, for whoever is shown where everything goes now. That can be nothing at all.
pub fn what_an_undo_changed_but_cables(records: &Records, facts: &[Fact]) -> Vec<String> {
    let mut items = Items::new(records, facts, true);
    items.all.retain(|item| !item.is_a_cable());
    match items.all.is_empty() {
        true => vec![],
        // Which tracks go nowhere now is shown there as well.
        false => items.lines(&[]),
    }
}

/// A line that says what one field or setting was and what it is, for whoever calls it something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromTo {
    pub id: Id,
    /// A setting of a node, and not a field of its own such as `for`.
    pub is_setting: bool,
    pub name: &'static str,
    /// `400 Hz → 900 Hz`, which is what the line ends in.
    pub values: String,
}

/// Which lines of a change say that, in the order they come in. The values are what the change did, whatever came after it.
/// Something that's gone since isn't in it.
pub fn from_to_lines(now: &Records, change: &Change) -> Vec<FromTo> {
    let facts = &change.facts;
    let sides = Sides::as_they_left_it(now, facts);
    let items = Items::between(sides, facts, !change.undoes.is_empty());
    let all = items.all.iter().filter_map(|item| match *item {
        Item::Field(id, field) if says_from_to(id, field) => Some(FromTo {
            id,
            is_setting: field.setting,
            name: field.name,
            values: items.from_to(id, field),
        }),
        _ => None,
    });
    all.collect()
}

/// Whether the line about a field has both values. The numbers behind an order say nothing, and code and the text about the
/// song are too long.
fn says_from_to(id: Id, field: Field) -> bool {
    let glides = id.kind() == Kind::Tempo && field.is("then");
    let is_a_macros = id.kind() == Kind::Node && ["tempo", "rack", "pinned"].contains(&field.name);
    let is_a_racks = id.kind() == Kind::Rack && field.is("on");
    !glides
        && !is_a_macros
        && !is_a_racks
        && (field.setting || !["name", "order", "code", "about"].contains(&field.name))
}

/// What a person calls something that's behind a refusal: `Bass Cutoff`, or `"Answer" on Bass`. If it's
/// gone, these are the facts that removed it. Nothing for a point or a line of a list, or if it isn't in
/// either.
pub(crate) fn full_name(
    records: &Records,
    facts: &[Fact],
    id: Id,
    field: Option<&str>,
) -> Option<String> {
    let sides = Sides::new(records, facts);
    let side = sides.there(id);
    sides.get(side, id)?;
    let setting = field.and_then(|field| field.strip_prefix("set."));
    match (id.kind(), setting) {
        (Kind::Node, Some(setting)) => Some(sides.setting_name(side, id, setting)),
        (Kind::Note, _) => Some(sides.small_thing(side, id)),
        (Kind::Point | Kind::Entry, _) => None,
        _ => Some(sides.subject(side, id)),
    }
}

/// What a person calls a setting: the name its node gives it, or else its id in words, `turned_down` as `Turned down`.
/// Everything that shows a setting asks this, so a window and History can't differ.
pub fn name_of_setting(setting: &Setting) -> String {
    match setting.shown {
        Some(shown) => shown.into(),
        None => capital(&in_words(setting.id)),
    }
}

/// The same inside a sentence: `pre-delay`, but `FM amount`.
pub fn setting_in_a_sentence(setting: &Setting) -> String {
    let name = name_of_setting(setting);
    let mut rest = name.chars();
    let first = rest.next();
    match first {
        Some(first) if !rest.clone().next().is_some_and(char::is_uppercase) => {
            first.to_lowercase().chain(rest).collect()
        }
        _ => name,
    }
}

pub(crate) fn cut(text: &str) -> String {
    cut_at(text, LONGEST)
}

impl Items<'_> {
    fn title_of_all(&self) -> String {
        match &self.all[..] {
            [] => "changed nothing in the end".into(),
            [one] => self.title(one),
            several => self.title_of_several(several),
        }
    }

    fn title(&self, item: &Item) -> String {
        let sides = &self.sides;
        match *item {
            Item::Made(id) => self.made(After, id),
            Item::Gone(id) => self.made(Before, id),
            Item::Field(id, field) => self.field_title(id, field),
            Item::Moved(id) => self.moved(id),
            Item::Rewired(id) => {
                let [was, is] = [Before, After].map(|side| sides.ends(side, id));
                let instead = if was[0] == is[0] {
                    was[1].clone()
                } else {
                    was.join(" to ")
                };
                format!("connected {} instead of {instead}", is.join(" to "))
            }
            Item::Swapped(id) => {
                let is = sides.get(After, id).and_then(|r| r.get("is")?.text());
                let is = capital(&in_words(is.unwrap_or("another")));
                format!("swapped {} for {is}", sides.subject(Before, id))
            }
            Item::Small(small) => self.small_title(&small),
        }
    }

    /// `added Phaser to Bass`, or `removed Phaser from Bass`.
    fn made(&self, side: Side, id: Id) -> String {
        let sides = &self.sides;
        let (did, to) = match side {
            After => ("added", "to"),
            Before => ("removed", "from"),
        };
        let name = || sides.name(side, id);
        let on_track = |what: String| match sides.track(side, id) {
            Some(track) => format!("{did} {what} {to} {}", sides.name(side, track)),
            None => format!("{did} {what}"),
        };
        match id.kind() {
            Kind::Clip => match self.copied_from(side, id) {
                Some(old) => {
                    let old = sides.subject(After, old);
                    format!("copied {old} to {}", self.clip_place(After, id))
                }
                None => on_track(format!("the clip \"{}\"", name())),
            },
            Kind::Node => match (side, self.send_between(side, id)) {
                (After, Some([from, to])) => format!("added a send from {from} to {to}"),
                (Before, Some([from, to])) => format!("removed the send from {from} to {to}"),
                (_, None) => on_track(name()),
            },
            Kind::Cable => {
                let [from, to] = sides.ends(side, id);
                match side {
                    After => format!("connected {from} to {to}"),
                    Before => format!("disconnected {from} from {to}"),
                }
            }
            Kind::Tempo | Kind::Signature | Kind::Section => {
                let what = match id.kind() {
                    Kind::Tempo => format!("a tempo of {}", self.own(side, id, "bpm")),
                    Kind::Signature => format!("the signature {}", self.own(side, id, "top")),
                    _ => format!("the section {}", name()),
                };
                format!("{did} {what} at {}", self.own(side, id, "at"))
            }
            Kind::Track => format!("{did} the track {}", name()),
            Kind::Rack => match (side, self.only_the_rack(side, id)) {
                (After, Some(devices @ 1..)) => {
                    format!("grouped {} into {}", counted(devices, "device"), name())
                }
                (Before, Some(_)) => format!("ungrouped {}", name()),
                _ => on_track(sides.subject(side, id)),
            },
            _ => format!("{did} {}", sides.subject(side, id)),
        }
    }

    /// The names of the tracks that a device that only sends sound on goes from and to. Nothing for any other device, or if it goes
    /// to several, or to one that's gone.
    fn send_between(&self, side: Side, id: Id) -> Option<[String; 2]> {
        let sides = &self.sides;
        sides.node(side, id).filter(|node| node.only_sends_on)?;
        let cables = sides.touched().filter(|id| id.kind() == Kind::Cable);
        let leave = cables.filter(|cable| sides.named(side, *cable, "from") == Some(id));
        let to: HashSet<Id> = leave
            .filter_map(|cable| sides.track(side, sides.named(side, cable, "to")?))
            .collect();
        let mut to = to.into_iter();
        let (Some(to), None) = (to.next(), to.next()) else {
            return None;
        };
        sides.get(side, to)?;
        Some([sides.track(side, id)?, to].map(|track| sides.name(side, track)))
    }

    /// Whether this is the level or the pan that every track has of its own. If so, which, and the track.
    fn own_level(&self, id: Id, field: Field) -> Option<(&'static str, Id)> {
        let sides = &self.sides;
        let side = sides.there(id);
        let node = sides.node(side, id).filter(|_| field.setting)?;
        let is_own = sides.get(side, id)?.get("own").is_some();
        if !is_own || sides.now().nodes().part(node.id) != Some(Part::Level) {
            return None;
        }
        let what = ["level", "pan"]
            .into_iter()
            .find(|name| *name == field.name)?;
        Some((what, sides.track(side, id)?))
    }

    fn own(&self, side: Side, id: Id, name: &'static str) -> String {
        self.value(side, id, Field::own(name))
            .unwrap_or("nothing".into())
    }

    /// A signature is one value: `7/8`.
    fn value(&self, side: Side, id: Id, field: Field) -> Option<String> {
        if field.is("top") || field.is("bottom") {
            let (top, bottom) = self.sides.beats(side, id)?;
            return Some(format!("{top}/{bottom}"));
        }
        self.sides.value(side, id, field)
    }

    fn field_title(&self, id: Id, field: Field) -> String {
        let sides = &self.sides;
        let subject = || sides.subject(After, id);
        let [mut was, mut is] = [Before, After].map(|side| self.value(side, id, field));
        let own_level = self.own_level(id, field);
        if let Some(("pan", _)) = own_level {
            // Only here: the lines keep the numbers, because agents read those and `edit` takes them.
            [was, is] = [was, is].map(|value| value.map(|value| to_a_side(&value)));
        }
        let own_name = own_level.map(|(what, track)| {
            let track = sides.name(After, track);
            format!("{track}'s {what}")
        });
        let what = match (id.kind(), field.name) {
            _ if own_name.is_some() => own_name.unwrap_or_default(),
            _ if field.setting => sides.setting_name(After, id, field.name),
            (Kind::Node, "on") => subject(),
            (Kind::Rack, "on") => {
                let did = if is.is_some() { "off" } else { "on" };
                let on = sides.track(After, id);
                let on = on.map_or(String::new(), |track| {
                    format!(" on {}", sides.name(After, track))
                });
                return format!("switched {did} {}{on}", subject());
            }
            (kind, "name") => {
                let old = match kind {
                    Kind::Song | Kind::Track | Kind::Clip | Kind::Node => sides.subject(Before, id),
                    _ => sides.name(Before, id),
                };
                let new = sides.name(After, id);
                return match kind {
                    Kind::Clip => format!("renamed {old} to \"{new}\""),
                    _ => format!("renamed {old} to {new}"),
                };
            }
            // The numbers behind an order or a colour say nothing, and code is too long to show.
            (kind, "order") => return order_changed(kind),
            (_, "colour") => return format!("changed the colour of {}", subject()),
            (Kind::Tempo, "then") => return self.tempo_moves(id),
            (Kind::Node, "tempo") => {
                let who = subject();
                return match (was, is) {
                    (Some(was), Some(is)) => {
                        format!("changed how far {who} moves the tempo from {was} to {is}")
                    }
                    (_, Some(_)) => format!("connected {who} to the tempo"),
                    (_, None) => format!("disconnected {who} from the tempo"),
                };
            }
            (Kind::Node, "rack") => {
                let rack = |side| {
                    let rack = sides.named(side, id, "rack");
                    let there = rack.filter(|rack| sides.get(side, *rack).is_some());
                    there.map_or("a rack".into(), |rack| sides.subject(side, rack))
                };
                return match is {
                    Some(_) => format!("put {} in {}", subject(), rack(After)),
                    None => format!("took {} out of {}", subject(), rack(Before)),
                };
            }
            (Kind::Node, "pinned") => {
                let did = if is.is_some() { "pinned" } else { "unpinned" };
                return format!("{did} {}", subject());
            }
            (_, "code") => return format!("changed the code of {}", subject()),
            (Kind::Song, "about") => {
                let did = match (&was, &is) {
                    (None, _) => "wrote",
                    (_, None) => "took away",
                    _ => "changed",
                };
                return format!("{did} the text about this song");
            }
            (Kind::Song, "end") => {
                return match (was, is) {
                    (Some(was), Some(is)) => format!("moved the song's end from {was} to {is}"),
                    (_, Some(is)) => format!("set the song's end to {is}"),
                    (_, None) => "removed the song's end".into(),
                };
            }
            (Kind::Tempo, "bpm") | (Kind::Signature, _) => subject(),
            (Kind::Cable, "amount") => {
                let [from, to] = sides.ends(After, id);
                format!("how far {from} moves {to}")
            }
            _ => format!("the {} of {}", field_words(field.name), subject()),
        };
        if let (true, Some(is)) = (sides.is_switch(After, id, field), &is) {
            // The two that people do all the time, as they'd say them.
            if let Some(track) = sides.muted_by(After, id).filter(|_| field.setting) {
                let did = if is == "on" { "muted" } else { "unmuted" };
                return format!("{did} {}", sides.name(After, track));
            }
            if id.kind() == Kind::Node && !field.setting {
                let on = sides.track(After, id);
                let on = on.map_or(String::new(), |track| {
                    format!(" on {}", sides.name(After, track))
                });
                return format!("switched {is} {}{on}", sides.name(After, id));
            }
            return format!("turned {what} {is}");
        }
        match (was, is) {
            (Some(was), Some(is)) if was != is => format!("changed {what} from {was} to {is}"),
            (_, Some(is)) => format!("set {what} to {is}"),
            (_, None) => format!("cleared {what}"),
        }
    }

    /// `made the tempo glide from bar 1 to bar 5`: whether it moves on the way to the next one.
    fn tempo_moves(&self, id: Id) -> String {
        let sides = &self.sides;
        let start = self.own(After, id, "at");
        let at = |id| sides.time(After, id, "at");
        let all = sides.now().of(Kind::Tempo).map(|(id, _)| id);
        let next = all
            .filter(|other| at(*other) > at(id))
            .min_by_key(|id| at(*id));
        let Some(next) = next.map(|next| self.own(After, next, "at")) else {
            return format!("changed how the tempo moves after {start}");
        };
        match self.own(After, id, "then").as_str() {
            "line" => format!("made the tempo glide from {start} to {next}"),
            _ => format!("made the tempo jump at {next}"),
        }
    }

    /// `bar 29`, or `scene Verse` in the grid.
    fn clip_place(&self, side: Side, clip: Id) -> String {
        self.value(side, clip, Field::own("at")).unwrap_or_else(|| {
            let row = self.sides.named(side, clip, "row");
            row.map_or("scene Untitled".into(), |row| self.sides.scene(side, row))
        })
    }

    /// `the tempo of 90 bpm`, `the signature 7/8` or `the section Intro`. Anything else is called what it always is.
    fn mark(&self, side: Side, id: Id) -> String {
        match id.kind() {
            Kind::Tempo => format!("the tempo of {}", self.own(side, id, "bpm")),
            Kind::Signature => format!("the signature {}", self.own(side, id, "top")),
            _ => self.sides.subject(side, id),
        }
    }

    /// `the section Hook took the place of the section Start at bar 1`: if another tempo, signature or section was moved to
    /// where this one was.
    fn place_taken(&self, gone: Id) -> Option<String> {
        let kind = gone.kind();
        if !matches!(kind, Kind::Tempo | Kind::Signature | Kind::Section) {
            return None;
        }
        // Nothing for one that's new: it wasn't there before.
        let place = self.sides.time(Before, gone, "at")?;
        let taker = self.all.iter().find_map(|item| match *item {
            Item::Moved(id) if id.kind() == kind => {
                (self.sides.time(After, id, "at") == Some(place)).then_some(id)
            }
            _ => None,
        })?;
        let [taker_name, gone] = [self.mark(After, taker), self.mark(Before, gone)];
        let at = self.own(After, taker, "at");
        Some(format!("{taker_name} took the place of {gone} at {at}"))
    }

    fn moved(&self, id: Id) -> String {
        let sides = &self.sides;
        let place = |side| match id.kind() {
            Kind::Clip => self.clip_place(side, id),
            Kind::Node | Kind::Rack => String::new(),
            _ => self.own(side, id, "at"),
        };
        let [was, is] = [Before, After].map(place);
        let [old, new] = [Before, After].map(|side| sides.owner(side, id));
        if old == new {
            let what = match id.kind() {
                Kind::Node => return format!("moved {} in the patch", sides.subject(After, id)),
                _ => self.mark(After, id),
            };
            return format!("moved {what} from {was} to {is}");
        }
        let name = match id.kind() {
            Kind::Clip => format!("\"{}\"", sides.name(After, id)),
            Kind::Rack => sides.subject(After, id),
            _ => sides.name(After, id),
        };
        // A track, a box, or the song itself.
        let [old, new] = [(Before, old), (After, new)].map(|(side, holder)| {
            let holder = holder.unwrap_or(Id::SONG);
            sides.subject(side, holder)
        });
        if was == is {
            return format!("moved {name} from {old} to {new}");
        }
        format!("moved {name} from {was} on {old} to {is} on {new}")
    }

    /// `changed 12 notes in "Answer" on Bass`, or `changed the automation of Bass Cutoff in bars
    /// 17–24`.
    fn small_title(&self, small: &Small) -> String {
        let sides = &self.sides;
        let side = sides.there(small.of);
        let of = sides.subject(side, small.of);
        let did = self.did(small).words().0;
        if small.of.kind() != Kind::Curve {
            return match small.list {
                Some(list) => format!("changed the {} of {of}", in_words(list)),
                None => format!("{did} {} in {of}", counted(small.weight(), "note")),
            };
        }
        let clip = sides.owner(side, small.of);
        let bars = small.times.map(|(first, last)| {
            // A stretch starts one tick after what holds the value before it, and ends one tick
            // before what holds the value after it.
            let first = sides.bar_number(side, clip, first + 1);
            match sides.bar_number(side, clip, (last - 1).max(0)) {
                last if last > first => format!("bars {first}–{last}"),
                _ => format!("bar {first}"),
            }
        });
        let clip = clip.map(|clip| sides.subject(side, clip));
        let places: Vec<_> = bars.into_iter().chain(clip).collect();
        let what = match self.did(small) {
            Did::Added => format!("automation to {}", sides.curve_name(side, small.of)),
            _ => of,
        };
        match places.is_empty() {
            true => format!("{did} {what}"),
            false => format!("{did} {what} in {}", places.join(" of ")),
        }
    }
}

/// The lines.
impl Items<'_> {
    fn lines(&self, facts: &[Fact]) -> Vec<String> {
        let silent = self.now_silent(facts);
        let most = MOST_LINES - silent.iter().len();
        let lines = self.all.iter().take(most).map(|item| self.line(item));
        let mut lines: Vec<_> = lines.chain(silent).map(|line| cut(&line)).collect();
        if self.all.is_empty() {
            lines.push("Everything is as it was".into());
        }
        if self.all.len() > most {
            lines.push(format!("and {} more", self.all.len() - most));
        }
        lines
    }

    fn line(&self, item: &Item) -> String {
        let sides = &self.sides;
        match *item {
            Item::Made(id) | Item::Gone(id) => {
                if let Some(taken) = self.place_taken(id) {
                    return taken;
                }
                let (title, by) = (self.title(item), self.by_amount(id));
                format!("{title}{by}{}", self.came_along(id))
            }
            Item::Rewired(id) => format!("{}{}", self.title(item), self.by_amount(id)),
            Item::Field(id, field) if id.kind() == Kind::Tempo && field.is("then") => {
                self.tempo_moves(id)
            }
            Item::Field(id, field) if id.kind() == Kind::Node && field.is("tempo") => {
                match [Before, After].map(|side| self.value(side, id, field)) {
                    [None, Some(is)] => {
                        format!("{} moves the tempo by {is}", sides.subject(After, id))
                    }
                    [_, None] => self.title(item),
                    [was, is] => format!(
                        "{} to the tempo: {}",
                        sides.label(After, id),
                        from_to(was, is)
                    ),
                }
            }
            Item::Field(id, field) if says_from_to(id, field) => {
                let what = match (id.kind(), field.name) {
                    _ if field.setting => sides.setting_name(After, id, field.name),
                    (Kind::Node, "on") | (Kind::Tempo, "bpm") | (Kind::Signature, _) => {
                        sides.label(After, id)
                    }
                    (Kind::Cable, "amount") => sides.ends(After, id).join(" to "),
                    _ => format!("{} {}", sides.label(After, id), field_words(field.name)),
                };
                format!("{what}: {}", self.from_to(id, field))
            }
            Item::Field(id, _) if item.reorders().is_some() => {
                format!("{}: moved in the order", sides.label(After, id))
            }
            Item::Small(small) => self.small_line(&small),
            _ => self.title(item),
        }
    }

    fn from_to(&self, id: Id, field: Field) -> String {
        let [was, is] = [Before, After].map(|side| self.value(side, id, field));
        from_to(was, is)
    }

    /// `, by +7 st`: how far a cable moves a setting.
    fn by_amount(&self, id: Id) -> String {
        let amount = self.value(self.sides.there(id), id, Field::own("amount"));
        amount.map_or(String::new(), |amount| format!(", by {amount}"))
    }

    /// `, with 1 clip, 8 notes`: what was made or deleted along with something.
    fn came_along(&self, id: Id) -> String {
        let mut counts = vec![0; KINDS.len()];
        for one in self.came_along_with(id) {
            counts[one.kind() as usize] += 1;
        }
        let some = KINDS.iter().zip(counts).filter(|(_, n)| *n > 0);
        let words: Vec<_> = some
            .map(|(kind, n)| counted(n, kind.kind.called()))
            .collect();
        match words.is_empty() {
            true => String::new(),
            false => format!(", with {}", words.join(", ")),
        }
    }

    fn small_line(&self, small: &Small) -> String {
        let side = self.sides.there(small.of);
        let mut label = self.sides.label(side, small.of);
        if let Some(list) = small.list {
            label = format!("{label} {}", in_words(list));
        }
        let noun = match small.kind {
            Kind::Entry => "line",
            kind => kind.called(),
        };
        if small.added + small.deleted == 0 {
            return match (small.changed, small.one) {
                (1, Some(one)) => format!("{label}{}", self.one_small(one)),
                (0, _) => format!("{label}: {}", self.did(small).words().0),
                (n, _) => format!("{label}: {} changed", counted(n, noun)),
            };
        }
        let mut parts = vec![];
        if small.added == small.deleted {
            parts.push(format!("{} replaced", counted(small.added, noun)));
        } else {
            let now = self.how_many(small);
            let was = (now + small.deleted).saturating_sub(small.added);
            parts.push(format!("{} → {now}", counted(was, noun)));
        }
        if small.changed > 0 {
            parts.push(format!("{} changed", small.changed));
        }
        format!("{label}: {}", parts.join(", "))
    }

    /// The only small thing that changed: `, C2 at bar 1, beat 3: velocity 96 → 50`.
    fn one_small(&self, id: Id) -> String {
        let changes = self.changed_fields(id).into_iter().map(|field| {
            let [was, is] = [Before, After].map(|side| self.value(side, id, field));
            let name = match (field.setting, field.name) {
                (true, name) => match self.sides.setting(After, id, name) {
                    Some(setting) => setting_in_a_sentence(setting),
                    None => in_words(name),
                },
                (false, "at") => "start".into(),
                (false, name) => field_words(name).into(),
            };
            format!("{name} {}", from_to(was, is))
        });
        let changes = changes.collect::<Vec<_>>().join(", ");
        match id.kind() {
            Kind::Entry => format!(": {changes}"),
            _ => format!(", {}: {changes}", self.sides.small_thing(Before, id)),
        }
    }

    /// `Pads now goes nowhere`: the tracks this left with no way out.
    fn now_silent(&self, facts: &[Fact]) -> Option<String> {
        let tracks = self.sides.now().left_going_nowhere(facts);
        let verb = if tracks.len() == 1 { "goes" } else { "go" };
        let names: Vec<_> = tracks.iter().map(|t| self.sides.name(After, *t)).collect();
        (!names.is_empty()).then(|| format!("{} now {verb} nowhere", listed(names)))
    }
}

/// Several things.
impl Items<'_> {
    /// Names the smallest thing that holds them all, or the tracks they're on.
    fn title_of_several(&self, items: &[Item]) -> String {
        if let Some(title) = self.loop_and_length(items) {
            return title;
        }
        if let Some(title) = self.macros_gone(items) {
            return title;
        }
        if let [one, two] = items
            && let Some(sound) = self.sound_with_its_sample(one, two)
        {
            return self.title(&Item::Made(sound));
        }
        if let Some(title) = self.one_device(items) {
            return title;
        }
        let sides = &self.sides;
        let sorts: Vec<_> = items.iter().map(|item| self.sort(item)).collect();
        let (did, noun) = sorts[0];
        let same_did = sorts.iter().all(|(other, _)| *other == did);
        let same = same_did && sorts.iter().all(|(_, other)| *other == noun);
        if let Some(kind) = items[0].reorders()
            && items.iter().all(|item| item.reorders() == Some(kind))
        {
            return order_changed(kind);
        }
        let things = match (same, noun) {
            (true, "automation") => {
                let settings = counted(items.len(), "setting");
                match did {
                    Did::Added => format!("automation to {settings}"),
                    _ => format!("the automation of {settings}"),
                }
            }
            (true, noun) => counted(items.iter().map(Item::weight).sum(), noun),
            (false, _) => counted(items.len(), "thing"),
        };
        let did = if same_did { did } else { Did::Changed };
        let (verb, to) = did.words();
        let within: Vec<_> = items.iter().map(|item| self.within(item)).collect();
        let mut holders = within[0].iter();
        if let Some(all) = holders.find(|id| within.iter().all(|w| w.contains(id))) {
            let to = match (all.kind(), noun) {
                (Kind::Clip, _) => "in",
                (_, "automation") if same => "on",
                _ => to,
            };
            let all = sides.subject(sides.there(*all), *all);
            return format!("{verb} {things} {to} {all}");
        }
        if let Some(title) = self.numbers_set(items) {
            return title;
        }
        let mut tracks: Vec<Id> = vec![];
        let mut seen = HashSet::new();
        for within in &within {
            match within.last() {
                Some(track) if track.kind() == Kind::Track => {
                    if seen.insert(*track) {
                        tracks.push(*track);
                    }
                }
                _ if same => return format!("{verb} {things}"),
                _ => return format!("{verb} {things} in the song"),
            }
        }
        let whole = same && noun == "track";
        let verb = if whole { verb } else { "changed" };
        let count = counted(tracks.len(), "track");
        if tracks.len() > 3 {
            return format!("{verb} {count}");
        }
        let names = tracks.iter().map(|t| sides.name(sides.there(*t), *t));
        format!("{verb} {count}: {}", listed(names.collect()))
    }

    /// The new device or track, if the other is a new sample that it plays, as when a sound file is dropped on a track. The sample
    /// came for it, so it needs no words of its own.
    fn sound_with_its_sample(&self, one: &Item, two: &Item) -> Option<Id> {
        let (Item::Made(one), Item::Made(two)) = (one, two) else {
            return None;
        };
        let (sample, sound) = match one.kind() {
            Kind::Sample => (*one, *two),
            _ => (*two, *one),
        };
        let fits =
            sample.kind() == Kind::Sample && [Kind::Node, Kind::Track].contains(&sound.kind());
        (fits && self.samples_in(sound).contains(&sample)).then_some(sound)
    }

    /// The song's macros that were removed and the racks' knobs that were unpinned, as people take several from the window's
    /// Pinned together: `removed Energy, unpinned Dirt`, or `removed 2 macros, unpinned 3 knobs`. Nothing if it did anything else too.
    fn macros_gone(&self, items: &[Item]) -> Option<String> {
        let sides = &self.sides;
        let (mut removed, mut unpinned) = (vec![], vec![]);
        for item in items {
            match *item {
                Item::Gone(id)
                    if sides.owner(Before, id) == Some(Id::SONG)
                        && sides.node(Before, id).is_some_and(|n| n.knob.is_some()) =>
                {
                    removed.push(sides.name(Before, id));
                }
                Item::Field(id, field)
                    if field.is("pinned") && self.value(After, id, field).is_none() =>
                {
                    unpinned.push(sides.name(After, id));
                }
                _ => return None,
            }
        }
        let told = [
            ("removed", removed, "macro"),
            ("unpinned", unpinned, "knob"),
        ];
        let told = told.into_iter().filter_map(|(did, names, noun)| {
            Some(match &names[..] {
                [] => return None,
                [name] => format!("{did} {name}"),
                _ => format!("{did} {}", counted(names.len(), noun)),
            })
        });
        Some(told.collect::<Vec<_>>().join(", "))
    }

    /// Several numbers on several devices, such as volumes that a person moved together: `changed 3 levels: Bass, Drums and Keys`, or
    /// `changed 5 settings on Bass and Hats` if they aren't all of one sort. Nothing if it did anything else too.
    fn numbers_set(&self, items: &[Item]) -> Option<String> {
        let sides = &self.sides;
        let (mut nouns, mut names, mut tracks) = (HashSet::new(), vec![], vec![]);
        for item in items {
            let Item::Field(id, field) = *item else {
                return None;
            };
            let side = sides.there(id);
            let node = sides.node(side, id).filter(|_| field.setting)?;
            let holds = node.setting(field.name)?.holds;
            if !matches!(holds, Hold::Number { .. } | Hold::Whole { .. }) {
                return None;
            }
            let track = sides.track(side, id);
            let noun = match field.name {
                name if node.knob == Some(name) => "macro",
                _ if node.only_sends_on => "send",
                _ => self
                    .own_level(id, field)
                    .map_or("setting", |(what, _)| what),
            };
            nouns.insert(noun);
            names.push(match (noun, track) {
                ("level" | "pan", Some(track)) => sides.name(side, track),
                _ => sides.setting_name(side, id, field.name),
            });
            tracks.push(track);
        }
        let mut nouns = nouns.into_iter();
        if let (Some(noun), None) = (nouns.next().filter(|n| *n != "setting"), nouns.next()) {
            let count = counted(items.len(), noun);
            return Some(match items.len() {
                ..=3 => format!("changed {count}: {}", listed(names)),
                _ => format!("changed {count}"),
            });
        }
        let count = counted(items.len(), "setting");
        let mut seen = HashSet::new();
        tracks.retain(|track| seen.insert(*track));
        let on: Option<Vec<Id>> = tracks.into_iter().collect();
        Some(match on.filter(|on| on.len() <= 3) {
            Some(on) => {
                let on = on.iter().map(|t| sides.name(sides.there(*t), *t));
                format!("changed {count} on {}", listed(on.collect()))
            }
            None => format!("changed {count}"),
        })
    }

    /// `changed the loop of "Answer" on Bass from 1 bar to 2 bars, and its length from 1 bar to 4 bars`: a longer loop often
    /// needs a longer clip, so the two go together. Whoever only sees the title has to see both.
    fn loop_and_length(&self, items: &[Item]) -> Option<String> {
        let [Item::Field(clip, one), Item::Field(other, two)] = *items else {
            return None;
        };
        let both = ["loop", "for"].map(Field::own);
        if clip.kind() != Kind::Clip
            || clip != other
            || !both.iter().all(|f| [one, two].contains(f))
        {
            return None;
        }
        let from_to = |field| {
            let [was, is] = [Before, After].map(|side| self.value(side, clip, field));
            Some(format!("from {} to {}", was?, is?))
        };
        let [looped, long] = both.map(from_to);
        let clip = self.sides.subject(After, clip);
        Some(format!(
            "changed the loop of {clip} {}, and its length {}",
            looped?, long?
        ))
    }

    /// What was done, and to what kind of thing.
    fn sort(&self, item: &Item) -> (Did, &'static str) {
        let noun = match item.id().kind() {
            Kind::Cable => "connection",
            kind => kind.called(),
        };
        match item {
            Item::Made(_) => (Did::Added, noun),
            Item::Gone(_) => (Did::Deleted, noun),
            Item::Field(id, field) if id.kind() == Kind::Node && field.is("rack") => {
                (Did::Moved, noun)
            }
            Item::Field(..) => (Did::Changed, "setting"),
            Item::Moved(_) => (Did::Moved, noun),
            Item::Rewired(_) | Item::Swapped(_) => (Did::Changed, noun),
            Item::Small(small) => match small.kind {
                Kind::Note => (self.did(small), "note"),
                Kind::Point => (self.did(small), "automation"),
                _ => (Did::Changed, "setting"),
            },
        }
    }
}

impl Did {
    /// And the word before what it was done to.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Did::Added => ("added", "to"),
            Did::Changed => ("changed", "on"),
            Did::Deleted => ("removed", "from"),
            Did::Moved => ("moved", "on"),
        }
    }
}

fn order_changed(kind: Kind) -> String {
    format!("changed the order of the {}s", kind.called())
}

fn from_to(was: Option<String>, is: Option<String>) -> String {
    let [was, is] = [was, is].map(|value| value.unwrap_or("nothing".into()));
    if was == is {
        return is;
    }
    format!("{was} → {is}")
}

/// A pan as its knob in the window says it: `-30 %` is `30 % left`, and `0 %` is `Centre`.
fn to_a_side(written: &str) -> String {
    let (side, much) = match written.strip_prefix('-') {
        Some(much) => ("left", much),
        None => ("right", written),
    };
    let is_none = !much.chars().any(|c| ('1'..='9').contains(&c));
    match is_none {
        true => "Centre".into(),
        false => format!("{much}\u{a0}{side}"),
    }
}

/// What a field is called, where its own name wouldn't say.
fn field_words(name: &'static str) -> &'static str {
    match name {
        "aim" => "loudness target",
        "beats" => "length in beats",
        "bpm" => "tempo",
        "by" => "owner",
        "file" => "sample",
        "for" | "len" => "length",
        "from" => "start",
        "loop_from" => "loop start",
        "loop_to" => "loop end",
        "on" => "target",
        "rate" => "sample rate",
        "root" => "root note",
        "then" => "until the next",
        "top" | "bottom" => "signature",
        "vel" => "velocity",
        name => name,
    }
}

fn counted(n: usize, noun: &str) -> String {
    match (n, noun.strip_suffix('y')) {
        (1, _) => format!("1 {noun}"),
        (_, Some(start)) => format!("{n} {start}ies"),
        _ => format!("{n} {noun}s"),
    }
}

/// `Bass, Hats and Kick`.
fn listed(mut names: Vec<String>) -> String {
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}
