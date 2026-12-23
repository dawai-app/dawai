//! Small songs for tests, one for each number, until songs can be opened (#326).
use song::random::Dice;
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use time::Ticks;

/// How long it is, in beats. Each clip goes round twice.
const BEATS: f64 = 8.0;

/// Notes that go together, up from the lowest.
const SCALE: [i64; 5] = [0, 3, 5, 7, 10];

/// A bass and a tune, each through a filter, made by the song's own steps. Each number has notes and a tempo of its own,
/// and each can be heard from its first beat on.
pub fn test_song(number: u32) -> Result<Song, String> {
    let mut song = Song::new(translator::nodes());
    let mut dice = Dice::new(number.into());
    let tempo = song.records().of(Kind::Tempo).map(|(id, _)| id).next();
    let tempo = tempo.ok_or("a new song has a tempo")?;
    let name = format!("Test song {number}");
    let steps = vec![
        Step::set(tempo, "bpm", 90.0 + f64::from(number % 100)),
        Step::set(Id::SONG, "name", name),
    ];
    edit(&mut song, steps)?;

    let lowest = 33 + dice.whole(0, 11);
    for (name, up, each, cutoff) in [("Bass", 0, 1.0, 400.0), ("Tune", 24, 0.5, 2_500.0)] {
        let (track, steps) = song.new_track(name, 1, up as f64);
        edit(&mut song, steps)?;
        let mute = song.records().own_node(track, Part::Mute);
        let mute = mute.ok_or("a track has a mute")?;

        let mut steps = vec![];
        let mut make = |kind, fields: Vec<(&'static str, Value)>| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields));
            id
        };
        let mut node = |holder: Id, is: &'static str, more: Option<(&'static str, Value)>| {
            let own = [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            make(Kind::Node, own.into_iter().chain(more).collect())
        };
        let voices = node(track, "notes", None);
        let saw = node(voices, "saw", Some(("set.level", (-14.0).into())));
        let filter = node(voices, "filter", Some(("set.cutoff", cutoff.into())));
        for (from, to, into) in [
            (saw, filter, "sound"),
            (filter, voices, "out"),
            (voices, mute, "sound"),
        ] {
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, ends.into());
        }
        let clip = [
            ("in", track.into()),
            ("name", name.into()),
            ("at", Ticks(0).into()),
            ("for", Ticks::from_quarters(BEATS).into()),
            ("loop", Ticks::from_quarters(BEATS / 2.0).into()),
            ("from", Ticks(0).into()),
        ];
        let clip = make(Kind::Clip, clip.into());
        for i in 0..(BEATS / 2.0 / each) as i64 {
            // The first is always there, so it's never silent.
            if i > 0 && dice.one_in(3) {
                continue;
            }
            let degree = SCALE[dice.whole(0, SCALE.len() as i64 - 1) as usize];
            let note = [
                ("in", clip.into()),
                ("at", Ticks::from_quarters(i as f64 * each).into()),
                ("len", Ticks::from_quarters(each * 0.8).into()),
                ("pitch", (lowest + up + degree).into()),
                ("vel", dice.whole(80, 120).into()),
            ];
            make(Kind::Note, note.into());
        }
        edit(&mut song, steps)?;
    }
    Ok(song)
}

fn edit(song: &mut Song, steps: Vec<Step>) -> Result<(), String> {
    let by = By::new(&Who::new("dawai"), 0, 1);
    let refused = |no| format!("the song for tests couldn't be made: {no}");
    song.edit(steps, by).map(drop).map_err(refused)
}
