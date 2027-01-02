//! The recordings that only agents' private tries have. Each try keeps its own, with the hold on its file. What plays never gets one of
//! them, nor does a window. An agent gets one only by the try that has it: a file's name comes from what's in it, and nothing tells
//! that of another's try.
use super::OpenSong;
use crate::memory::BYTES_A_FRAME;
use crate::render::Render;
use song::{Id, Kind};
use std::collections::BTreeMap;
use tools::{BroughtIn, Recording, Tries, TriesFull};

/// All tries together can have this part of the memory for recordings. A try stays until it's dropped or dawai closes, also if its agent
/// never comes back, and the person can't see it.
const PART: u64 = 4;

impl OpenSong {
    /// Whether these fit in the tries, beside what's in them. What the song plays too doesn't count: that's the song's.
    pub(crate) fn has_room_for_tries(&self, new: &[BroughtIn]) -> Result<(), TriesFull> {
        let Some(reader) = &self.reader else {
            return Ok(());
        };
        let bytes = |one: &BroughtIn| {
            (
                one.file.clone(),
                one.recording.sound.len() as u64 * BYTES_A_FRAME,
            )
        };
        let is_only_tried = |(file, _): &(String, u64)| !self.recordings.has(file);
        let there = self.private.values().flat_map(Tries::brought);
        let there: BTreeMap<String, u64> = there.map(bytes).filter(is_only_tried).collect();
        let new: BTreeMap<String, u64> = new.iter().map(bytes).filter(is_only_tried).collect();
        let new = new.iter().filter(|(file, _)| !there.contains_key(*file));
        let needs: u64 = new.map(|(_, bytes)| bytes).sum();
        let limit = reader.memory().limit() / PART;
        let room = limit.saturating_sub(there.values().sum());
        match needs <= room {
            true => Ok(()),
            false => Err(TriesFull { needs, room, limit }),
        }
    }

    /// The sound of a recording that's in memory for anything: the song, a try or an undo. So nobody who brings it in again keeps another
    /// copy.
    pub(crate) fn sound_in_memory(&self, file: &str) -> Option<Recording> {
        let songs = || self.recordings.sound(file);
        let spare = || self.reader.as_ref()?.memory().spare(file);
        let tried = self.tried_sound(file).cloned();
        tried.or_else(|| {
            let (rate, sound) = songs().or_else(spare)?;
            Some(Recording { rate, sound })
        })
    }

    pub(crate) fn tried_sound(&self, file: &str) -> Option<&Recording> {
        self.private.values().find_map(|tries| tries.sound(file))
    }

    /// Before this song is closed: what only the tries have has to go before its folder is somebody else's. Whoever gets this lets go of
    /// it. The tries stay, without the edits that needed it.
    pub(super) fn lose_tried_sounds(&mut self) -> Vec<BroughtIn> {
        let all = self.private.values_mut();
        all.flat_map(Tries::lose_their_sounds).collect()
    }

    /// Whether the sound of a sample that isn't in the song is there.
    pub(super) fn has_tried(&self, sample: Id) -> bool {
        let file = self
            .private
            .values()
            .find_map(|tries| tries.file_of(sample));
        let is_there = |file| self.recordings.has(file) || self.tried_sound(file).is_some();
        file.is_some_and(is_there)
    }

    /// For a song with a try in it. A sample that's in the song itself sounds as it does there, so one that's missing there is silent.
    pub(crate) fn adds_tried(&self, render: &mut Render) {
        if self.private.values().all(Tries::is_empty) {
            return;
        }
        let song = self.stage.song().records();
        for (id, sample) in render.song.of(Kind::Sample) {
            let file = sample.get("file").and_then(|file| file.text());
            let file = file.filter(|file| song.get(id).is_none() && !render.recordings.has(file));
            if let Some((file, one)) = file.and_then(|file| Some((file, self.tried_sound(file)?))) {
                render.recordings.add(file, one.rate, one.sound.clone());
            }
        }
    }
}
