//! What it takes from the song to measure it for a person. All the work is done elsewhere: see `measuring.rs`.
use super::OpenSong;
use crate::What;
use crate::measuring::{Asked, Measurements};
use link::ToMeasure;
use song::{Id, Kind};
use tools::Stretch;

impl OpenSong {
    /// Measures the song as it's written, with every edit in it, also those that are still waiting to land.
    pub(super) fn measures(&mut self, what: ToMeasure) -> Result<u64, String> {
        let song = self.stage.song().records().clone();
        let whole = Stretch::whole_song(&song);
        let whole =
            whole.ok_or("There's nothing on the timeline, so there's nothing to measure")?;
        let bars = match what {
            ToMeasure::WholeSong => whole,
            // Where it's heard: the stage is ahead of that.
            ToMeasure::FourBars => Stretch::from_place(&song, self.sounding().at, 4),
        };
        let mut tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
        tracks.retain(|id| *id != Id::MAIN);
        let not_loaded = tools::not_loaded(&*self, &song, &tracks);
        let newest = self.stage.song().since(0).next_back();
        let waiting = self.stage.waiting().into_iter();
        let mut not_landed: Vec<u64> = waiting
            .filter(|one| !one.is_cue)
            .map(|one| one.number)
            .collect();
        not_landed.sort_unstable();
        let asked = Asked {
            after: newest.map_or(0, |change| change.number),
            // What's rendered of it is worked out on the thread for it.
            render: self.to_hear_in(song, What::Song),
            what,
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
}
