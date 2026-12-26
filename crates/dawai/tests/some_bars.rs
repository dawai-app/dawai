//! Some bars of a song, and some of its tracks, rendered as they are in the middle of the song.
use dawai::{Moves, OpenSong, RATE, Render, Renders, What, test_song};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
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
        launched: vec![],
        given: None,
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
    // And its notes ring on for longer than they last, so what came before is heard too.
    let records = open.stage().song().records();
    let is_box = |id: &Id| records.value(*id, "is") == Some("notes".into());
    let boxes = records.of(Kind::Node).map(|(id, _)| id).filter(is_box);
    let ring = boxes.map(|id| Step::set(id, "set.release", 1_000.0));
    let steps: Vec<Step> = ring.chain([later]).collect();
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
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
    let tracks = ["Bass", "Tune"].map(|name| track(&open, name));
    let rendering = open.to_hear(bars(2, 2, &tracks, false)).begin().unwrap();
    let records = open.stage().song().records();
    // Both clips go round every bar, so in the second bar they play what's written for the first.
    let written = tracks.map(|track| {
        let clips = records.naming_of(track, Kind::Clip);
        let notes = clips.flat_map(|clip| records.naming_of(clip, Kind::Note));
        let note = |id| {
            let note = records.get(id)?;
            let at = Ticks(BAR + note.get("at")?.time()?.0);
            Some((at, note.get("pitch")?.whole()? as u8))
        };
        let mut all: Vec<(Ticks, u8)> = notes.filter_map(note).collect();
        all.sort();
        all
    });
    assert!(written[0] != written[1] && !written[0].is_empty());
    for (notes, written) in rendering.notes().iter().zip(written) {
        let mut notes: Vec<_> = notes.iter().map(|note| (note.at, note.key)).collect();
        notes.sort();
        assert_eq!(notes, written);
    }
}

/// Noise that's in no Notes box, so no note ever ends it. There's no clip either, which makes this quick.
#[test]
fn a_song_that_never_goes_quiet_is_stopped_and_says_so() {
    let mut open = OpenSong::new(Song::new(translator::nodes()), Moves::Steps);
    let went = open.to_render().run(|_| {}).unwrap();
    assert_eq!(went.samples, 2 * RATE as usize);
    assert!(!went.still_sounding);
    let mute = open.stage().song().records().own_node(Id::MAIN, Part::Mute);
    let (noise, cable) =
        open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let node: [(&str, Value); 4] = [
        ("in", Id::MAIN.into()),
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
    let mut sound = vec![];
    let went = open.to_render().run(|piece| sound.extend_from_slice(piece));
    let went = went.unwrap();
    assert!(went.still_sounding);
    assert_eq!(went.samples, 30 * RATE as usize);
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
        bars(1, 2, &[], true),
    ] {
        assert!(open.to_hear(what).begin().is_err());
    }
}

#[test]
fn renders_are_done_one_at_a_time_in_order_and_a_fault_stops_none_of_the_others() {
    let renders = Renders::start("renders").unwrap();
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

/// A row or clips of the grid, once round.
fn round(tracks: &[Id], launched: &[Id], long: i64) -> What {
    What::Bars {
        from: Ticks(0),
        to: Ticks(long),
        tracks: tracks.to_vec(),
        only_these: false,
        launched: launched.to_vec(),
        given: None,
    }
}

/// A new clip on this track with one note at its start, in the grid or on the timeline from bar 1.
fn clip(open: &mut OpenSong, track: Id, row: Option<Id>, lasts: i64, long: i64) -> Id {
    let (clip, note) = open.make_steps(|song| (song.new_id(Kind::Clip), song.new_id(Kind::Note)));
    let mut fields = vec![
        ("in", Value::from(track)),
        ("name", clip.to_string().as_str().into()),
        ("loop", Ticks(lasts).into()),
        ("from", Ticks(0).into()),
    ];
    match row {
        Some(row) => fields.push(("row", row.into())),
        None => fields.extend([("at", Ticks(0).into()), ("for", Ticks(long).into())]),
    }
    let note_is = [
        ("in", clip.into()),
        ("at", Ticks(0).into()),
        ("pitch", 36i64.into()),
        ("len", Ticks(480).into()),
        ("vel", 96i64.into()),
    ];
    let steps = vec![Step::make(clip, fields), Step::make(note, note_is)];
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
    clip
}

#[test]
fn clips_of_the_grid_sound_as_the_same_clips_on_the_timeline_do() {
    let mut open = open();
    let (bass, tune) = (track(&open, "Bass"), track(&open, "Tune"));
    // Nothing of the song's own clips is left on the timeline.
    let records = open.stage().song().records();
    let old: Vec<Step> = (records.of(Kind::Clip))
        .map(|(id, _)| Step::set(id, "at", Ticks(100 * BAR)))
        .collect();
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(old, Ask::person(by)).unwrap();
    let row = open.make_steps(|song| song.new_id(Kind::Row));
    let by = By::new(&Who::new("p1"), 0, 2);
    let named = [("name", Value::from("Loops")), ("order", 9.0.into())];
    open.edit(vec![Step::make(row, named)], Ask::person(by))
        .unwrap();
    let grid = [
        clip(&mut open, bass, Some(row), 4 * BAR, 0),
        clip(&mut open, tune, Some(row), 3 * 960, 0),
    ];
    let launched = all(open.to_hear(round(&[bass, tune], &grid, 4 * BAR)));
    // Those of the timeline aren't in it yet. Now they are, and the same is heard.
    clip(&mut open, bass, None, 4 * BAR, 4 * BAR);
    clip(&mut open, tune, None, 3 * 960, 4 * BAR);
    let timeline = all(open.to_hear(bars(1, 4, &[bass, tune], false)));
    assert!(!is_silent(&launched[1]) && !is_silent(&launched[2]));
    assert!(launched == timeline);
    // A track with a clip on the timeline and none that's launched isn't heard.
    let only_bass = all(open.to_hear(round(&[tune], &grid[..1], 4 * BAR)));
    assert!(is_silent(&only_bass[1]));

    // What can't be right is refused by the render itself.
    let other = open.make_steps(|song| song.new_id(Kind::Row));
    let named = [("name", Value::from("More")), ("order", 10.0.into())];
    let by = By::new(&Who::new("p1"), 0, 3);
    open.edit(vec![Step::make(other, named)], Ask::person(by))
        .unwrap();
    let two = clip(&mut open, bass, Some(other), BAR, 0);
    let records = open.stage().song().records();
    let mut clips = records.of(Kind::Clip);
    let timeline = clips.find(|(_, clip)| clip.get("at").is_some()).unwrap().0;
    let mut later = round(&[], &grid, 4 * BAR);
    if let What::Bars { from, .. } = &mut later {
        *from = Ticks(BAR);
    }
    for (what, says) in [
        (later, "from the start"),
        (round(&[], &[grid[0], two], 4 * BAR), "one clip at a time"),
        (round(&[], &[timeline], 4 * BAR), "isn't a clip in the grid"),
    ] {
        let Err(why) = open.to_hear(what).begin() else {
            panic!("it's refused");
        };
        assert!(why.contains(says), "{why}");
    }
}
