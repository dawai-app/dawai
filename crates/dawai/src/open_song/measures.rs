//! What it takes from the song to measure it for a person, and setting the push that was found. The rest of the work is done
//! elsewhere: see `measuring.rs`.
use super::OpenSong;
use crate::What;
use crate::measuring::{self, Measurements};
use link::{MeasurementIs, ToMeasure};
use song::{Id, Kind, Step};
use stage::{Ask, Asked, Refused};
use tools::{NoPush, Stretch};

impl OpenSong {
    /// Measures the song as it's written, with every edit in it, also those that are still waiting to land.
    pub(super) fn measures(&mut self, what: ToMeasure) -> Result<u64, String> {
        let song = self.stage.song().records().clone();
        let whole = Stretch::whole_song(&song);
        let whole =
            whole.ok_or("There's nothing on the timeline, so there's nothing to measure")?;
        let bars = match what {
            ToMeasure::WholeSong | ToMeasure::Push => whole,
            // Where it's heard: the stage is ahead of that.
            ToMeasure::FourBars => Stretch::from_place(&song, self.sounding().at, 4),
        };
        let mut tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
        tracks.retain(|id| *id != Id::MAIN);
        let not_loaded = tools::not_loaded(&*self, &song, &tracks);
        let aim = match what {
            ToMeasure::Push => {
                // With a recording that's silent now, it'd be far too loud once that's back.
                if let Some(one) = not_loaded.first() {
                    let name = &one.name;
                    return Err(format!(
                        "“{name}” isn't loaded, so the song would be measured too quiet"
                    ));
                }
                let aim = song.value(Id::SONG, "aim");
                let aim = aim.and_then(|aim| aim.number());
                let aim = aim.ok_or("The song has no loudness to aim for. Choose one first")?;
                Some((self.free_push()?, aim))
            }
            ToMeasure::WholeSong | ToMeasure::FourBars => None,
        };
        let waiting = self.stage.waiting().into_iter();
        let mut not_landed: Vec<u64> = waiting
            .filter(|one| !one.is_cue)
            .map(|one| one.number)
            .collect();
        not_landed.sort_unstable();
        let asked = measuring::Asked {
            after: self.newest_change(),
            // What's rendered of it is worked out on the thread for it.
            render: self.to_hear_in(song, What::Song),
            what,
            aim,
            bars,
            not_landed,
            not_loaded,
        };
        if self.measurements.is_none() {
            self.measurements = Some(Measurements::start(self.renders()?)?);
        }
        let measurements = self.measurements.as_mut().expect("it was just started");
        Ok(measurements.begin(asked))
    }

    /// Its number, or 0 if there's none.
    fn newest_change(&self) -> u64 {
        let newest = self.stage.song().since(0).next_back();
        newest.map_or(0, |change| change.number)
    }

    /// The setting that makes the final mix louder, if one number says how much. Or why not, for a person.
    fn free_push(&self) -> Result<(Id, &'static str), String> {
        let song = self.stage.song().records();
        let (node, setting) = tools::can_find_push(song).map_err(|no| match no {
            NoPush::NoLimiter => "There's no limiter on Master".to_string(),
            NoPush::Off(id) if id.kind() == Kind::Rack => {
                let name = song.name(id).unwrap_or("Untitled");
                format!("The limiter's rack “{name}” is off. Turn it on first")
            }
            NoPush::Off(_) => "The limiter is off. Turn it on first".into(),
            NoPush::MovedBy(from) => {
                let name = song.name(from).unwrap_or("Something");
                format!("“{name}” moves it. Disconnect that first")
            }
            NoPush::Automated(_) => "It's automated. Take its automation away first".into(),
        })?;
        let taken = self.stage.settings();
        match { taken.iter() }.any(|one| one.node == node && one.setting == setting) {
            true => Err("A hand, a fade or a player has it right now".into()),
            false => Ok((node, setting)),
        }
    }

    /// Sets the push that was found, as one edit, and it slides there as a knob does. Only the one there is, that nobody
    /// cancelled, and only in the song it was found for.
    pub(super) fn sets_the_push(
        &mut self,
        number: u64,
        ask: Ask,
    ) -> Result<Option<Asked>, Refused> {
        let no = |wrong: &str, fix: &str| Refused::Stage {
            wrong: wrong.into(),
            fix: fix.into(),
        };
        let now = self.measurements.as_ref().and_then(|all| all.now());
        let now = now.filter(|one| one.number == number);
        let Some((MeasurementIs::Found(found), after)) = now.map(|one| (one.how, one.after)) else {
            return Err(no("What was found isn't there any more", "Try again"));
        };
        if self.newest_change() != after {
            return Err(no("The song has changed meanwhile", "Try again"));
        }
        let (limiter, setting) = self.free_push().map_err(|why| no(&why, "Then try again"))?;
        let to = Step::set(limiter, format!("set.{setting}"), found.push);
        self.edit(vec![to], ask)
    }
}
