//! What's playing now, played on where nobody hears it. It begins as a player for the speakers does, and unlike some bars of the
//! song it goes by the running clock: what goes round comes round in it, and what's launched stays in step.
use super::{Rendering, ends::Ends, place};
use engine::{Note, Ready, Start};
use song::{Id, Kind, Part, Records};
use stage::PlayingNow;
use time::Ticks;
use translator::{Plays, Recordings, Translator, node_id, shut_all_but};

pub(super) fn begin(
    song: Records,
    recordings: &Recordings,
    rate: u32,
    playing: &PlayingNow,
    tracks: &[Id],
    only: &[Id],
    (part, its_start): (Part, bool),
) -> Result<Rendering, String> {
    let plan = Translator::default().plan(&song, &playing.performed, recordings)?;
    let sample = |at| playing.sample(at, rate);
    let (from, to) = (sample(playing.from), sample(playing.to));
    let ready = Ready::new(plan, rate)?;
    let notes = |track: Id| -> Result<Vec<Note>, String> {
        let (at, _) = place(&song, track, part)?;
        let is_launched = matches!(
            playing.performed.tracks.get(&track),
            Some(Plays::Clip { .. })
        );
        Ok(match is_launched {
            true => ready.notes(at, playing.from, playing.to),
            false => by_the_song(&ready, at, playing),
        })
    };
    let own: Result<Vec<_>, String> = tracks.iter().map(|&track| notes(track)).collect();
    let own = own?;
    let all = song.of(Kind::Track).map(|(id, _)| id);
    let everyone = all.filter_map(|id| Some((id, notes(id).ok()?))).collect();
    let places = tracks
        .iter()
        .map(|&track| Ok(node_id(place(&song, track, part)?.1)));
    let places: Vec<_> = places.collect::<Result<_, String>>()?;
    let shut = shut_all_but(&song, only);
    let start = Start {
        at: playing.begins,
        round: playing.round,
    };
    let course = Some(playing.course_at(rate)).filter(|course| course.is_moved());
    let mut engine = engine::Render::goes_by(ready, start, &places, &shut, course)?;
    if its_start {
        engine.skip(from as usize);
    }
    Ok(Rendering {
        song,
        engine,
        notes: own,
        everyone,
        ends: Ends::at_once((to - from) as usize),
        bars: None,
        done: 0,
        off: vec![],
        rate,
        stems: vec![],
        shown: vec![],
    })
}

/// The notes of a track that goes by the song, each where it's played: some bars can come round more than once.
fn by_the_song(ready: &Ready, track: usize, playing: &PlayingNow) -> Vec<Note> {
    let passes = playing.passes(playing.from, playing.to).into_iter();
    let each = passes.flat_map(|(from, to, more)| {
        let notes = ready.notes(track, from, to).into_iter();
        notes.map(move |note| Note {
            at: Ticks(note.at.0 + more),
            ..note
        })
    });
    each.collect()
}
