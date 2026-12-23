//! One note by itself through one track.
use dawai::{Moves, OpenSong, RATE, What, test_song};
use song::{By, Id, Kind, Part, Step, Value, Who};
use stage::Ask;
use time::Ticks;

const BEAT: i64 = 960;

struct Heard {
    mix: Vec<[f32; 2]>,
    track: Vec<[f32; 2]>,
    /// Pitch and velocity.
    notes: Vec<(u8, u8)>,
    still_sounding: bool,
}

fn open() -> OpenSong {
    OpenSong::new(test_song(1).unwrap(), Moves::Steps)
}

fn track(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    tracks.find(|id| records.name(*id) == Some(name)).unwrap()
}

/// The node of this kind on the bass, in its box or not.
fn node(open: &OpenSong, is: &str) -> Id {
    let records = open.stage().song().records();
    let bass = track(open, "Bass");
    let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
    let found = nodes.find(|id| {
        records.value(*id, "is") == Some(is.into()) && records.track_of(*id) == Some(bass)
    });
    found.unwrap()
}

fn edit(open: &mut OpenSong, steps: Vec<Step>) {
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
}

/// A half note through the bass.
fn hears(open: &OpenSong, pitch: i64, velocity: i64) -> Heard {
    let render = open.to_hear(What::Note {
        track: track(open, "Bass"),
        pitch,
        velocity,
        long: Ticks(2 * BEAT),
    });
    let mut rendering = render.begin().unwrap();
    let (mut mix, mut track) = (vec![], vec![]);
    while let Some([a, b]) = rendering.next() {
        mix.extend_from_slice(a);
        track.extend_from_slice(b);
    }
    let notes = rendering.notes()[0].iter();
    Heard {
        notes: notes.map(|note| (note.key, note.velocity)).collect(),
        still_sounding: rendering.still_sounding(),
        mix,
        track,
    }
}

fn ends(open: &OpenSong) -> usize {
    let time = open.stage().time_map();
    let end = time.seconds(Ticks(2 * BEAT));
    end.nearest_sample(RATE.into()) as usize
}

#[test]
fn it_sounds_from_its_first_moment_until_it_has_rung_out() {
    let mut open = open();
    let heard = hears(&open, 36, 100);
    assert_eq!(heard.notes, [(36, 100)]);
    assert!(!heard.still_sounding);
    assert_eq!(heard.mix.len(), heard.track.len());
    let loud = |sound: &[[f32; 2]]| sound.iter().any(|x| x[0].abs() > 0.001);
    assert!(loud(&heard.mix[..RATE as usize / 50]));
    let quiet = 2 * RATE as usize;
    let tail = heard.mix.len() - quiet;
    assert!(tail >= ends(&open) - 1 && !loud(&heard.mix[tail..]));

    // With a longer release it goes on for as much longer.
    let release = Step::set(node(&open, "notes"), "set.release", 1_500.0);
    edit(&mut open, vec![release]);
    let longer = hears(&open, 36, 100);
    assert!(longer.mix.len() > heard.mix.len() + RATE as usize / 2);
    assert_eq!(longer.notes, heard.notes);
}

#[test]
fn nothing_else_in_the_song_is_in_it() {
    let mut open = open();
    let before = hears(&open, 36, 100);
    // Something written on both tracks, and the filter closed by automation.
    let clips = open.stage().song().records().of(Kind::Clip);
    let mut steps: Vec<Step> = clips.map(|(id, _)| Step::Remove(id)).skip(1).collect();
    let (curve, point) =
        open.make_steps(|song| (song.new_id(Kind::Curve), song.new_id(Kind::Point)));
    let fields: [(&str, Value); 2] = [
        ("node", node(&open, "filter").into()),
        ("setting", "cutoff".into()),
    ];
    steps.push(Step::make(curve, fields));
    let fields: [(&str, Value); 4] = [
        ("in", curve.into()),
        ("at", Ticks(0).into()),
        ("value", 40.0.into()),
        ("then", "hold".into()),
    ];
    steps.push(Step::make(point, fields));
    // And noise on the other track that sounds all the time, with no note.
    let tune = track(&open, "Tune");
    let mute = open.stage().song().records().own_node(tune, Part::Mute);
    let (noise, cable) =
        open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let fields: [(&str, Value); 4] = [
        ("in", tune.into()),
        ("is", "noise".into()),
        ("name", "Noise".into()),
        ("on", true.into()),
    ];
    steps.push(Step::make(noise, fields));
    let fields: [(&str, Value); 3] = [
        ("from", noise.into()),
        ("to", mute.unwrap().into()),
        ("into", "sound".into()),
    ];
    steps.push(Step::make(cable, fields));
    edit(&mut open, steps);
    let after = hears(&open, 36, 100);
    assert!(after.mix == before.mix && after.track == before.track);

    // But every setting is as it's set, also in an edit that just came.
    let filter = node(&open, "filter");
    edit(&mut open, vec![Step::set(filter, "set.cutoff", 40.0)]);
    assert!(hears(&open, 36, 100).track != before.track);
    assert!(hears(&open, 48, 100).track != hears(&open, 36, 100).track);
}

#[test]
fn listening_changes_nothing_in_the_song() {
    let open = open();
    let before = open.stage().song().records().clone();
    hears(&open, 36, 100);
    assert!(*open.stage().song().records() == before);
}
