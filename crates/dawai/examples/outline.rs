//! What an agent reads of a small song, and of one with 24 tracks and 160 clips. And how long the longest replies take,
//! because the song waits for them.
//!
//! `cargo run --release -p dawai --example outline`
use dawai::{Moves, OpenSong, test_song};
use serde_json::{Map, Value as Json, json};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::Ask;
use std::time::Instant;
use time::Ticks;
use tools::{Call, look};

fn main() -> Result<(), String> {
    let mut small = OpenSong::new(test_song(1)?, Moves::Steps);
    println!("== A small song ==\n{}\n", ask(&mut small, json!({}))?);
    let bass = ask(&mut small, json!({"at": ["bass"]}))?;
    println!("== Its bass in full ==\n{bass}\n");

    let mut large = song_with(24, 160, 6_000)?;
    let outline = ask(&mut large, json!({}))?;
    println!("== 24 tracks, 160 clips ==\n{outline}\n");
    println!("{} characters\n", outline.chars().count());

    let mut long = song_with(30, 200, 6_000)?;
    let track = json!({"at": ["Track 1"]});
    for (what, fields) in [("the outline", json!({})), ("a track in full", track)] {
        let mut times = vec![];
        for _ in 0..50 {
            let start = Instant::now();
            ask(&mut long, fields.clone())?;
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let (middle, longest) = (times[25], times[49]);
        println!("30 tracks and 6,000 notes, {what}: {middle:.2} ms, at most {longest:.2} ms");
    }
    Ok(())
}

fn ask(song: &mut OpenSong, fields: Json) -> Result<String, String> {
    let none = Map::new();
    let mut call = Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().unwrap_or(&none),
        here: &["Juniper".into()],
        dawai: song,
    };
    look(&mut call).map_err(|no| no.to_string())
}

/// Each track has a saw through a filter in a Notes box, and its share of the clips and the notes.
fn song_with(tracks: usize, clips: usize, notes: usize) -> Result<OpenSong, String> {
    let mut song = Song::new(translator::nodes());
    let by = || By::new(&Who::new("p1"), 0, 1);
    let quarters = |x: usize| Value::from(Ticks::from_quarters(x as f64));
    for n in 0..tracks {
        let (track, mut steps) = song.new_track(&format!("Track {}", n + 1), 1, n as f64);
        let made = song.edit(std::mem::take(&mut steps), by());
        made.map_err(|no| no.to_string())?;
        let mute = song.records().own_node(track, Part::Mute);
        let mute = mute.ok_or("a track has a mute")?;
        let mut make = |kind, fields: Vec<(&'static str, Value)>| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields));
            id
        };
        let mut node = |holder: Id, is: &'static str| {
            let fields = vec![
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            make(Kind::Node, fields)
        };
        let voices = node(track, "notes");
        let (saw, filter) = (node(voices, "saw"), node(voices, "filter"));
        for (from, to, into) in [
            (saw, filter, "sound"),
            (filter, voices, "out"),
            (voices, mute, "sound"),
        ] {
            let ends = vec![
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, ends);
        }
        for clip in (n..clips).step_by(tracks) {
            let place = clip / tracks * 16;
            let id = make(
                Kind::Clip,
                vec![
                    ("in", track.into()),
                    ("name", format!("Part {}", clip / tracks + 1).into()),
                    ("at", quarters(place)),
                    ("for", quarters(16)),
                    ("loop", quarters(16)),
                    ("from", quarters(0)),
                ],
            );
            let each = notes / clips;
            for note in 0..each {
                let at = Ticks((note * 16 * 960 / each) as i64);
                make(
                    Kind::Note,
                    vec![
                        ("in", id.into()),
                        ("at", at.into()),
                        ("len", Ticks(240).into()),
                        ("pitch", (36 + note as i64 % 24).into()),
                        ("vel", 96i64.into()),
                    ],
                );
            }
        }
        song.edit(steps, by()).map_err(|no| no.to_string())?;
    }
    let mut song = OpenSong::new(song, Moves::Steps);
    // Something is new, as it often is when an agent looks.
    let named = vec![Step::set(Id::SONG, "name", "A long one")];
    song.edit(named, Ask::person(by()))
        .map_err(|no| no.to_string())?;
    Ok(song)
}
