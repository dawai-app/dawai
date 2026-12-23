//! How long one change holds up the song's thread while the song plays: a knob, and a tempo.
//! `cargo run --release -p dawai --example edit_speed`
use dawai::{FIRST, Moves, OpenSong, first_song};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::Ask;
use std::time::Instant;
use time::Ticks;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

/// So many tracks of ten nodes, each with a clip of four notes that goes round for 64 bars.
fn large(tracks: usize) -> Result<Song, String> {
    let mut song = Song::new(translator::nodes());
    for order in 0..tracks {
        let (track, steps) = song.new_track(&format!("Track {order}"), 1, order as f64);
        edit(&mut song, steps)?;
        let mute = song.records().own_node(track, Part::Mute);
        let mute = mute.ok_or("a track has a mute")?;
        let mut steps = vec![];
        let mut make = |kind, fields: &[(&'static str, Value)]| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields.to_vec()));
            id
        };
        let mut nodes = vec![];
        let all = ["notes", "saw", "filter", "level", "level", "level", "level"];
        for (i, is) in all.into_iter().enumerate() {
            let holder = if i == 1 || i == 2 { nodes[0] } else { track };
            let fields = [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            nodes.push(make(Kind::Node, &fields));
        }
        let mut cable = |from: Id, to: Id, into: &'static str| {
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, &ends)
        };
        cable(nodes[1], nodes[2], "sound");
        cable(nodes[2], nodes[0], "out");
        let mut last = nodes[0];
        for next in nodes[3..].iter().copied().chain([mute]) {
            cable(last, next, "sound");
            last = next;
        }
        let beats = Ticks::from_quarters;
        let clip = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("at", beats(0.0).into()),
            ("for", beats(256.0).into()),
            ("loop", beats(4.0).into()),
            ("from", beats(0.0).into()),
        ];
        let clip = make(Kind::Clip, &clip);
        for i in 0..4 {
            let note = [
                ("in", clip.into()),
                ("at", beats(f64::from(i)).into()),
                ("len", beats(0.5).into()),
                ("pitch", (40 + i64::from(i)).into()),
                ("vel", 90i64.into()),
            ];
            make(Kind::Note, &note);
        }
        edit(&mut song, steps)?;
    }
    Ok(song)
}

fn edit(song: &mut Song, steps: Vec<Step>) -> Result<(), String> {
    let went = song.edit(steps, by());
    went.map(drop).map_err(|no| no.to_string())
}

/// Plays it and changes this field again and again. In milliseconds: the middle one and the worst.
fn takes(song: &Song, id: Id, field: &'static str, values: [f64; 2]) -> Result<[f64; 2], String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    open.play()?;
    let mut took = vec![];
    for i in 0..40 {
        // A tenth of a second, so the one before is there.
        open.go_on(4_800, |_| {})?;
        let step = Step::set(id, field, values[i % 2]);
        let began = Instant::now();
        let went = open.edit(vec![step], Ask::person(by()));
        took.push(began.elapsed().as_secs_f64() * 1_000.0);
        went.map_err(|no| no.to_string())?;
    }
    if let Some(why) = open.how_are_you().refused {
        return Err(why);
    }
    took.sort_by(f64::total_cmp);
    Ok([took[took.len() / 2], took[took.len() - 1]])
}

fn main() -> Result<(), String> {
    let mut first = Song::new(translator::nodes());
    first_song(&mut first, FIRST)?;
    for (what, song) in [("First song", first), ("200 tracks", large(200)?)] {
        let records = song.records();
        let is = |is: &str| {
            let mut all = records.of(Kind::Node);
            let found = all.find(|(_, node)| node.get("is") == Some(&is.into()));
            found.map(|(id, _)| id).ok_or("it has one")
        };
        let knob = takes(&song, is("filter")?, "set.cutoff", [500.0, 900.0])?;
        let tempo = records.of(Kind::Tempo).next().ok_or("it has a tempo")?.0;
        let tempo = takes(&song, tempo, "bpm", [120.0, 121.0])?;
        for (changed, [middle, worst]) in [("a knob", knob), ("the tempo", tempo)] {
            println!("{what}, {changed}: {middle:.2} ms in the middle, {worst:.2} at worst");
        }
    }
    Ok(())
}
