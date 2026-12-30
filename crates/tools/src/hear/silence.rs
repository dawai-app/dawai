//! Why a track is silent. **A reason is only given when it's true all through what was played:** a wrong one sends an
//! agent looking in the wrong place.
use super::NotLoaded;
use super::boxes::Boxes;
use super::recordings::Recordings;
use crate::about::{info, time_in, timeline, track_of};
use crate::look::values::Reading;
use crate::names::Names;
use song::{Hold, Id, Kind, Part, Record, Records, Value};
use stage::PlayingNow;
use time::Ticks;

/// Whether somebody or a player has this setting of a node now.
type Moved<'a> = &'a dyn Fn(Id, &str) -> bool;

/// Why nothing is heard of a track, without words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// This node on it broke on the way.
    Broke(Id),
    Muted,
    LevelOff,
    /// Nothing on it plays its notes.
    NoNotesBox,
    NoClip,
    /// What it has there is after an end that's set for the song.
    AfterTheEnd,
    /// Its clips have no notes there, or a player gives none.
    NoNotes,
    /// None of its Notes boxes plays any of its notes.
    OutsideBoxes,
    /// All it plays is recordings, and there's none for any of its notes.
    NoRecording,
    /// All it plays is recordings, and none of those for its notes is loaded.
    NotLoaded,
    Unclear,
}

/// What to say of a track, once it's known which notes it played.
pub struct Why {
    /// With no notes in those bars, and with some.
    each: [(Silence, String); 2],
    /// Which notes its Notes boxes play, if nothing else keeps it silent.
    boxes: Option<Boxes>,
    /// Which of its notes have a recording, if that's all it plays and nothing else keeps it silent.
    recordings: Option<Recordings>,
    /// The recordings that can't be heard now.
    not_loaded: Vec<NotLoaded>,
}

impl Why {
    /// `stretch` is the bars of the timeline that are played. `None` for clips of the grid.
    pub fn new(names: &Names, track: Id, stretch: Option<(Ticks, Ticks)>) -> Why {
        Why::with_moved(names, track, stretch, &|_, _| false)
    }

    /// For what's playing now. A setting that somebody moved isn't what the song says.
    pub fn now(names: &Names, track: Id, playing: &PlayingNow) -> Why {
        let performed = &playing.performed;
        let passes = playing.passes(playing.from, playing.to);
        let first = passes.iter().map(|pass| pass.0).min();
        let end = passes.iter().map(|pass| pass.1).max();
        // Whatever else it plays has no place on the timeline.
        let is_away = performed.tracks.contains_key(&track);
        let stretch = first.zip(end).filter(|_| !is_away);
        Why::with_moved(names, track, stretch, &|node, setting| {
            let held = performed.settings.get(&node);
            let given = performed.first_loops.get(&node);
            held.is_some_and(|its| its.contains_key(setting))
                || given.is_some_and(|its| its.contains_key(setting))
        })
    }

    fn with_moved(names: &Names, track: Id, stretch: Option<(Ticks, Ticks)>, moved: Moved) -> Why {
        let each = [0, 1].map(|notes| why(names, track, stretch, moved, notes));
        let is_known = each[1].0 != Silence::Unclear;
        let recordings = (!is_known).then(|| Recordings::of(names, track)).flatten();
        let boxes = (!is_known).then(|| Boxes::of(names, track)).flatten();
        Why {
            each,
            boxes,
            recordings,
            not_loaded: vec![],
        }
    }

    /// The recordings of this track that can't be heard now.
    pub fn lacks(&mut self, not_loaded: &[NotLoaded]) {
        self.not_loaded = not_loaded.to_vec();
    }

    /// What to say in the place of there being no notes, for a player that gives none.
    pub fn with_no_notes(mut self, says: &str) -> Why {
        if self.each[0].0 == Silence::NoNotes {
            self.each[0].1 = says.into();
        }
        self
    }

    /// The reason alone, without what only helps whoever asked `hear`.
    pub fn reason(&self, pitches: &[i64]) -> String {
        self.says(pitches).replace(&format!(". {MAY_RING}"), "")
    }

    pub fn says(&self, pitches: &[i64]) -> String {
        self.with(pitches).1
    }

    pub fn is(&self, pitches: &[i64]) -> Silence {
        self.with(pitches).0
    }

    fn with(&self, pitches: &[i64]) -> (Silence, String) {
        let [without, with] = &self.each;
        if pitches.is_empty() {
            return without.clone();
        }
        // A note outside its box is never heard, whatever recordings there are.
        let boxes = self.boxes.as_ref();
        if let Some(says) = boxes.and_then(|all| all.none_plays(pitches)) {
            return (Silence::OutsideBoxes, says);
        }
        let recordings = self.recordings.as_ref();
        match recordings.and_then(|all| all.has_none_for(pitches)) {
            Some(says) => return (Silence::NoRecording, says),
            None => {}
        }
        match recordings.and_then(|all| all.none_is_loaded(pitches, &self.not_loaded)) {
            Some(says) => (Silence::NotLoaded, says),
            None => with.clone(),
        }
    }
}

const NO_NOTES: &str = "silent. Its clips have no notes in these bars";

/// `silent. It's muted`, without a full stop. `notes` is how many the track plays in those bars.
fn why(
    names: &Names,
    track: Id,
    stretch: Option<(Ticks, Ticks)>,
    moved: Moved,
    notes: usize,
) -> (Silence, String) {
    let records = names.records;
    if is_muted_but(names, track, moved) {
        return (Silence::Muted, "silent. It's muted".into());
    }
    if is_off(names, track, moved) {
        return (Silence::LevelOff, "silent. Its level is off".into());
    }
    let has_box = records.of(Kind::Node).any(|(id, _)| {
        let is_box = info(records, id).is_some_and(|info| info.holds_nodes);
        is_box && track_of(records, id) == Some(track)
    });
    // Before any word of clips or notes, which it has no use for. A box is a source, so one with a box never waits.
    if !has_box && Reading::of(records).waits_for_sound(track) {
        return (Silence::Unclear, "silent. Nothing goes into it".into());
    }
    if notes > 0 && !has_box {
        let says = "silent. It has no Notes box to play its notes";
        return (Silence::NoNotesBox, says.into());
    }
    // What has no notes of its own, such as a reverb, is silent because of what's sent to it.
    if has_box && notes == 0 {
        // Of the grid, only tracks with a clip there have a box that could play.
        let Some((from, to)) = stretch else {
            return (Silence::NoNotes, NO_NOTES.into());
        };
        let clips = timeline(records, track);
        let plays = |clip: &Id| {
            let its = records.plays_at(*clip);
            its.is_some_and(|(at, end)| at < to && end > from)
        };
        let is_cut = |clip: &Id| {
            let at = time_in(records, *clip, "at");
            at.is_some_and(|at| at < to) && records.is_after_the_end(*clip)
        };
        let end = records.set_end();
        return match clips.iter().any(plays) {
            true => (Silence::NoNotes, NO_NOTES.into()),
            false if end.is_some_and(|end| end <= from) || clips.iter().any(is_cut) => {
                let end = names.bars().place(end.unwrap_or_default());
                let says = format!(
                    "silent. The song's end is set at {end}, and nothing on the timeline is heard after it"
                );
                match stops_before(records, track, (from, to)) {
                    true => (Silence::AfterTheEnd, format!("{says}. {MAY_RING}")),
                    false => (Silence::AfterTheEnd, says),
                }
            }
            false if stops_before(records, track, (from, to)) => {
                let says = format!("silent. It has no clip in these bars. {MAY_RING}");
                (Silence::NoClip, says)
            }
            false => (
                Silence::NoClip,
                "silent. It has no clip in these bars".into(),
            ),
        };
    }
    // Such as a shared reverb, whose tail is from what was sent to it earlier.
    let reading = Reading::of(records);
    let is_sent = |other: Id| {
        let sends = reading
            .sends(other)
            .into_iter()
            .any(|send| send.to == track);
        sends || reading.goes_to(other).contains(&track)
    };
    let mut others = records.of(Kind::Track).map(|(id, _)| id);
    let stopped = |other| stretch.is_some_and(|stretch| stops_before(records, other, stretch));
    if !has_box && others.any(|other| is_sent(other) && stopped(other)) {
        let says = format!("{}. {MAY_RING}", unclear(names, track));
        return (Silence::Unclear, says);
    }
    (Silence::Unclear, unclear(names, track))
}

const MAY_RING: &str = "If something from before should still ring there, start at the bar where it began: hear only \
                        starts a few seconds early";

/// It has a clip before this stretch, and none in it.
fn stops_before(records: &Records, track: Id, (from, to): (Ticks, Ticks)) -> bool {
    let clips = timeline(records, track).into_iter();
    let plays: Vec<_> = clips.filter_map(|clip| records.plays_at(clip)).collect();
    let before = plays.iter().any(|(at, _)| *at < from);
    let inside = plays.iter().any(|(at, end)| *at < to && *end > from);
    before && !inside
}

fn unclear(names: &Names, track: Id) -> String {
    let name = names.name(track);
    format!("silent, and it isn't clear why. look {{\"at\": [\"{name}\"]}} shows all of it")
}

/// All through, so nothing moves its mute either.
pub fn is_muted(names: &Names, track: Id) -> bool {
    is_muted_but(names, track, &|_, _| false)
}

fn is_muted_but(names: &Names, track: Id, moved: Moved) -> bool {
    is_still(names, track, (Part::Mute, "mute"), moved, |_, value| {
        *value == Value::Switch(true)
    })
}

fn is_off(names: &Names, track: Id, moved: Moved) -> bool {
    is_still(
        names,
        track,
        (Part::Level, "level"),
        moved,
        |holds, value| {
            let lowest = match holds {
                Hold::Number { low, .. } => *low,
                _ => return false,
            };
            value.number().is_some_and(|level| level <= lowest)
        },
    )
}

/// Nothing of the track can be heard, all through: it's muted or its level is off and it sends nothing from before that,
/// or a track further on holds it up.
pub fn is_unheard(names: &Names, track: Id) -> bool {
    let is_held = is_muted(names, track) || is_off(names, track, &|_, _| false);
    let goes = names.records.goes_to(track);
    is_held && goes.iter().all(|(_, after)| *after) || held_up(names, track).is_some()
}

/// `It goes to Band, and that's muted`: why nothing of a track arrives at the final mix, though it plays. `None` if it
/// arrives, or if it isn't certain that it doesn't.
pub fn held_up(names: &Names, track: Id) -> Option<String> {
    let (mut met, mut next, mut why) = (vec![track], 0, None);
    while let Some(&from) = met.get(next) {
        next += 1;
        let state = match from == track {
            true => None, // its own mute is another reason
            false if is_muted(names, from) => Some("that's muted"),
            false if is_off(names, from, &|_, _| false) => Some("that has its level off"),
            false => None,
        };
        let on = names.records.goes_to(from);
        let on = on
            .into_iter()
            .filter(|(_, after)| state.is_none() || !after);
        let on: Vec<Id> = on.map(|(to, _)| to).collect();
        if on.contains(&Id::MAIN) {
            return None;
        }
        if on.is_empty() && from != track && why.is_none() {
            let state = state.unwrap_or("that goes nowhere");
            why = Some(format!("It goes to {}, and {state}", names.name(from)));
        }
        for to in on {
            if !met.contains(&to) {
                met.push(to);
            }
        }
    }
    why
}

/// Whether one of the track's own settings is like this, and nothing moves it.
fn is_still(
    names: &Names,
    track: Id,
    (part, setting): (Part, &str),
    moved: Moved,
    like: impl Fn(&Hold, &Value) -> bool,
) -> bool {
    let records = names.records_with(track);
    let Some(node) = records.own_node(track, part) else {
        return false;
    };
    let holds = info(records, node).and_then(|info| info.setting(setting));
    let value = records.value(node, &format!("set.{setting}"));
    let is = holds
        .zip(value)
        .is_some_and(|(it, value)| like(&it.holds, &value));
    is && !is_moved(records, node, setting) && !moved(node, setting)
}

/// Whether a cable or automation changes this setting.
pub(super) fn is_moved(records: &Records, node: Id, setting: &str) -> bool {
    let text = |id: Id, field| {
        records
            .get(id)
            .and_then(|record: &Record| record.get(field)?.text())
    };
    let mut cables = records.naming_of(node, Kind::Cable);
    let moved = cables.any(|cable| {
        let to = records.get(cable).and_then(|cable| cable.get("to")?.id());
        to == Some(node) && text(cable, "into") == Some(setting)
    });
    let mut curves = records.naming_of(node, Kind::Curve);
    let automated = curves.any(|curve| text(curve, "setting") == Some(setting));
    moved || automated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::{Small, small};

    fn reason(small: &Small, track: Id, bars: (i64, i64), notes: usize) -> String {
        let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
        let names = Names::new(small.made.song().records());
        why(
            &names,
            track,
            Some((bar(bars.0), bar(bars.1 + 1))),
            &|_, _| false,
            notes,
        )
        .1
    }

    #[test]
    fn nothing_there_to_play() {
        let mut small = small();
        let bass = small.bass;
        // Its clip stops before these bars, so something from it may still ring there.
        let rang = format!("silent. It has no clip in these bars. {MAY_RING}");
        assert_eq!(reason(&small, bass, (9, 12), 0), rang);
        let none = "silent. Its clips have no notes in these bars";
        assert_eq!(reason(&small, bass, (8, 9), 0), none);
        let bare = small.made.track("Bare", 4.0);
        let no_box = "silent. It has no Notes box to play its notes";
        assert_eq!(reason(&small, bare, (1, 1), 3), no_box);
        // It could be a reverb, and then its having no clips says nothing.
        let unclear = "silent, and it isn't clear why. look {\"at\": [\"Bare\"]} shows all of it";
        assert_eq!(reason(&small, bare, (1, 1), 0), unclear);
    }

    #[test]
    fn only_effects_and_nothing_goes_into_them() {
        let mut small = small();
        let hall = small.made.track("Hall", 4.0);
        let records = small.made.song().records();
        let [from, to] = [Part::In, Part::Mute].map(|part| records.own_node(hall, part).unwrap());
        let filter = small.made.node(hall, "filter", "Filter");
        small.made.joined(from, filter, "sound");
        small.made.joined(filter, to, "sound");
        let says = "silent. Nothing goes into it";
        assert_eq!(reason(&small, hall, (1, 1), 0), says);
        // It has no use for a Notes box either.
        assert_eq!(reason(&small, hall, (1, 1), 3), says);
    }

    /// What has no Notes box, such as a shared reverb, rings on from what was sent to it.
    #[test]
    fn something_sent_to_it_earlier_may_still_ring() {
        let mut small = small();
        let track = |small: &Small, name| {
            let records = small.made.song().records();
            let mut all = records.of(Kind::Track).map(|(id, _)| id);
            all.find(|id| records.name(*id) == Some(name)).unwrap()
        };
        let reverb = track(&small, "Reverb");
        let unclear = "silent, and it isn't clear why. look {\"at\": [\"Reverb\"]} shows all of it";
        // Nothing sent to it has a clip yet.
        assert_eq!(reason(&small, reverb, (9, 12), 0), unclear);
        let pads = track(&small, "Pads");
        small.made.clip(pads, "Held", 0.0, 4.0, 4.0);
        let rings = format!("{unclear}. {MAY_RING}");
        assert_eq!(reason(&small, reverb, (9, 12), 0), rings);
        assert_eq!(reason(&small, reverb, (1, 1), 0), unclear);
    }

    #[test]
    fn unheard_when_it_or_all_it_goes_through_is_muted_or_off() {
        let mut small = small();
        let bass = small.bass;
        let is_unheard = |small: &Small| {
            let names = Names::new(small.made.song().records());
            super::is_unheard(&names, bass)
        };
        assert!(!is_unheard(&small));
        let level = small.made.own(bass, Part::Level);
        small.made.set(level, "set.level", -60.0, "Robin");
        assert!(is_unheard(&small));
        small.made.set(level, "set.level", 0.0, "Robin");
        // Only into a group, which is then muted.
        let band = small.made.track("Band", 4.0);
        let records = small.made.song().records();
        let from_bass = |id: &Id| {
            records
                .get(*id)
                .unwrap()
                .get("from")?
                .id()
                .filter(|it| *it == bass)
        };
        let out = records
            .naming_of(bass, Kind::Cable)
            .find(|id| from_bass(id).is_some());
        small.made.set(out.unwrap(), "to", Value::Id(band), "Robin");
        assert!(!is_unheard(&small));
        let mute = small.made.own(band, Part::Mute);
        small.made.set(mute, "set.mute", true, "Robin");
        assert!(is_unheard(&small));
    }

    #[test]
    fn muted_or_turned_off_only_if_nothing_moves_that() {
        let mut small = small();
        let bass = small.bass;
        let unclear = "silent, and it isn't clear why. look {\"at\": [\"Bass\"]} shows all of it";
        assert_eq!(reason(&small, bass, (1, 1), 3), unclear);
        let level = small.made.own(bass, Part::Level);
        small.made.set(level, "set.level", -60.0, "Robin");
        assert_eq!(reason(&small, bass, (1, 1), 3), "silent. Its level is off");
        // Nothing moves its place between left and right into this.
        small.made.moved(small.energy, level, "pan", 10.0);
        assert_eq!(reason(&small, bass, (1, 1), 3), "silent. Its level is off");
        small.made.moved(small.energy, level, "level", 10.0);
        assert_eq!(reason(&small, bass, (1, 1), 3), unclear);
        let mute = small.made.own(bass, Part::Mute);
        small.made.set(mute, "set.mute", true, "Robin");
        assert_eq!(reason(&small, bass, (1, 1), 3), "silent. It's muted");
        // Being muted goes before having no clip there.
        assert_eq!(reason(&small, bass, (9, 9), 0), "silent. It's muted");
        // Automation can take the mute off in some of these bars.
        let curve = [("node", mute.into()), ("setting", "mute".into())];
        small.made.make(Kind::Curve, curve);
        assert_eq!(reason(&small, bass, (1, 1), 3), unclear);
    }
}
