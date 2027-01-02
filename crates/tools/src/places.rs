//! Places, lengths and notes as text, written and read. What's written here reads back as exactly the same.
use crate::Refusal;
use crate::about::{entries, inside};
use song::{Id, Kind, NoteNames, Record, Records, Value, read_note_name};
use std::collections::HashMap;
use time::{BarBeat, SignatureChange, TICKS_PER_QUARTER, TempoChange, Ticks, TimeMap};

#[cfg(test)]
mod tests;

/// What a note's velocity is when nobody says.
pub const VELOCITY: i64 = 96;

/// How bars and beats are counted: along the timeline, or from the start of a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    map: TimeMap,
    top: i64,
    bottom: i64,
}

impl Bars {
    /// The timeline's. A length is counted in the signature the song starts with.
    pub fn of_song(records: &Records) -> Bars {
        let (top, bottom) = signature_at(records, Ticks(0));
        Bars {
            map: stage::time_map(records),
            top,
            bottom,
        }
    }

    /// A clip's own, from its start: in its own signature, or the one the song has where it starts.
    pub fn of_clip(records: &Records, clip: Id) -> Bars {
        let record = records.get(clip);
        let whole = |field| record.and_then(|r| r.get(field)?.whole());
        let at = record.and_then(|r| r.get("at")?.time());
        match whole("top").zip(whole("bottom")) {
            Some((top, bottom)) => Bars::counted(top, bottom),
            None => Bars::of_clip_at(records, at.unwrap_or_default()),
        }
    }

    /// Those of a clip on the timeline that starts here.
    pub fn of_clip_at(records: &Records, at: Ticks) -> Bars {
        let (top, bottom) = signature_at(records, at);
        Bars::counted(top, bottom)
    }

    /// In this signature all the way.
    pub fn counted(top: i64, bottom: i64) -> Bars {
        let signature = SignatureChange {
            at: Ticks(0),
            top: top as u32,
            bottom: bottom as u32,
        };
        let tempo = TempoChange {
            at: Ticks(0),
            bpm: 120.0,
            glides: false,
        };
        let map = TimeMap::new(&[signature], &[tempo]);
        Bars {
            map: map.expect("the song's rules only allow signatures a map can have"),
            top,
            bottom,
        }
    }

    /// `7/8`.
    pub fn signature(&self) -> String {
        format!("{}/{}", self.top, self.bottom)
    }

    /// The number of the bar this is in.
    pub fn bar(&self, at: Ticks) -> i64 {
        self.map.bar_beat(at).bar
    }

    /// Where the bar with this number begins. Nothing if there can't be one.
    pub fn start_of(&self, bar: i64) -> Option<Ticks> {
        self.map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).ok()
    }

    /// Where each beat of a bar begins.
    pub fn beats_in(&self, bar: i64) -> impl Iterator<Item = Ticks> + '_ {
        let next = self.start_of(bar + 1).unwrap_or_default();
        let beat = move |beat: i64| {
            let place = BarBeat {
                bar,
                beat: beat as f64,
            };
            self.map.ticks_at_bar_beat(place).ok()
        };
        (1..).map_while(move |n| beat(n).filter(|at| at.0 < next.0))
    }

    /// `17|3.5`.
    pub fn place(&self, at: Ticks) -> String {
        let BarBeat { bar, beat } = self.map.bar_beat(at);
        // How far apart two ticks are depends on the signature here, so ask the map which text is enough.
        let right = |text: &str| {
            let beat = text.parse().ok()?;
            let read = self.map.ticks_at_bar_beat(BarBeat { bar, beat });
            (read.ok()? == at).then_some(())
        };
        format!("{bar}|{}", shortest(beat, |text| right(text).is_some()))
    }

    /// `17|3.5`, `2|1+1/3`, or `17` for the start of a bar.
    pub fn read_place(&self, text: &str) -> Result<Ticks, Refusal> {
        let (bar, beat) = text.split_once('|').unwrap_or((text, "1"));
        let bar = bar.trim().parse().ok();
        let Some((bar, beat)) = bar.zip(read_number(beat)) else {
            let wrong = format!("\"{}\" isn't a place", text.trim());
            return Err(Refusal::new(wrong, "Write bar|beat, both from 1: 2|3.5"));
        };
        let at = self.map.ticks_at_bar_beat(BarBeat { bar, beat });
        let at = at.map_err(|e| {
            let wrong = e.to_string();
            Refusal::new(wrong.trim_end_matches('.'), "Write bar|beat, both from 1")
        })?;
        match at.0 <= song::LONGEST {
            true => Ok(at),
            false => {
                let wrong = format!("\"{}\" is further than a song can go", text.trim());
                Err(Refusal::new(wrong, "Use an earlier bar"))
            }
        }
    }

    fn beat_length(&self) -> i64 {
        4 * TICKS_PER_QUARTER / self.bottom
    }

    /// Just the number of beats.
    pub fn beats(&self, length: Ticks) -> String {
        let beat = self.beat_length() as f64;
        let right = |text: &str| {
            let read: Option<f64> = text.parse().ok();
            read.is_some_and(|x| (x * beat).round() as i64 == length.0)
        };
        shortest(length.0 as f64 / beat, right)
    }

    /// `4 bars` if it comes out whole, and otherwise `2.5 beats`.
    pub fn length(&self, length: Ticks) -> String {
        let bar = self.top * self.beat_length();
        let (count, unit) = if length.0 > 0 && length.0 % bar == 0 {
            ((length.0 / bar).to_string(), "bar")
        } else {
            (self.beats(length), "beat")
        };
        let many = if count == "1" { "" } else { "s" };
        format!("{count} {unit}{many}")
    }

    /// How many bars it is, if it's whole bars.
    pub fn whole_bars(&self, length: Ticks) -> Option<i64> {
        let bar = self.top * self.beat_length();
        (length.0 > 0 && length.0 % bar == 0).then(|| length.0 / bar)
    }

    /// How often something comes round, after "every": `bar`, `4 bars` or `beat`.
    pub fn round(&self, length: Ticks) -> String {
        let long = self.length(length);
        long.strip_prefix("1 ").map_or(long.clone(), str::to_string)
    }

    /// `4 bars`, `2 beats`, or a plain number of beats.
    pub fn read_length(&self, text: &str) -> Result<Ticks, Refusal> {
        let words = plain(text);
        let end = words.find(|c: char| c.is_alphabetic());
        let (count, unit) = words.split_at(end.unwrap_or(words.len()));
        let beats = match unit {
            "" | "beat" | "beats" => Some(1),
            "bar" | "bars" => Some(self.top),
            _ => None,
        };
        let ticks = read_number(count).zip(beats).map(|(count, beats)| {
            let ticks = count * (beats * self.beat_length()) as f64;
            Ticks(ticks.round() as i64)
        });
        let ticks = ticks.filter(|ticks| ticks.0 > 0).ok_or_else(|| {
            let wrong = format!("\"{}\" isn't a length", text.trim());
            Refusal::new(wrong, "Write it as 4 bars, 2 beats or 1/3")
        })?;
        match ticks.0 <= song::LONGEST {
            true => Ok(ticks),
            false => {
                let wrong = format!("\"{}\" is longer than a song can be", text.trim());
                Err(Refusal::new(wrong, "Use a shorter length"))
            }
        }
    }

    /// `17-24` or `17`, as the time from the start of the first to the end of the last.
    pub fn read_stretch(&self, text: &str) -> Result<(Ticks, Ticks), Refusal> {
        let words = plain(text).replace('–', "-");
        let (first, last) = words.split_once('-').unwrap_or((&words, &words));
        let read = |bar: &str| bar.trim().parse().ok();
        let wrong = || {
            let wrong = format!("\"{}\" isn't a stretch of bars", text.trim());
            Refusal::new(wrong, "Write the first and the last bar: 17-24")
        };
        let bars: Option<(i64, i64)> = read(first).zip(read(last));
        let (first, last) = bars.filter(|(a, b)| 1 <= *a && a <= b).ok_or_else(wrong)?;
        let start = |bar| {
            let start = self.map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
            start.map_err(|_| wrong())
        };
        Ok((
            start(first)?,
            start(last.checked_add(1).ok_or_else(wrong)?)?,
        ))
    }
}

/// The signature the song has here.
fn signature_at(records: &Records, at: Ticks) -> (i64, i64) {
    let all = records.of(Kind::Signature).filter_map(|(_, record)| {
        let whole = |field| record.get(field).and_then(Value::whole);
        let from = record.get("at")?.time()?;
        Some((from, (whole("top")?, whole("bottom")?)))
    });
    let last = all.filter(|(from, _)| *from <= at).max();
    last.map_or((4, 4), |(_, signature)| signature)
}

/// In small letters, with ordinary spaces: dawai's own words have some that never break.
pub(crate) fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ").trim().to_lowercase()
}

/// With as few decimals as still say it, by this test.
fn shortest(x: f64, right: impl Fn(&str) -> bool) -> String {
    let texts = (0..9).map(|decimals| format!("{x:.decimals$}"));
    let mut texts = texts.filter(|text| right(text));
    texts.next().unwrap_or_else(|| x.to_string())
}

/// `2.5`, `.5`, `1/3` or `1+1/3`. Never below 0.
fn read_number(text: &str) -> Option<f64> {
    let plain = |text: &str| {
        let text = text.trim();
        let is_plain = text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        text.parse::<f64>().ok().filter(|_| is_plain)
    };
    let part = |part: &str| match part.split_once('/') {
        Some((top, bottom)) => Some(plain(top)? / plain(bottom)?),
        None => plain(part),
    };
    let sum: f64 = text.split('+').map(part).sum::<Option<f64>>()?;
    sum.is_finite().then_some(sum)
}

/// One note, as a line of text has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Note {
    pub at: Ticks,
    pub pitch: i64,
    pub length: Ticks,
    pub velocity: i64,
}

impl Note {
    pub fn from(record: &Record) -> Option<Note> {
        Some(Note {
            at: record.get("at")?.time()?,
            pitch: record.get("pitch")?.whole()?,
            length: record.get("len")?.time()?,
            velocity: record.get("vel")?.whole()?,
        })
    }

    /// `2|3.5 Ab1 .5 v96` as the song's key spells it, with the row's name instead of the pitch if there is one.
    pub fn written(&self, bars: &Bars, rows: &Rows) -> String {
        let pitch = rows.name(self.pitch).map(str::to_string);
        let pitch = pitch.unwrap_or_else(|| rows.notes.write(self.pitch));
        let length = bars.beats(self.length);
        let length = match length.strip_prefix("0.") {
            Some(part) => format!(".{part}"),
            None => length,
        };
        let place = bars.place(self.at);
        format!("{place} {pitch} {length} v{}", self.velocity)
    }

    /// The same line back. The velocity can be left out.
    pub fn read(line: &str, bars: &Bars, rows: &Rows) -> Result<Note, Refusal> {
        let line = line.replace('\u{a0}', " ");
        let how = "Write its start, pitch, length and velocity: 2|3.5 G#1 .5 v96";
        let refused = |wrong: String| Refusal::new(format!("\"{}\": {wrong}", line.trim()), how);
        let mut words: Vec<&str> = line.split_whitespace().collect();
        let velocity = words.last().and_then(|word| word.strip_prefix(['v', 'V']));
        // A row can be called "v2", but then a length comes after it.
        let velocity: Option<i64> = velocity.and_then(|v| v.parse().ok());
        if velocity.is_some() {
            words.pop();
        }
        // A row's name can have spaces in it.
        let [at, pitch @ .., length] = &words[..] else {
            return Err(refused("this isn't a whole note".into()));
        };
        if pitch.is_empty() {
            return Err(refused("this isn't a whole note".into()));
        }
        let pitch = pitch.join(" ");
        let velocity = velocity.unwrap_or(VELOCITY);
        if !(1..=127).contains(&velocity) {
            return Err(refused("a velocity is from 1 to 127".into()));
        }
        let at = bars.read_place(at).map_err(|no| refused(no.wrong))?;
        let length = bars.read_length(length).map_err(|no| refused(no.wrong))?;
        let pitch = rows.read(&pitch).map_err(refused)?;
        Ok(Note {
            at,
            pitch,
            length,
            velocity,
        })
    }
}

/// What the notes of a track are called, such as the drums of a kit. Only names that can be told apart, and that
/// aren't a pitch themselves.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    all: Vec<(String, i64)>,
    /// For the notes that have no name of their own.
    notes: NoteNames,
}

impl Rows {
    /// From every box on the track, however deep.
    pub fn of_track(records: &Records, track: Id) -> Rows {
        let mut found: Vec<(String, i64)> = vec![];
        let mut holders = vec![track];
        while let Some(holder) = holders.pop() {
            holders.extend(inside(records, holder, Kind::Node));
            for row in entries(records, holder, "rows") {
                let name = records.value(row, "set.name");
                let note = records.value(row, "set.note").and_then(|v| v.whole());
                if let (Some(name), Some(note)) = (name.as_ref().and_then(Value::text), note) {
                    let words: Vec<&str> = name.split_whitespace().collect();
                    found.push((words.join(" "), note));
                }
            }
        }
        let mut times: HashMap<String, usize> = HashMap::new();
        for (name, _) in &found {
            *times.entry(plain(name)).or_default() += 1;
        }
        found.retain(|(name, _)| {
            times[&plain(name)] == 1 && !name.is_empty() && read_note_name(name).is_none()
        });
        Rows {
            all: found,
            notes: records.note_names(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn names(&self) -> Vec<&str> {
        self.all.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// `kick C2`, one for each.
    pub fn written(&self) -> Vec<String> {
        let all = self.all.iter();
        all.map(|(name, note)| format!("{name} {}", self.notes.write(*note)))
            .collect()
    }

    /// `Hat on F#2`, one for each from the lowest note, for a sentence about what was just added.
    pub fn said(&self) -> Vec<String> {
        let mut all: Vec<&(String, i64)> = self.all.iter().collect();
        all.sort_by_key(|(_, note)| *note);
        let all = all.into_iter();
        all.map(|(name, note)| format!("{name} on {}", self.notes.write(*note)))
            .collect()
    }

    pub(crate) fn name(&self, pitch: i64) -> Option<&str> {
        let one = self.all.iter().find(|(_, note)| *note == pitch);
        one.map(|(name, _)| name.as_str())
    }

    /// A pitch, or the name of a row. Otherwise what's wrong with it.
    pub fn read(&self, name: &str) -> Result<i64, String> {
        let row = || self.all.iter().find(|(row, _)| plain(row) == plain(name));
        let known = read_note_name(name).or_else(|| row().map(|(_, note)| *note));
        known.ok_or_else(|| {
            let or = match self.is_empty() {
                true => String::new(),
                false => format!(", or a row: {}", self.names().join(", ")),
            };
            format!("\"{name}\" isn't a pitch. It can be from C-1 to G9{or}")
        })
    }
}
