//! One setting as text: what it is now, what it is in the song if that's different, and what moves it.
use super::Room;
use crate::Failed;
use crate::about::{few, info, note_at, shown_name, time_in};
use crate::names::{Known, Names};
use crate::performed::{Playing, moved_by, value_now};
use crate::tempo;
use song::{Hold, Id, Kind, Record, Records, Setting, Value};
use stage::{ComesBack, SettingTaken, Waiting};
use std::cell::OnceCell;

/// The song and everything around it, for one reply.
pub struct Reading<'a> {
    /// Nothing around a song that's still being put together. What's heard and who did what is only known of the real one.
    pub room: Option<&'a Room<'a>>,
    pub song: &'a Records,
    pub sound: &'a Records,
    pub names: Names<'a>,
    pub waiting: Vec<Waiting>,
    /// The settings that a hand, a ramp or a player has moved.
    pub taken: Vec<SettingTaken>,
    /// Those of them that go back to their automation by themselves.
    pub coming_back: Vec<ComesBack>,
    /// The same for every track, so it's only worked out once.
    pub playing: OnceCell<Playing>,
}

impl<'a> Reading<'a> {
    pub fn new(room: &'a Room<'a>) -> Reading<'a> {
        Reading {
            room: Some(room),
            sound: room.stage.sound(),
            waiting: match room.while_playing {
                true => room.stage.waiting(),
                false => vec![],
            },
            taken: match room.while_playing {
                true => room.stage.settings(),
                false => vec![],
            },
            coming_back: match room.while_playing {
                true => room.stage.coming_back(),
                false => vec![],
            },
            ..Reading::of(room.stage.song().records())
        }
    }

    /// Of a song that isn't there yet, such as halfway through an edit.
    pub fn of(song: &'a Records) -> Reading<'a> {
        Reading::knowing(song, &Known::default())
    }

    /// The same, with what's known of its names already.
    pub fn knowing(song: &'a Records, known: &Known) -> Reading<'a> {
        Reading {
            room: None,
            song,
            sound: song,
            names: Names::knowing(song, known),
            waiting: vec![],
            taken: vec![],
            coming_back: vec![],
            playing: OnceCell::new(),
        }
    }

    /// Whether what's heard can be another than what's in the song.
    pub fn while_playing(&self) -> bool {
        self.room.is_some_and(|room| room.while_playing)
    }

    /// The nodes that failed and are off because of it, without those that aren't in the song any more.
    pub fn failed(&self) -> impl Iterator<Item = &Failed> {
        let all = self.room.map_or(&[][..], |room| room.failed);
        all.iter()
            .filter(move |one| self.song.get(one.node).is_some())
    }

    /// What there is to say of this one, if it has failed.
    pub fn how_it_failed(&self, id: Id) -> Option<String> {
        let one = self.failed().find(|one| one.node == id)?;
        let why = one.why.says();
        Some(format!(
            "failed while it played, and is switched off: {why}"
        ))
    }

    /// Without its name: `400 Hz`, `off`, or `nothing` for a recording that isn't chosen. In Hz with the note, if it's on one:
    /// `43.6535 Hz (F1)`.
    pub fn value(&self, setting: Option<&Setting>, value: Option<&Value>) -> String {
        let text = self.point(setting, value);
        let hz = setting.filter(|setting| setting.unit == "hz");
        let hz = hz.and(value).and_then(Value::number);
        match hz.and_then(|hz| note_at(hz, self.names.notes)) {
            Some(note) => format!("{text} ({note})"),
            None => text,
        }
    }

    /// The same without the note, for a curve's points: those are only what `edit` needs.
    pub fn point(&self, setting: Option<&Setting>, value: Option<&Value>) -> String {
        let write = |x: f64| setting.map_or(x.to_string(), |s| s.write(x, self.names.notes));
        let Some(value) = value else {
            return "nothing".into();
        };
        match value {
            Value::Number(x) => write(*x),
            Value::Whole(n) => write(*n as f64),
            Value::Text(text) => match setting.map(|s| s.holds) {
                Some(Hold::Text { .. }) => format!("\"{text}\""),
                _ => text.to_string(),
            },
            Value::Id(id) => match self.slice(*id) {
                Some(slice) => slice,
                None => self.names.name(*id),
            },
            Value::Switch(_) | Value::Time(_) => value.to_string(),
        }
    }

    /// `break/3`.
    fn slice(&self, id: Id) -> Option<String> {
        let sample = self.song.get(id).and_then(Record::owner)?;
        let slices = crate::about::slices(self.song, sample);
        let place = slices.iter().position(|slice| *slice == id)?;
        Some(format!("{}/{}", self.names.name(sample), place + 1))
    }

    /// `-3 dB now, -9 dB from 33|1 (#415)`, or just the value if it's the same in both.
    pub fn now(&self, id: Id, setting: &Setting) -> String {
        let field = format!("set.{}", setting.id);
        let read = |records: &Records, setting: &Setting| {
            let value = records.value(id, &field);
            self.value(Some(setting), value.as_ref())
        };
        let is = read(self.song, setting);
        // Something new isn't heard at all yet, and whoever lists it says so.
        if !self.while_playing() || self.sound.get(id).is_none() {
            return is;
        }
        // While a swap waits, the old node is heard, which can have the number in another unit.
        let heard = self.heard(id, setting.id).unwrap_or(setting);
        let was = read(self.sound, heard);
        if was == is {
            return is;
        }
        let song = self.room.map(|room| room.stage.song());
        let change = song.and_then(|song| song.last_changed(id, &field));
        let when = change.map_or(String::new(), |change| {
            format!(" {} (#{})", self.from_when(change.number), change.number)
        });
        format!("{was} now, {is}{when}")
    }

    /// A setting of the node that's heard.
    fn heard(&self, node: Id, setting: &str) -> Option<&'a Setting> {
        info(self.sound, node)?.setting(setting)
    }

    /// `from 33|1`, for a change that's waiting to land.
    fn from_when(&self, number: u64) -> String {
        let waiting = self.waiting.iter().find(|w| w.number == number);
        let place = waiting.and_then(|waiting| waiting.lands);
        place.map_or("once it lands".into(), |place| {
            format!("from {}", self.names.bars().place(place.song))
        })
    }

    /// Whether all of it is still waiting to land.
    pub fn is_new(&self, id: Id) -> bool {
        self.while_playing() && self.sound.get(id).is_none()
    }

    /// `cutoff 1 kHz [Energy moves it, +12 st at full]`.
    pub fn setting(&self, node: Id, setting: &Setting) -> String {
        format!("{} {}", setting.id, self.state(node, setting))
    }

    /// The same without its name. Next to what moves it, the value is what it is before that.
    pub fn state(&self, node: Id, setting: &Setting) -> String {
        let mut by = self.movers(node, setting);
        let automated = self.automated_in(node, setting.id);
        if let Some((is, how)) = self.moved(node, setting) {
            by.insert(0, how);
            return format!("{is} now [{}]", by.join("; "));
        }
        if !automated.is_empty() {
            by.push(format!("automated in {}", few(&automated)));
        }
        if by.is_empty() {
            return self.now(node, setting);
        }
        format!("{} [{}]", self.before(node, setting), by.join("; "))
    }

    /// If a hand, a ramp or a player has moved it: where it is now, and how that came, with what it would go back to.
    pub fn moved(&self, node: Id, setting: &Setting) -> Option<(String, String)> {
        let room = self.room?;
        let mut taken = self.taken.iter();
        let line = taken.find(|line| line.node == node && line.setting == setting.id)?;
        // While a swap waits, the number is the old node's, which can have it in another unit.
        let heard = self.heard(node, setting.id).unwrap_or(setting);
        let is = self.value(Some(heard), value_now(room.stage, line).as_ref());
        let how = moved_by(line, heard, &self.names, room.name_of);
        let automated = self.automated_in(node, setting.id);
        let mut coming = self.coming_back.iter();
        let coming = coming.find(|one| one.node == node && one.setting == setting.id);
        let back = match (coming, automated.is_empty()) {
            (Some(one), _) => {
                let place = one
                    .clip
                    .map_or("the song".into(), |clip| self.names.name(clip));
                let from = one.at.map(|at| self.names.bars().place(at.song));
                let from = from.unwrap_or("the next jump or Play".into());
                format!("its automation in {place} is on again from {from}")
            }
            (None, true) => format!("the song has {}", self.before(node, setting)),
            (None, false) => format!("its automation in {} is off", few(&automated)),
        };
        Some((is, format!("{how}; {back}")))
    }

    /// Its value in the song, before anything moves it.
    pub fn before(&self, node: Id, setting: &Setting) -> String {
        let value = self.song.value(node, &format!("set.{}", setting.id));
        self.value(Some(setting), value.as_ref())
    }

    /// `Energy moves it, +12 st at full`, for each cable into a setting.
    pub fn movers(&self, node: Id, setting: &Setting) -> Vec<String> {
        let cables = self.moving(node, setting.id);
        let movers = cables.map(|(_, cable)| {
            let from = cable.get("from").and_then(Value::id);
            let from = from.map_or("Something".into(), |from| self.names.name(from));
            let amount = cable.get("amount").and_then(Value::number);
            let amount = amount.map_or(String::new(), |x| {
                format!(", {} at full", setting.amount_written.write(x))
            });
            format!("{from} moves it{amount}")
        });
        movers.collect()
    }

    /// `the song`, and the name of each clip that has a curve for it.
    pub fn automated_in(&self, node: Id, setting: &str) -> Vec<String> {
        let curves = self.curves(node, setting);
        let clips = curves.map(|curve| self.song.get(curve).and_then(Record::owner));
        let mut clips: Vec<Option<Id>> = clips.collect();
        // What's in the song itself comes first.
        clips.sort();
        let names = clips.into_iter();
        let names = names.map(|clip| clip.map_or("the song".into(), |clip| self.names.name(clip)));
        names.collect()
    }

    /// The cables that go into this setting or input.
    pub fn moving(&self, node: Id, into: &str) -> impl Iterator<Item = (Id, &'a Record)> {
        let cables = self.song.naming_of(node, Kind::Cable);
        let cables = cables.filter_map(|id| Some((id, self.song.get(id)?)));
        cables.filter(move |(_, cable)| {
            let names = |field| cable.get(field).and_then(Value::id);
            names("to") == Some(node) && cable.get("into").and_then(Value::text) == Some(into)
        })
    }

    /// The curves that move a setting, in the arrangement and in clips.
    pub fn curves(&self, node: Id, setting: &str) -> impl Iterator<Item = Id> {
        let curves = self.song.naming_of(node, Kind::Curve);
        curves.filter(move |curve| {
            let curve = self.song.get(*curve);
            curve.and_then(|c| c.get("setting")?.text()) == Some(setting)
        })
    }

    /// `Bass/Filter.cutoff +12 st`, for each setting something moves.
    pub fn moves(&self, from: Id) -> Vec<String> {
        let cables = self.song.naming_of(from, Kind::Cable);
        let moved = cables.filter_map(|id| {
            let cable = self.song.get(id)?;
            let to = cable.get("to")?.id()?;
            let into = cable.get("into")?.text()?;
            if cable.get("from")?.id()? != from {
                return None;
            }
            let name = self.names.setting(to, into);
            let setting = info(self.song, to)?.setting(into);
            let (setting, x) = setting.zip(cable.get("amount").and_then(Value::number))?;
            Some(format!("{name} {}", setting.amount_written.write(x)))
        });
        let tempo = self
            .song
            .get(from)
            .and_then(|node| node.get("tempo")?.number());
        let tempo = tempo.map(|by| format!("{} {}", tempo::NAME, tempo::adds(by)));
        moved.chain(tempo).collect()
    }

    /// `Bass/Compressor`, for each node that something triggers.
    pub fn triggers(&self, from: Id) -> Vec<String> {
        let cables = self.song.naming_of(from, Kind::Cable);
        let triggered = cables.filter_map(|id| {
            let cable = self.song.get(id)?;
            let is_from = cable.get("from")?.id()? == from;
            let is_trigger = cable.get("into")?.text()? == "trigger";
            let to = cable.get("to")?.id()?;
            (is_from && is_trigger).then(|| self.names.name(to))
        });
        triggered.collect()
    }

    /// Where a clip or a section starts: `17|1`.
    pub fn starts(&self, id: Id) -> String {
        let at = time_in(self.song, id, "at");
        at.map_or(String::new(), |at| self.names.bars().place(at))
    }

    /// `Filter (n12)`: without its track, where that's already said.
    pub fn short(&self, id: Id) -> String {
        format!("{} ({id})", shown_name(self.song, id))
    }
}
