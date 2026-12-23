//! Some bars of a song, and some of its tracks, rendered as they are in the middle of the song.
use dawai::{Moves, OpenSong, RATE, Render, Renders, What, test_song};
use song::{By, Id, Kind, Part, Step, Value, Who};
use stage::Ask;
use std::sync::mpsc::channel;
use std::time::Duration;
use time::Ticks;

const BAR: i64 = 4 * 960;

fn open() -> OpenSong {
    OpenSong::new(test_song(1).unwrap(), Moves::Steps)
}

fn track(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    tracks.find(|id| records.name(*id) == Some(name)).unwrap()
}

fn bars(from: i64, to: i64, tracks: &[Id], only_these: bool) -> What {
    What::Bars {
        from: Ticks((from - 1) * BAR),
        to: Ticks(to * BAR),
        tracks: tracks.to_vec(),
        only_these,
    }
}

/// The final mix, and then each track by itself.
fn all(render: Render) -> Vec<Vec<[f32; 2]>> {
    let mut rendering = render.begin().unwrap();
    let mut all: Vec<Vec<[f32; 2]>> = vec![];
    while let Some(pieces) = rendering.next() {
        all.resize(pieces.len(), vec![]);
        for (all, piece) in all.iter_mut().zip(pieces) {
            assert_eq!(piece.len(), pieces[0].len());
            all.extend_from_slice(piece);
        }
    }
    let (done, samples) = rendering.how_far();
    assert_eq!((done, samples), (all[0].len(), all[0].len()));
    assert_eq!(rendering.finish().off, []);
    all
}

fn whole(open: &OpenSong) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let went = open.to_render().run(|piece| sound.extend_from_slice(piece));
    assert_eq!(went.unwrap().samples, sound.len());
    sound
}

fn sample(open: &OpenSong, bar: i64) -> usize {
    let time = open.stage().time_map();
    let at = time.seconds(Ticks((bar - 1) * BAR));
    at.nearest_sample(RATE.into()) as usize
}

fn is_silent(sound: &[[f32; 2]]) -> bool {
    sound.iter().all(|x| *x == [0.0; 2])
}

#[test]
fn bars_from_the_middle_are_cut_out_of_the_whole_song() {
    let mut open = open();
    // Two bars long, so it goes on through the start of what's heard.
    let clip = open.stage().song().records().of(Kind::Clip).last();
    let later = Step::set(clip.unwrap().0, "at", Ticks(2 * BAR));
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(vec![later], Ask::person(by)).unwrap();
    let heard = all(open.to_hear(bars(4, 4, &[], false)));
    let whole = whole(&open);
    let (from, to) = (sample(&open, 4), sample(&open, 5));
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].len(), to - from);
    assert!(!is_silent(&heard[0]));
    // Whatever rings for longer than the run-in would differ by next to nothing.
    let most = (heard[0].as_flattened().iter())
        .zip(whole[from..to].as_flattened())
        .fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(most < 1e-4, "it differs by {most}");
}

#[test]
fn the_first_bars_are_the_start_of_the_song_to_the_sample() {
    let open = open();
    let heard = all(open.to_hear(bars(1, 2, &[], false)));
    assert!(heard[0] == whole(&open)[..sample(&open, 3)]);
}

#[test]
fn an_edit_that_still_waits_is_in_what_is_heard_and_not_in_what_plays() {
    let mut open = open();
    let before = all(open.to_hear(bars(2, 2, &[], false)));
    open.play().unwrap();
    open.go_on(1_000, |_| {}).unwrap();
    let bass = track(&open, "Bass");
    let level = open.stage().song().records().own_node(bass, Part::Level);
    let by = By::new(&Who::new("agent"), 0, 1);
    let quieter = Step::set(level.unwrap(), "set.level", -40.0);
    let asked = open.edit(vec![quieter], Ask::agent(by)).unwrap().unwrap();
    assert!(asked.landed.is_none(), "it waits for the next bar");

    let after = all(open.to_hear(bars(2, 2, &[], false)));
    assert!(after != before);
    // The copy that sounds hasn't got it yet.
    let sounds = open.to_render();
    let mut sound = vec![];
    sounds.run(|piece| sound.extend_from_slice(piece)).unwrap();
    let (from, to) = (sample(&open, 2), sample(&open, 3));
    assert!(before[0] == sound[from..to]);
}

#[test]
fn tracks_are_heard_by_themselves_and_only_those_if_asked() {
    let open = open();
    let tracks: Vec<Id> = {
        let records = open.stage().song().records();
        let all = records.of(Kind::Track).map(|(id, _)| id);
        all.filter(|id| *id != Id::MAIN).collect()
    };
    let bass = track(&open, "Bass");
    let with_all = all(open.to_hear(bars(2, 3, &tracks, false)));
    assert_eq!(with_all.len(), 1 + tracks.len());
    let at = 1 + tracks.iter().position(|id| *id == bass).unwrap();
    let alone = all(open.to_hear(bars(2, 3, &[bass], true)));
    assert!(!is_silent(&alone[1]));
    assert!(alone[1] == with_all[at], "by itself it's as in the mix");
    assert!(alone[0] != with_all[0], "the others are heard");
}

#[test]
fn each_track_says_which_notes_it_plays_there() {
    let open = open();
    let bass = track(&open, "Bass");
    let rendering = open.to_hear(bars(2, 2, &[bass], false)).begin().unwrap();
    let notes = &rendering.notes()[0];
    assert!(!notes.is_empty());
    let bar = BAR..2 * BAR;
    assert!(notes.iter().all(|note| bar.contains(&note.at.0)));
}

/// Noise that's in no Notes box, so no note ever ends it.
#[test]
fn a_song_that_never_goes_quiet_is_stopped_and_says_so() {
    let mut open = open();
    let mut sound = vec![];
    let went = open.to_render().run(|_| {}).unwrap();
    assert!(!went.still_sounding);
    let bass = track(&open, "Bass");
    let mute = open.stage().song().records().own_node(bass, Part::Mute);
    let (noise, cable) =
        open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let node: [(&str, Value); 4] = [
        ("in", bass.into()),
        ("is", "noise".into()),
        ("name", "Wind".into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", noise.into()),
        ("to", mute.unwrap().into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(noise, node), Step::make(cable, ends)];
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
    let went = open.to_render().run(|piece| sound.extend_from_slice(piece));
    let went = went.unwrap();
    assert!(went.still_sounding);
    let clips = open.stage().song().records().of(Kind::Clip);
    let ends = clips.filter_map(|(_, clip)| {
        let time = |field| clip.get(field).and_then(Value::time);
        Some(time("at")?.0 + time("for")?.0)
    });
    let last = open.stage().time_map().seconds(Ticks(ends.max().unwrap()));
    let last = last.nearest_sample(RATE.into()) as usize;
    assert_eq!(went.samples, last + 30 * RATE as usize);
    assert_eq!(sound.last(), Some(&[0.0; 2]));
    assert!(
        sound[sound.len() - 4_800..]
            .iter()
            .any(|x| x[0].abs() > 0.01)
    );
}

#[test]
fn what_makes_no_sense_is_refused() {
    let open = open();
    let bass = track(&open, "Bass");
    let gone = Id::new(Kind::Track, 999_999);
    for what in [
        bars(3, 2, &[bass], false),
        bars(0, 2, &[bass], false),
        bars(1, 2, &[gone], false),
    ] {
        assert!(open.to_hear(what).begin().is_err());
    }
}

#[test]
fn renders_are_done_one_at_a_time_in_order_and_a_fault_stops_none_of_the_others() {
    let renders = Renders::start().unwrap();
    let (tell, told) = channel();
    let (go, wait) = channel::<()>();
    let first = tell.clone();
    renders.ask(move || {
        wait.recv().unwrap();
        first.send(1).unwrap();
    });
    renders.ask(|| panic!("on purpose"));
    let second = tell.clone();
    renders.clone().ask(move || second.send(2).unwrap());
    drop(renders);
    assert!(told.try_recv().is_err(), "the first one isn't done");
    go.send(()).unwrap();
    let next = || told.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!([next(), next()], [1, 2]);
}
