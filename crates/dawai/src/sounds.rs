//! The sounds that come with dawai and are made of several nodes: one file each in `sounds` at the top of the repository.
//! crates/dawai/build.rs finds them, so a new one is only a file. "A saved sound" in plan/song-format.md says what's in one.
use song::saving::Sound;
use std::sync::{Arc, LazyLock};

/// What each file is called, and its text. By those names.
pub const SOUND_FILES: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/sounds.rs"));

static ALL: LazyLock<Arc<[Sound]>> = LazyLock::new(|| {
    let nodes = translator::nodes();
    let read = SOUND_FILES.iter().map(|(id, text)| {
        // Every test that opens a song fails if one can't be read, so none like that ever gets into dawai.
        Sound::read(id, text, &nodes).unwrap_or_else(|why| panic!("sounds/{id}.jsonl, {why}"))
    });
    read.collect()
});

/// All of them, in the same order.
pub fn ready_sounds() -> &'static Arc<[Sound]> {
    &ALL
}
