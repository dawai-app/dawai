//! Another song in place of the one that's open, while dawai runs.
use super::{OpenSong, OpenedBy};
use crate::exports::FromSong;
use crate::from_window::no_more_files;
use crate::shelf::{Ready, Shelf};
use crate::{Export, Exports, Moves, What};
use link::{Apart, ExportIs, Saving};
use song::Who;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use time::Ticks;
use tools::{Closing, Exporter, Exporting, HowItIs, OtherSong, Saved, Songs};

impl OpenSong {
    /// From here on another song can be opened.
    pub fn has_shelf(&mut self, shelf: Shelf) {
        self.shelf = Some(shelf);
    }

    /// Goes up with every song that's opened in place of another. What was begun in one song never goes on in the next.
    pub fn run(&self) -> u64 {
        self.run
    }

    /// Whether the person has a window open.
    pub(crate) fn is_seen(&self) -> bool {
        self.is_seen
    }

    pub fn has_window(&mut self, is_seen: bool) {
        self.is_seen = is_seen;
        if !is_seen {
            self.records_no_more();
        }
    }

    /// A file of this song goes into the songs folder, also if the song lies somewhere else.
    pub(crate) fn exporter(
        &mut self,
        bars: Option<(Ticks, Ticks)>,
        stems: bool,
    ) -> Result<Box<dyn Exporter>, String> {
        let songs = self.shelf.as_ref().and_then(Shelf::songs_folder);
        let songs =
            songs.ok_or("This song isn't kept in a folder, so there's nowhere to export it to")?;
        let songs = songs.to_path_buf();
        let what = match bars {
            _ if stems => What::Stems { bars },
            None => What::Song,
            Some((from, to)) => What::Bars {
                from,
                to,
                tracks: vec![],
                only_these: false,
                launched: vec![],
                given: None,
            },
        };
        let apart = self.stage.apart_from_a_file(stems);
        let left_out = self.stage.left_out_of_a_file(bars, stems);
        Ok(Box::new(FromSong {
            apart: Apart::new(&apart, &left_out, self.stage.song().records()),
            render: self.to_hear(what),
            songs,
            exports: self.exports()?,
            folders: self.folders(),
        }))
    }

    pub(crate) fn being_exported(&self) -> Vec<Box<dyn Exporting>> {
        let all = self.exports.iter().flat_map(Exports::list);
        all.map(|one| Box::new(one) as Box<dyn Exporting>).collect()
    }

    /// The same, as windows are told.
    pub(crate) fn exports_for_windows(&self) -> Vec<link::Export> {
        let all = self.exports.iter().flat_map(Exports::list);
        all.map(|one| link::Export {
            number: one.number(),
            name: one.name(),
            by: one.by().clone(),
            by_name: one.by_name().into(),
            bars: one.bars(),
            folder: one.picked().map(String::from),
            apart: one.apart().clone(),
            how: match one.how() {
                HowItIs::Waiting => ExportIs::Waiting,
                HowItIs::Going { done } => ExportIs::Going(done),
                HowItIs::Done(done) => ExportIs::Done {
                    seconds: done.seconds,
                    over: done.over,
                    silent: done.silent,
                    files: done.files,
                    still_sounding: done.still_sounding,
                    broke: done.broke,
                },
                HowItIs::Failed(why) => ExportIs::Failed(why),
                HowItIs::Cancelled { .. } => ExportIs::Cancelled,
            },
        })
        .collect()
    }

    /// Whoever asked for it. Says whether there's one with this number.
    pub(crate) fn cancel_export(&self, number: u64, by: &Who) -> bool {
        let one = self.export(number);
        one.inspect(|one| one.cancel(Some(by))).is_some()
    }

    /// The one with this number, if it's still in the list.
    pub(crate) fn export(&self, number: u64) -> Option<Export> {
        let mut all = self.exports.iter().flat_map(Exports::list);
        all.find(|one| one.number() == number)
    }

    /// `copies`: if this song is to be copied.
    pub(crate) fn songs(&self, copies: bool) -> Result<Box<dyn Songs>, String> {
        let (Some(shelf), Some(samples)) = (&self.shelf, &self.samples) else {
            return Err(
                "this song isn't kept in a folder, so dawai can't go from it to another".into(),
            );
        };
        // Without its history, which can be long.
        let song = copies.then(|| self.stage.song().without_history());
        Ok(Box::new(shelf.there(
            song.map(|song| (song, samples.clone(), self.newest())),
        )))
    }

    /// Whether everything is on the disk, and the song before is closed: until then that one can't be opened again. It doesn't wait.
    pub(crate) fn saved(&mut self) -> Saved {
        // What a hand is doing just now is part of it too.
        self.all_let_go();
        self.save_soon();
        match self.saving() {
            Saving::Never => Saved::Cant("it isn't kept in a folder".into()),
            Saving::Failing(why) => Saved::Cant(why),
            Saving::Yes if self.is_saved() && self.closing.strong_count() == 0 => Saved::All,
            Saving::Yes => Saved::NotYet,
        }
    }

    /// Puts a song that's ready in place of this one, and keeps what belongs to dawai and not to a song. It's paused.
    /// Look at [`saved`](Self::saved) in the same turn: this one can't be saved after
    /// this. What still rings of it fades out in 5 ms: its devices are off the screen, so nobody could turn it down. `name`: what `by` is called.
    ///
    /// The work that's left can wait for the disk, so it's done elsewhere.
    pub(crate) fn opens(&mut self, ready: Ready, by: &Who, name: &str) -> Closing {
        // If it can't be paused, there's no player to stop.
        let _ = self.pause();
        self.drops_its_player();
        let Ready { opened, reader, at } = ready;
        let moves = std::mem::replace(&mut self.moves, Moves::Nothing);
        let next = OpenSong::opened(opened, moves, self.you.clone()).read_by(reader);
        let mut old = std::mem::replace(self, next);

        self.run = old.run + 1;
        // Goes on, so that nothing late about the last song fits this one.
        self.turn = old.turn + 1;
        self.runs = old.runs.for_another_song();
        self.renders = old.renders.take();
        self.works = old.works.take();
        self.reads_files = old.reads_files.take();
        self.guests.folders = old.guests.folders.take();
        self.racks = old.racks.take();
        self.keeping = old.keeping.take();
        self.exports = old.exports.take();
        self.measurements = old.measurements.take();
        if let Some(measurements) = &mut self.measurements {
            measurements.forget();
        }
        self.cant_play = old.cant_play;
        self.leaves = old.leaves.take();
        self.late = old.late;
        self.is_seen = old.is_seen;
        self.called = std::mem::take(&mut old.called);
        self.agents = std::mem::replace(&mut old.agents, Err(String::new()));

        let mut shelf = old.shelf.take();
        let before = shelf.as_ref().map(Shelf::name).unwrap_or_default();
        let remembers = shelf.as_mut().map(|shelf| shelf.opens(at, self.run));
        let now = shelf.as_ref().map(Shelf::name).unwrap_or_default();
        self.shelf = shelf;

        // One that hasn't been told of the last song still thinks of the one before that.
        self.knows = std::mem::take(&mut old.knows);
        for one in old.people.iter().filter(|one| !one.is_person) {
            let who = Who::new(&one.id);
            self.knows.entry(who).or_insert_with(|| before.clone());
        }
        self.knows.insert(by.clone(), now);
        self.opened_by = Some(OpenedBy {
            name: name.into(),
            is_person: by.is_person(),
            before,
        });

        // Those here now may have come since dawai looked who it knows.
        let mut named = std::mem::take(&mut old.named);
        let here = tools::Dawai::people(&old);
        named.retain(|one| here.iter().all(|now| now.who != one.who));
        named.extend(here);
        // Those of the last song, and with them whoever was only listed there.
        self.visitors = std::mem::take(&mut old.people);
        self.visitors.retain(|one| !one.is_person);
        self.names(&named);
        self.tells_who_there_is();

        let (mut saver, stage) = (old.saver.take(), old.stage);
        if let Some(saver) = &mut saver {
            // How far each agent has seen it, which isn't written each time.
            saver.save_people(&old.known);
        }
        // Its sounds can be many megabytes, so they're let go of there too.
        let sounds = (
            old.recordings,
            old.translator,
            old.reader.take(),
            old.arrived,
        );
        let (came, works) = (std::mem::take(&mut old.came), self.works.clone());
        let not_remembered = self.not_remembered.clone();
        let is_closing = Arc::new(());
        self.closing = Arc::downgrade(&is_closing);
        Box::new(move || {
            let _is_closing = is_closing;
            drop(sounds);
            no_more_files(came, works.as_ref());
            let went = saver.map_or(Ok(()), |saver| saver.close(stage.song()));
            // Everything was on the disk before this one went, so nothing of it is lost.
            let closed = went.map_err(|why| {
                format!(
                    "The song that was open before is saved, but it couldn't be closed well: {why}."
                )
            });
            let remembered = remembers.map_or(Ok(()), |remembers| remembers());
            not_remembered.store(remembered.is_err(), Ordering::Relaxed);
            [closed, remembered]
                .into_iter()
                .filter_map(Result::err)
                .collect()
        })
    }

    /// That another song is open than this agent thinks, and which one that was. Only once.
    pub(crate) fn other_song(&mut self, who: &Who) -> Option<OtherSong> {
        let now = self.shelf.as_ref()?.name();
        let knows = self.knows.get_mut(who).filter(|knows| **knows != now)?;
        Some(OtherSong {
            by: match &self.opened_by {
                Some(OpenedBy {
                    is_person: true, ..
                }) => "The person".into(),
                Some(one) => one.name.clone(),
                None => return None,
            },
            before: std::mem::replace(knows, now.clone()),
            now,
        })
    }
}
