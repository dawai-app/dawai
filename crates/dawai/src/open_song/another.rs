//! Another song in place of the one that's open, while dawai runs.
use super::{OpenSong, OpenedBy};
use crate::exports::FromSong;
use crate::from_window::no_more_files;
use crate::shelf::{Closed, InFinder, Ready, Shelf, There};
use crate::{Export, Exports, Moves, What};
use link::{Apart, ExportIs, Saving};
use song::saving::Saver;
use song::{By, Id, Song, Step, Who};
use stage::{Ask, Refused, When};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use time::Ticks;
use tools::{
    Closing, Exporter, Exporting, HowItIs, No, OtherSong, Refusal, Saved, Tries, check_name,
    check_new_name,
};

impl OpenSong {
    /// From here on another song can be opened.
    pub fn has_shelf(&mut self, mut shelf: Shelf) {
        shelf.keeps_up(self.not_remembered.clone());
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

    /// The other songs there are.
    pub(crate) fn there(&self) -> Result<There, String> {
        let (Some(shelf), Some(_)) = (&self.shelf, &self.samples) else {
            return Err(
                "this song isn't kept in a folder, so dawai can't go from it to another".into(),
            );
        };
        Ok(shelf.there(self.calls_itself()))
    }

    /// What windows know this song by, and what its folder is in. None if it's kept nowhere.
    pub(crate) fn number(&self) -> Option<u64> {
        let shelf = self.shelf.as_ref()?;
        Some(shelf.open() as u64 + 1)
    }

    pub(crate) fn lies_in(&self) -> Option<String> {
        self.shelf.as_ref().map(Shelf::lies_in)
    }

    /// Whether everything is on the disk, and the song before is closed: until then that one can't be opened again. It doesn't wait.
    pub(crate) fn saved(&mut self) -> Saved {
        // What a hand is doing just now is part of it too.
        self.all_let_go();
        self.save_soon();
        match self.saving() {
            Saving::Never => Saved::Cant("it isn't kept in a folder".into()),
            Saving::Failing(why) => Saved::Cant(why),
            // Whoever asked for a version hears of it first.
            Saving::Yes if self.saver.as_ref().is_some_and(Saver::is_at_a_version) => Saved::NotYet,
            Saving::Yes if self.is_saved() && self.closing.strong_count() == 0 => Saved::All,
            Saving::Yes => Saved::NotYet,
        }
    }

    /// Puts a song that's ready in place of this one, and keeps what belongs to dawai and not to a song. It's paused.
    /// Look at [`saved`](Self::saved) in the same turn: this one can't be saved after
    /// this. What still rings of it fades out in 5 ms: its devices are off the screen, so nobody could turn it down. `name`: what `by` is called.
    ///
    /// What was played in it and not kept is put aside, and goes on if `ready` is a song that was open before: see `aside.rs`.
    ///
    /// The work that's left can wait for the disk, so it's done elsewhere.
    pub(crate) fn opens(&mut self, ready: Ready, by: &Who, name: &str) -> Closing {
        self.stops_saving_as();
        // If it can't be paused, there's no player to stop.
        let _ = self.pause();
        self.drops_its_player();
        self.stage.rests(by);
        let Ready {
            opened,
            reader,
            is_told,
            instead,
            at_version,
        } = ready;
        let place = opened.place.clone();
        let moves = std::mem::replace(&mut self.moves, Moves::Nothing);
        let next = OpenSong::opened(opened, moves, self.you.clone()).read_by(reader);
        let mut old = std::mem::replace(self, next);

        self.run = old.run + 1;
        self.back = old.back.clone();
        // There's no other "Save as" before nothing is left of that one, and quitting waits for it too.
        self.saving_as = std::mem::take(&mut old.saving_as);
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

        self.knows = std::mem::take(&mut old.knows);
        let tried = old.lose_tried_sounds();
        let (mut before, mut remembers, mut goes_aside) = (String::new(), None, None);
        if let Some(mut shelf) = old.shelf.take() {
            let was = shelf.open();
            self.aside = std::mem::take(&mut old.aside);
            self.aside.puts(was, std::mem::take(&mut old.private));
            remembers = Some(shelf.opens(place, instead, old.calls_itself(), self.run));
            shelf.keeps_up(self.not_remembered.clone());
            before = shelf.called(was, self.calls_itself());
            // One that hasn't been told of the last song still thinks of the one before that.
            for one in old.people.iter().filter(|one| !one.is_person) {
                let who = Who::new(&one.id);
                self.knows.entry(who).or_insert(was);
            }
            self.knows.insert(by.clone(), shelf.open());
            if let Some(stage) = self.aside.gives_stage(shelf.open(), self.stage.song()) {
                self.stage = stage;
            }
            let newest = self.newest();
            let back = self.aside.gives(shelf.open(), newest);
            (self.private, self.lost_tries) = (back.tries, back.lost);
            // Their ids are from before the song was closed.
            let makes = self.private.values().flat_map(Tries::makes);
            self.stage.make_steps(|song| song.can_still_make(makes));
            self.shelf = Some(shelf);
            goes_aside = Some(was);
        }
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
        // Last, so that it's as if they had opened it in a song that's open.
        self.at_version = at_version.map(|at| self.goes_to(at));

        let (mut saver, song) = (old.saver.take(), old.stage.song().clone());
        if let Some(was) = goes_aside {
            self.aside.puts_stage(was, old.stage);
        }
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
            no_more_files(came, tried, works.as_ref());
            let went = saver.map_or(Ok(()), |saver| saver.close(&song));
            // Everything was on the disk before this one went, so nothing of it is lost.
            let closed = went.map_err(|why| {
                format!(
                    "The song that was open before is saved, but it couldn't be closed well: {why}."
                )
            });
            let Some(remembers) = remembers else {
                return closed.err().into_iter().collect();
            };
            let Closed {
                remembered,
                followed,
            } = remembers(closed.is_ok());
            not_remembered.store(remembered.is_err(), Ordering::Relaxed);
            let followed = followed.or_else(|why| if is_told { Ok(()) } else { Err(why) });
            [closed, remembered, followed]
                .into_iter()
                .filter_map(Result::err)
                .collect()
        })
    }

    /// That another song is open than this agent thinks, and which one that was. Only once. With a new name it's still the same
    /// song.
    pub(crate) fn other_song(&mut self, who: &Who) -> Option<OtherSong> {
        let shelf = self.shelf.as_ref()?;
        if shelf.is_going_over() {
            return None;
        }
        let now = shelf.open();
        let knows = *self.knows.get(who).filter(|knows| **knows != now)?;
        let told = OtherSong {
            by: match &self.opened_by {
                Some(OpenedBy {
                    is_person: true, ..
                }) => "The person".into(),
                Some(one) => one.name.clone(),
                None => return None,
            },
            before: shelf.called(knows, self.calls_itself()),
            now: shelf.called(now, self.calls_itself()),
        };
        self.knows.insert(who.clone(), now);
        Some(told)
    }

    /// Takes what somebody did with the song's folder in Finder. If they renamed it, the song gets that name, as when it's opened (see
    /// `follows.rs`): whoever renamed last wins. It's a change by dawai itself, so nobody's next undo takes it for their own. If the
    /// song can't have that name it keeps its own, and the folder stays as it is.
    ///
    /// Says whether there's news for the windows.
    pub(crate) fn follows_finder(&mut self) -> bool {
        let Some(shelf) = &self.shelf else {
            return false;
        };
        let is_going = self.saving_as.upgrade().is_some_and(|one| one.is_going());
        if is_going && !shelf.is_going_over() {
            // It can still be about the song before. If the "Save as" doesn't come about it's taken after that.
            return false;
        }
        let InFinder {
            has_moved,
            name,
            gone_over,
        } = shelf.in_finder();
        if let Some(before) = gone_over {
            self.has_gone_over(before);
        }
        let Some(name) = name.filter(|name| check_name(name).is_ok()) else {
            return has_moved;
        };
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let date = since.map_or(0, |since| since.as_millis() as i64);
        let by = By::new(&self.known.dawai(), date, 1);
        self.tells_who_there_is();
        let steps = vec![Step::set(Id::SONG, "name", name.clone())];
        if self.edit(steps, Ask::agent(by).at(When::Now)).is_ok() {
            self.save_soon();
            if let Some(saver) = &mut self.saver {
                saver.agrees(&name);
            }
        }
        true
    }

    /// The song's own name, with every edit in it.
    pub(super) fn calls_itself(&self) -> &str {
        let records = self.stage.song().records();
        records.name(Id::SONG).unwrap_or_default()
    }

    /// Whether this edit may give the song the name it would, before anything is changed. A rename is an ordinary edit, for people
    /// and agents alike.
    pub(super) fn may_name_it(&self, steps: &[Step], ask: &Ask) -> Result<(), Refused> {
        let name = steps.iter().rev().find_map(|step| match step {
            Step::Set {
                id: Id::SONG,
                field,
                to,
            } if field == "name" => match to {
                // What isn't text the song refuses itself.
                Some(to) => to.text().map(String::from),
                None => Some(String::new()),
            },
            _ => None,
        });
        self.may_be_called(name, ask.person)
            .map_err(|Refusal { wrong, fix }| Refused::Stage { wrong, fix })
    }

    /// The same for an undo, which can bring back a name that another song has got since.
    pub(super) fn may_undo_its_name(&mut self, number: u64, ask: &Ask) -> Result<(), Refused> {
        let name = self.name_without(number);
        let may = self.may_be_called(name, ask.person);
        may.map_err(|Refusal { wrong, .. }| Refused::Stage {
            wrong,
            fix: "This would bring that name back. Give the song the name you want instead".into(),
        })
    }

    /// What the song would be called without this change and its group. Nothing if that doesn't touch its name, or can't be
    /// undone: then the undo itself says why.
    fn name_without(&mut self, number: u64) -> Option<String> {
        let song = self.stage.song();
        // Nothing has ever renamed it, as in most songs.
        song.last_changed(Id::SONG, "name")?;
        let change = song.change(number)?;
        let is_about_it = change.facts.iter().any(|fact| fact.id() == Id::SONG);
        if !is_about_it && change.group.is_none() {
            return None;
        }
        let name = |song: &mut Song| song.records().name(Id::SONG).map(String::from);
        let without = |song: &mut Song| song.without(number, name);
        self.stage.make_steps(without).ok().flatten()
    }

    /// What's wrong with this name for the song, in words for whoever asked. Nothing if it has it already.
    fn may_be_called(&self, name: Option<String>, is_person: bool) -> Result<(), Refusal> {
        let now = self.calls_itself();
        let Some(name) = name.filter(|name| name != now) else {
            return Ok(());
        };
        // Only within its own folder: another one can have a song of the same name.
        let taken = self.shelf.as_ref().map(Shelf::taken).unwrap_or_default();
        check_new_name(&name, taken.iter().map(String::as_str)).map_err(|no| {
            let here = match no {
                No::Taken(_) => " in this folder",
                _ => "",
            };
            let said = no.for_a_person();
            let Refusal { wrong, fix } = no.for_agents();
            let wrong = match is_person {
                true => said.trim_end_matches('.').into(),
                false => wrong,
            };
            Refusal::new(format!("{wrong}{here}"), fix)
        })
    }
}
