//! Holding a switch for a stretch of the song, such as a stutter for a fill. It's made from curves alone, so there's nothing new
//! in the song: "Fills" in plan/song-format.md has the rules.
use super::curves::{Point, part_of, points as points_of, value_at};
use super::{AddNode, CurveOf, Deed, Ends, Place, ReplaceStretch, SongDraft, refuse};
use crate::{Hold, Id, Kind, Record, Records, Refusal, Step, Timed, Value, Why};
use time::Ticks;

/// Which switch, and what else is set while it's held: for a stutter that's `hold`, and how long its slices are. The song knows no
/// real node, so whoever asks says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switched {
    pub node: Id,
    pub switch: String,
    pub with: Vec<String>,
}

/// From here until just before there. What was held there makes way.
#[derive(Clone, Debug)]
pub struct HoldSwitch {
    pub track: Id,
    /// Which one, if the track has several of this type.
    pub node: Option<Id>,
    pub is: String,
    /// What it's called if there's none yet: then one is added last in the track's sound.
    pub name: String,
    pub switch: String,
    pub with: Vec<(String, Value)>,
    pub from: Ticks,
    pub until: Ticks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub node: Id,
    /// Whether it had to be added.
    pub added: bool,
}

type Stretch = (Ticks, Ticks);

/// One time that a switch is held, without letting go in between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Catch {
    pub from: i64,
    /// The first moment it isn't any more. Nothing if it's never let go.
    pub until: Option<i64>,
}

/// Every time that a switch with these points is held, in order.
pub(super) fn catches(points: &[Point]) -> Vec<Catch> {
    let mut all: Vec<Catch> = vec![];
    let mut is_on = false;
    for (n, point) in points.iter().enumerate() {
        let on = point.value == Value::Switch(true);
        match (is_on, on) {
            (false, true) => all.push(Catch {
                // What a curve has at its first point it has before that too.
                from: if n == 0 { 0 } else { point.at },
                until: None,
            }),
            (true, false) => all.last_mut().expect("it's on").until = Some(point.at),
            _ => {}
        }
        is_on = on;
    }
    all
}

/// Whether the song's own curve holds the switch at this moment.
pub(crate) fn is_held(records: &Records, of: &Switched, at: i64) -> bool {
    let curve = curve_of(of, &of.switch).find(records);
    let points = curve.map_or(vec![], |curve| points_of(records, curve));
    let now = points.iter().rfind(|point| point.at <= at);
    now.or(points.first())
        .is_some_and(|point| point.value == Value::Switch(true))
}

impl SongDraft<'_> {
    /// One that starts where another ends goes on with it: the switch isn't let go in between.
    pub fn hold_switch(&mut self, hold: HoldSwitch) -> Result<Held, Refusal> {
        self.larger(|draft| {
            let held = draft.switched_node(&hold)?;
            let of = Switched {
                node: held.node,
                switch: hold.switch,
                with: hold
                    .with
                    .iter()
                    .map(|(setting, _)| setting.clone())
                    .collect(),
            };
            draft.is_a_switch(&of)?;
            let on = (of.switch.clone(), Value::Switch(true));
            for (setting, value) in [on].into_iter().chain(hold.with) {
                let first = Timed {
                    at: hold.from,
                    value,
                    line: false,
                };
                draft.put_held(&of, setting, vec![first], (hold.from, hold.until))?;
            }
            let (from, until) = (hold.from, hold.until);
            Ok((held, Deed::Held { of, from, until }))
        })
    }

    /// Lets the switch go there. When it isn't held anywhere any more, its curves go too, and the node stays.
    pub fn let_go(&mut self, of: &Switched, from: Ticks, until: Ticks) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.is_a_switch(of)?;
            draft.release(of, (from, until))?;
            draft.end_if_never_held(of)?;
            let of = of.clone();
            Ok(((), Deed::LetGo { of, from, until }))
        })
    }

    /// Everything that's held there, with what's set, now begins at `to`.
    pub fn move_held(
        &mut self,
        of: &Switched,
        from: Ticks,
        until: Ticks,
        to: Ticks,
    ) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.is_a_switch(of)?;
            let mut all = draft.what_is_held(of, (from, until))?;
            for point in all.iter_mut().flat_map(|(_, points)| points) {
                point.at.0 += to.0 - from.0;
            }
            draft.release(of, (from, until))?;
            let there = (to, Ticks(to.0 + until.0 - from.0));
            for (setting, points) in all {
                draft.put_held(of, setting, points, there)?;
            }
            draft.end_if_never_held(of)?;
            let of = of.clone();
            Ok(((), Deed::MovedHeld { of, from, to }))
        })
    }

    /// Makes it start or end somewhere else. What's set at an end that moves out goes on until there.
    pub fn resize_held(
        &mut self,
        of: &Switched,
        (from, until): Stretch,
        (new_from, new_until): Stretch,
    ) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.is_a_switch(of)?;
            let stays = (from.max(new_from), until.min(new_until));
            let mut all = draft.what_is_held(of, stays)?;
            for (_, points) in &mut all {
                points[0].at = new_from;
            }
            draft.release(of, (from, until))?;
            for (setting, points) in all {
                draft.put_held(of, setting, points, (new_from, new_until))?;
            }
            draft.end_if_never_held(of)?;
            let deed = Deed::ResizedHeld {
                of: of.clone(),
                was: (from, until),
                is: (new_from, new_until),
            };
            Ok(((), deed))
        })
    }

    /// Makes two of it: the switch is let go for the one tick before this, so it's pressed again exactly here.
    pub fn cut_held(&mut self, of: &Switched, at: Ticks) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.is_a_switch(of)?;
            let is_held = |at| Some(draft.held_at(of, &of.switch, at)?.0 == Value::Switch(true));
            if at.0 < 2 || is_held(at.0 - 2) != Some(true) || is_held(at.0) != Some(true) {
                return refuse(
                    "it isn't held on both sides of that place",
                    "Choose a place inside it",
                    Why::NotAllowed,
                    of.node,
                );
            }
            let before = Ticks(at.0 - 1);
            let off = Timed {
                at: before,
                value: false.into(),
                line: false,
            };
            draft.put_held(of, of.switch.clone(), vec![off], (before, at))?;
            Ok(((), Deed::SplitHeld(of.clone(), at)))
        })
    }

    pub(super) fn is_a_switch(&self, of: &Switched) -> Result<(), Refusal> {
        for setting in &of.with {
            self.curved(&curve_of(of, setting))?;
        }
        if self.curved(&curve_of(of, &of.switch))?.holds == Hold::Switch {
            return Ok(());
        }
        refuse(
            format!("{} of {} isn't a switch", of.switch, of.node),
            "Name a setting that's on or off",
            Why::NotAllowed,
            of.node,
        )
    }

    fn switched_node(&mut self, hold: &HoldSwitch) -> Result<Held, Refusal> {
        let records = self.records();
        let is_one = |node: &Record| {
            node.owner() == Some(hold.track)
                && node.get("is").and_then(Value::text) == Some(hold.is.as_str())
        };
        let all = records.of(Kind::Node).filter(|(_, node)| is_one(node));
        let all: Vec<Id> = all.map(|(id, _)| id).collect();
        if let Some(node) = hold.node {
            let there = records.get(node).and_then(|node| node.get("is")?.text());
            if there != Some(hold.is.as_str()) || records.track_of(node) != Some(hold.track) {
                return refuse(
                    format!("{node} isn't a {} on {}", hold.is, hold.track),
                    "Name one that's on the track",
                    Why::NotThere,
                    node,
                );
            }
            let added = false;
            return Ok(Held { node, added });
        }
        match all.as_slice() {
            [node] => Ok(Held {
                node: *node,
                added: false,
            }),
            [] => {
                let add = AddNode {
                    place: Place::In(hold.track),
                    is: hold.is.clone(),
                    name: hold.name.clone(),
                    box_name: hold.name.clone(),
                    set: vec![],
                };
                let node = self.add_node(add)?.node;
                Ok(Held { node, added: true })
            }
            several => {
                let names: Vec<String> = several.iter().map(Id::to_string).collect();
                refuse(
                    format!("{} has more than one {}", hold.track, hold.is),
                    format!("Say which: {}", names.join(", ")),
                    Why::NotAllowed,
                    hold.track,
                )
            }
        }
    }

    /// The value of one of its settings there, and whether it goes in a line to the next. Nothing for a node that isn't there.
    fn held_at(&self, of: &Switched, setting: &str, at: i64) -> Option<(Value, bool)> {
        let curve = curve_of(of, setting);
        let info = self.curved(&curve).ok()?;
        let points = curve.find(self.records());
        let points = points.map(|curve| points_of(self.records(), curve));
        // A curve without a point changes nothing.
        match points.filter(|points| !points.is_empty()) {
            Some(points) => Some(value_at(&info, &points, at)),
            None => {
                let stored = self.records().value(of.node, &format!("set.{setting}"))?;
                Some((stored, false))
            }
        }
    }

    /// What each of its settings does there. The first point is where the stretch begins.
    fn what_is_held(
        &self,
        of: &Switched,
        (from, until): Stretch,
    ) -> Result<Vec<(String, Vec<Timed>)>, Refusal> {
        let settings = [&of.switch].into_iter().chain(&of.with);
        let all = settings.map(|setting| {
            let curve = curve_of(of, setting);
            let info = self.curved(&curve).ok()?;
            let points = curve.find(self.records());
            let points = points.map_or(vec![], |curve| points_of(self.records(), curve));
            if !points.is_empty() {
                return Some((setting.clone(), part_of(&info, &points, from.0, until.0)));
            }
            let (value, line) = self.held_at(of, setting, from.0)?;
            let at = from;
            Some((setting.clone(), vec![Timed { at, value, line }]))
        });
        match all.collect() {
            Some(all) if from < until => Ok(all),
            _ => refuse(
                "there's nothing held in that stretch",
                "Choose one that begins at the start or later, and ends after that",
                Why::NotAllowed,
                of.node,
            ),
        }
    }

    pub(super) fn put_held(
        &mut self,
        of: &Switched,
        setting: String,
        points: Vec<Timed>,
        (from, until): Stretch,
    ) -> Result<(), Refusal> {
        let change = ReplaceStretch {
            of: curve_of(of, &setting),
            from,
            until,
            points,
            within: None,
            ends: Ends::AsBefore,
        };
        self.replace_stretch(change).map(drop)
    }

    /// Lets go there. What else was set for it goes back to what it was before that.
    pub(super) fn release(&mut self, of: &Switched, there: Stretch) -> Result<(), Refusal> {
        let off = Timed {
            at: there.0,
            value: false.into(),
            line: false,
        };
        if curve_of(of, &of.switch).find(self.records()).is_some() {
            self.put_held(of, of.switch.clone(), vec![off], there)?;
        }
        for setting in &of.with {
            self.put_held(of, setting.clone(), vec![], there)?;
        }
        Ok(())
    }

    pub(super) fn end_if_never_held(&mut self, of: &Switched) -> Result<(), Refusal> {
        let records = self.records();
        let Some(switch) = curve_of(of, &of.switch).find(records) else {
            return Ok(());
        };
        let on = Value::Switch(true);
        let stored = records.value(of.node, &format!("set.{}", of.switch));
        let is_held = points_of(records, switch)
            .iter()
            .any(|point| point.value == on);
        // Without the curve, one that's on by itself would be held all the time.
        if is_held || stored == Some(on) {
            return Ok(());
        }
        let with = of.with.iter();
        let with = with.filter_map(|setting| curve_of(of, setting).find(records));
        for curve in with.chain([switch]).collect::<Vec<_>>() {
            self.step(Step::Remove(curve))?;
        }
        Ok(())
    }
}

/// The arrangement's. Fills belong to the song and never to a clip.
pub(super) fn curve_of(of: &Switched, setting: &str) -> CurveOf {
    CurveOf {
        node: of.node,
        setting: setting.into(),
        clip: None,
    }
}
