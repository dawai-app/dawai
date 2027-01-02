//! Clips launched from the grid, on a clock that only moves when it's told to. What's launched has to sound exactly like the same
//! clip written on the timeline from there on, so that's what each of these compares with.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::{By, ClipAt, Id, Kind, NewClip, NewNote, Part, RowAt, Song, Step, Value, Who};
use stage::{Act, Ask, Long, Loops, When};
use time::{BarBeat, Ticks};

/// How long each clip goes round for: not a whole number of bars, in 4/4 or in 7/8.
const ROUND: [Ticks; 2] = [Ticks(3 * 960), Ticks(5 * 480)];

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

fn track(song: &Song, name: &str) -> Id {
    let mut tracks = song.records().of(Kind::Track).map(|(id, _)| id);
    let is_it = |id: &Id| song.records().name(*id) == Some(name);
    tracks.find(is_it).unwrap()
}

fn edit(song: &mut Song, steps: Vec<Step>) {
    song.edit(steps, person().by).unwrap();
}

/// The song for tests with so many eighths in a bar.
fn a_song(eighths: i64) -> Song {
    let mut song = test_song(1).unwrap();
    let signature = song.records().of(Kind::Signature).next().unwrap().0;
    let bars = [("top", eighths), ("bottom", 8)];
    let steps = bars.map(|(field, to)| Step::set(signature, field, to));
    edit(&mut song, steps.into());
    song
}

/// Where a bar begins.
fn bar(song: &Song, bar: i64) -> Ticks {
    let map = stage::time_map(song.records());
    map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).unwrap()
}

fn sample(song: &Song, at: Ticks) -> usize {
    let map = stage::time_map(song.records());
    map.seconds(at).nearest_sample(RATE.into()) as usize
}

/// The clip for one of the two tracks. A note is held across the end of the bar, and one begins right with the clip.
fn a_clip(which: usize, to: ClipAt, from: Ticks) -> NewClip {
    let note = |at, len, pitch| NewNote {
        at: Ticks(at),
        pitch: pitch + 24 * which as i64,
        len: Ticks(len),
        vel: 100,
    };
    NewClip {
        name: "Idea".into(),
        repeats: ROUND[which],
        from,
        notes: vec![note(0, 300, 40), note(600, 1_100, 43), note(1_920, 200, 47)],
        curves: vec![],
        signature: None,
        to,
    }
}

fn put(song: &mut Song, clip: NewClip) -> Id {
    let mut draft = song.draft();
    let put = draft.put_clip(clip).unwrap();
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(song, steps);
    put.clip
}

/// The same song with a clip for each track in one row.
fn with_a_row(song: &Song) -> (Song, [Id; 2]) {
    let mut song = song.clone();
    let mut row = RowAt::New("Row 1".into());
    let clips = [0, 1].map(|which| {
        let track = track(&song, ["Bass", "Tune"][which]);
        let clip = put(
            &mut song,
            a_clip(
                which,
                ClipAt::Grid {
                    track,
                    row: row.clone(),
                },
                Ticks(0),
            ),
        );
        let made = song.records().value(clip, "row").unwrap().id().unwrap();
        row = RowAt::In(made);
        clip
    });
    (song, clips)
}

/// The same song as if what's launched had been written down: this track's own clip up to `at`, and then the other, begun so far
/// into its loop.
fn written(song: &Song, which: usize, at: Ticks, into: Ticks) -> Song {
    let mut song = song.clone();
    let track = track(&song, ["Bass", "Tune"][which]);
    let own = song.records().naming_of(track, Kind::Clip).next().unwrap();
    let steps = match at {
        Ticks(0) => vec![Step::Remove(own)],
        at => vec![Step::set(own, "for", Value::Time(at))],
    };
    edit(&mut song, steps);
    let long = Some(Ticks(200 * 960));
    put(
        &mut song,
        a_clip(which, ClipAt::Song { track, at, long }, into),
    );
    song
}

fn open(song: &Song) -> OpenSong {
    OpenSong::new(song.clone(), Moves::Steps)
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

fn launch(clips: &[Id]) -> Vec<Act> {
    let clips = clips.iter().copied();
    clips.map(|clip| Act::Launch { clip }).collect()
}

/// The first sample that differs, so that a failure says where.
#[track_caller]
fn same(a: &[[f32; 2]], b: &[[f32; 2]], what: &str) {
    assert_eq!(a.len(), b.len());
    let differs = a.iter().zip(b).position(|(a, b)| a != b);
    assert_eq!(differs, None, "{what}");
}

/// So much later than it's asked for a jump or a Play after a pause is heard: a block, the 6 ms that a plan is taken before its
/// moment, and what the limiter delays.
const AHEAD: usize = 32 + 288 + 144;

/// How far apart they are at most.
fn apart(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    let each = a.as_flattened().iter().zip(b.as_flattened());
    each.fold(0.0, |most, (a, b)| (a - b).abs().max(most))
}

/// Round and round with every note, and on past the end of the song, which is eight beats long.
#[test]
fn a_clip_and_a_row_start_on_the_exact_sample() {
    start_exactly(&[8], &[2]);
}

#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn a_clip_and_a_row_start_on_the_exact_sample_in_full() {
    start_exactly(&[8, 7], &[1, 2]);
}

/// In songs with so many eighths in a bar, with so many clips started at once.
fn start_exactly(eighths: &[i64], at_once: &[usize]) {
    for &eighths in eighths {
        let song = a_song(eighths);
        let (grid, clips) = with_a_row(&song);
        let at = bar(&song, 2);
        let bass = written(&song, 0, at, Ticks(0));
        let both = written(&bass, 1, at, Ticks(0));
        for &many in at_once {
            let (clips, written) = (&clips[..many], [&bass, &both][many - 1]);
            let [mut open, mut twin] = [&grid, written].map(open);
            for each in [&mut open, &mut twin] {
                each.play().unwrap();
                played(each, 1_000);
            }
            open.cue("launch", launch(clips), agent()).unwrap();
            let long = 10 * RATE as usize;
            let what = format!("{} of them, {eighths}/8", clips.len());
            same(&played(&mut open, long), &played(&mut twin, long), &what);
            assert_eq!(open.how_are_you().late, Default::default());
            assert!(open.sounding().clips.contains(&clips[0]));
            // It isn't part of the song.
            let render = |open: &OpenSong| {
                let mut sound = vec![];
                let render = open.to_render();
                render.run(|piece| sound.extend_from_slice(piece)).unwrap();
                sound
            };
            assert!(render(&open) == render(&self::open(&grid)));
        }
    }
}

#[test]
fn it_stays_in_step_through_pauses_and_a_jump() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let at = bar(&song, 2);
    let mut open = open(&grid);
    open.play().unwrap();
    played(&mut open, 1_000);
    open.cue("launch", launch(&clips[..1]), agent()).unwrap();
    // The first of these pauses is while the launch has landed but nobody has heard it yet.
    let to_bar = sample(&song, at);
    let mut samples = vec![to_bar - 1_000 - 100];
    samples.extend([20_000, 1_234, 40_001, 777]);
    let twin = written(&song, 0, at, Ticks(0));
    for samples in samples {
        played(&mut open, samples);
        open.pause().unwrap();
        let from = open.sounding().at;
        played(&mut open, 4 * RATE as usize); // what still rings
        open.play().unwrap();
        played(&mut open, AHEAD);
        let mut twin = self::open(&twin);
        twin.jump(from).unwrap();
        twin.play().unwrap();
        let [heard, should] = [&mut open, &mut twin].map(|each| played(each, 5_000));
        // The very last of what rang is still there.
        let much = apart(&heard, &should);
        assert!(much < 0.001, "from {from:?}: {much}");
    }
    // The song goes elsewhere, and the clip goes on from where it was in its loop.
    let running = open.stage().now().running;
    let into = Ticks((running.0 - at.0).rem_euclid(ROUND[0].0));
    let to = Ticks(960);
    open.jump(to).unwrap();
    played(&mut open, AHEAD);
    let mut twin = self::open(&written(&song, 0, to, into));
    twin.jump(to).unwrap();
    twin.play().unwrap();
    let [heard, should] = [&mut open, &mut twin].map(|each| played(each, 50_000));
    // What sounded before rings on over it for a while.
    let much = |by: usize| {
        apart(
            &heard[20_000 + by..50_000 - 1 + by],
            &should[20_000..49_999],
        )
    };
    assert!(much(0) < much(1) / 10.0, "{} {}", much(0), much(1));
}

/// Clips of three beats, and of two and a half, while a bar goes round: every note is heard when it is without that. The sound
/// itself isn't the same, because a note's luck goes by where in the song it is.
#[test]
fn what_is_launched_plays_on_evenly_while_the_song_goes_round() {
    let mut song = a_song(8);
    // So that the bars are a whole number of samples.
    let tempo = song.records().of(Kind::Tempo).next().unwrap().0;
    edit(&mut song, vec![Step::set(tempo, "bpm", 120.0)]);
    let (grid, clips) = with_a_row(&song);
    let round = (Ticks(0), bar(&song, 2));
    let back = sample(&song, round.1);
    for (clip, other) in clips.into_iter().zip(["Tune", "Bass"]) {
        let silence = Act::Silence {
            track: track(&grid, other),
        };
        // Whether it sounds, for every hundredth of a second.
        let play = |round| {
            let mut open = open(&grid);
            open.play().unwrap();
            let acts = vec![silence.clone(), Act::Launch { clip }];
            open.cue("launch", acts, agent()).unwrap();
            played(&mut open, 5_000);
            if let Some((from, to)) = round {
                let loops = Act::Loop(Loops::These { from, to });
                open.cue("loop", vec![loops], agent().at(When::Now))
                    .unwrap();
            }
            let heard = played(&mut open, 4 * back);
            let sounds = |part: &[[f32; 2]]| part.iter().any(|x| x[0].abs() > 0.01);
            heard.chunks(480).map(sounds).collect::<Vec<_>>()
        };
        let (round, evenly) = (play(Some(round)), play(None));
        let on = evenly.iter().filter(|on| **on).count();
        assert!((evenly.len() / 4..evenly.len() * 3 / 4).contains(&on));
        // Where a note begins or ends, luck can put it in the hundredth beside it.
        let differ = round.iter().zip(&evenly).filter(|(a, b)| a != b).count();
        assert!(differ < evenly.len() / 50, "{differ} of {}", evenly.len());
    }
}

/// The edit comes so shortly before that both are on their way to the player at once.
#[test]
fn an_edit_just_before_a_launch_comes_on_its_own_moment() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let at = bar(&song, 2);
    let [mut open, mut twin] = [&grid, &written(&song, 0, at, Ticks(0))].map(open);
    let tune = track(&song, "Tune");
    let level = song.records().own_node(tune, Part::Level).unwrap();
    for each in [&mut open, &mut twin] {
        each.play().unwrap();
        played(each, 1_000);
    }
    open.cue("launch", launch(&clips[..1]), agent()).unwrap();
    let much = sample(&song, at) - 1_000 - 900;
    let [mut heard, mut should] = [&mut open, &mut twin].map(|each| {
        let mut sound = played(each, much);
        let quieter = Step::set(level, "set.level", -20.0);
        each.edit(vec![quieter], person()).unwrap();
        sound.extend(played(each, 20_000));
        sound
    });
    // They're one plan, so the level is there just before the bar, and the last of its way there is rounded. That's far below
    // anything that can be heard. A sample early or late would be a thousand times as much and more.
    let much = apart(&heard, &should);
    assert!(much < 1e-6, "an edit and then a launch: {much}");
    // And a second one after it, while the clip plays.
    for (each, sound) in [(&mut open, &mut heard), (&mut twin, &mut should)] {
        let louder = Step::set(level, "set.level", -3.0);
        each.edit(vec![louder], person()).unwrap();
        *sound = played(each, 20_000);
    }
    same(&heard, &should, "an edit after it");
}

#[test]
fn what_is_stopped_or_given_back_leaves_no_note_behind() {
    let mut song = a_song(8);
    // Or it would stop by itself.
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(400.0));
    edit(&mut song, vec![end]);
    let (grid, clips) = with_a_row(&song);
    let [mut open, mut alone] = [&grid, &grid].map(open);
    for each in [&mut open, &mut alone] {
        each.play().unwrap();
        played(each, 1_000);
    }
    let bar = bar(&song, 2);
    let to_bar = sample(&song, bar) - 1_000;
    let second = RATE as usize;
    open.cue("launch", launch(&clips), agent()).unwrap();
    played(&mut open, to_bar + 9_000);
    let tracks = ["Bass", "Tune"].map(|name| track(&song, name));
    let silence = tracks.map(|track| Act::Silence { track });
    open.cue("stop", silence.into(), agent().at(When::Beat))
        .unwrap();
    let rings = played(&mut open, 3 * second);
    assert!(open.sounding().is_playing && open.sounding().clips.is_empty());
    let end = &rings[2 * second..];
    assert!(
        apart(end, &vec![[0.0; 2]; end.len()]) < 0.001,
        "a note hangs"
    );

    // Far enough before the end of the song for what it still has to be heard.
    open.jump(Ticks(0)).unwrap();
    alone.jump(Ticks(0)).unwrap();
    for each in [&mut open, &mut alone] {
        played(each, 1_000);
    }
    let back = vec![Act::Back { track: None }];
    open.cue("back", back, agent().at(When::Beat)).unwrap();
    let [heard, should] = [&mut open, &mut alone].map(|each| played(each, 4 * second));
    let end = 3 * second..;
    assert!(apart(&should[end.clone()], &vec![[0.0; 2]; second]) > 0.01);
    assert!(apart(&heard[end.clone()], &should[end]) < 0.001);
}

/// What the track would have played instead isn't heard, not even its first note.
#[test]
fn a_launch_that_waits_for_play_is_there_from_the_first_sample() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let mut open = open(&grid);
    let asked = open.cue("launch", launch(&clips[..1]), agent()).unwrap();
    assert!(asked.landed.is_none());
    assert_eq!(played(&mut open, 5_000), [[0.0; 2]; 5_000]);
    open.play().unwrap();
    assert!(open.has_everything_landed());
    let mut twin = self::open(&written(&song, 0, Ticks(0), Ticks(0)));
    twin.play().unwrap();
    let long = 3 * RATE as usize;
    same(&played(&mut open, long), &played(&mut twin, long), "Play");
}

/// A ramp has to sound exactly like the same line drawn in the song.
#[test]
fn a_ramp_sounds_like_the_same_line_written_down() {
    let mut song = a_song(8);
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(4_000.0));
    edit(&mut song, vec![end]);
    let bass = track(&song, "Bass");
    let level = song.records().own_node(bass, Part::Level).unwrap();
    let was = song.records().value(level, "set.level").unwrap();
    let quiet = -30.0;
    let mut line = song.clone();
    let curve = line.new_id(Kind::Curve);
    let fields = [("node", level.into()), ("setting", "level".into())];
    edit(&mut line, vec![Step::make(curve, fields)]);
    for (at, value, then) in [(2, was, "line"), (4, quiet.into(), "hold")] {
        let point = line.new_id(Kind::Point);
        let fields = [
            ("in", curve.into()),
            ("at", Value::Time(bar(&song, at))),
            ("value", value),
            ("then", then.into()),
        ];
        edit(&mut line, vec![Step::make(point, fields)]);
    }
    let [mut open, mut twin] = [&song, &line].map(open);
    open.play().unwrap();
    twin.play().unwrap();
    // On the bar's line itself it would begin at once.
    for each in [&mut open, &mut twin] {
        played(each, 1_000);
    }
    let ramp = Act::Ramp {
        node: level,
        setting: "level".into(),
        to: quiet,
        over: Long::Bars(2),
    };
    open.cue("ramp", vec![ramp], agent()).unwrap();
    let much = sample(&song, bar(&song, 5));
    let [heard, should] = [&mut open, &mut twin].map(|each| played(each, much));
    let differ = |(a, b): (&[f32; 2], &[f32; 2])| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    let most = heard.iter().zip(&should).map(differ).fold(0.0, f32::max);
    assert!(most < 0.001, "{most}");
    assert!(!open.stage().settings()[0].is_moving);
}

/// Two bars go round, and the ramp takes three, so it's over in the middle of them.
#[test]
fn a_ramp_is_heard_to_its_end_while_some_bars_go_round() {
    let song = a_song(8);
    let bass = track(&song, "Bass");
    let level = song.records().own_node(bass, Part::Level).unwrap();
    let mut quiet = song.clone();
    edit(&mut quiet, vec![Step::set(level, "set.level", -40.0)]);
    let [mut open, mut twin] = [&song, &quiet].map(open);
    let (from, to) = (Ticks(0), bar(&song, 3));
    for each in [&mut open, &mut twin] {
        each.play().unwrap();
        each.cue("loop", vec![Act::Loop(Loops::These { from, to })], agent())
            .unwrap();
        // On the bar's line itself it would begin at once.
        played(each, 1_000);
    }
    let ramp = Act::Ramp {
        node: level,
        setting: "level".into(),
        to: -40.0,
        over: Long::Bars(3),
    };
    open.cue("ramp", vec![ramp], agent()).unwrap();
    let long = sample(&song, bar(&song, 2));
    let [heard, should] = [&mut open, &mut twin].map(|each| played(each, 6 * long - 1_000));
    // The most they differ within a bar, counted from the first.
    let most = |which: usize| {
        let of = which * long - 1_000..(which + 1) * long - 1_000;
        let both = heard[of.clone()].iter().zip(&should[of]);
        both.map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max)
    };
    assert!(most(1) > 0.02, "{}", most(1));
    assert!(most(2) > most(3), "{} {}", most(2), most(3));
    assert!(most(5) < 0.001, "{}", most(5));
}

/// The bass at -30 dB from bar 2 on, or all along. Bar 2 goes round, and both sound the same by then. With a clip in the grid.
fn quiet_from_bar_two() -> ([Song; 2], Id, Id) {
    let (song, clips) = with_a_row(&a_song(8));
    let level = song.records().own_node(track(&song, "Bass"), Part::Level);
    let level = level.unwrap();
    let [mut steps, mut still] = [&song, &song].map(Song::clone);
    edit(&mut still, vec![Step::set(level, "set.level", QUIET)]);
    let curve = steps.new_id(Kind::Curve);
    let fields = [("node", level.into()), ("setting", "level".into())];
    let mut all = vec![Step::make(curve, fields)];
    for (at, value) in [(1, 0.0), (2, QUIET)] {
        let point = steps.new_id(Kind::Point);
        let fields = [
            ("in", curve.into()),
            ("at", Value::Time(bar(&song, at))),
            ("value", value.into()),
            ("then", "hold".into()),
        ];
        all.push(Step::make(point, fields));
    }
    edit(&mut steps, all);
    ([steps, still], level, clips[0])
}

const QUIET: f64 = -30.0;

/// A ramp to where the level is already has to change nothing at all. `with` happens to both at the ramp's moment, and that's
/// `when`, once this many samples have been played. So does a new tempo, if there's one. A start anywhere else would be heard: the curve is at 0 dB before bar 2.
fn a_ramp_to_where_it_is_is_silent(
    with: &[Act],
    bpm: Option<f64>,
    when: When,
    played_first: usize,
) {
    let (songs, level, _) = quiet_from_bar_two();
    let tempo = songs[0].records().of(Kind::Tempo).next().unwrap().0;
    let (from, to) = (bar(&songs[0], 2), bar(&songs[0], 3));
    let long = sample(&songs[0], from);
    let mut both = songs.each_ref().map(open);
    let ramp = Act::Ramp {
        node: level,
        setting: "level".into(),
        to: QUIET,
        over: Long::Bars(1),
    };
    let heard = both.each_mut().map(|each| {
        each.play().unwrap();
        played(each, 1_000);
        each.cue("loop", vec![Act::Loop(Loops::These { from, to })], agent())
            .unwrap();
        // Well into bar 2, and what bar 1 left has died away.
        played(each, played_first - 1_000);
        if let Some(bpm) = bpm {
            let step = vec![Step::set(tempo, "bpm", bpm)];
            each.edit(step, agent().at(when)).unwrap();
        }
        let mut acts = with.to_vec();
        if each
            .stage()
            .song()
            .records()
            .of(Kind::Curve)
            .next()
            .is_some()
        {
            acts.push(ramp.clone());
        }
        if !acts.is_empty() {
            each.cue("both", acts, agent().at(when)).unwrap();
        }
        // Half a bar to the next line, and a bit.
        played(each, long * 3 / 4)
    });
    let differ = heard[0].iter().zip(&heard[1]);
    let most = differ
        .map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()))
        .fold(0.0, f32::max);
    assert!(
        most < 0.002,
        "{with:?} {bpm:?} {when:?} {played_first}: {most}"
    );
}

#[test]
fn a_ramp_never_jumps_where_the_song_does() {
    let (songs, _, clip) = quiet_from_bar_two();
    let long = sample(&songs[0], bar(&songs[0], 2));
    // On the bar, as it comes round. By itself, and with whatever else can take the song elsewhere.
    let into = 2 * long + long / 2;
    let away = Act::Play {
        from: Some(Ticks(0)),
    };
    a_ramp_to_where_it_is_is_silent(&[], None, When::Bar, into);
    a_ramp_to_where_it_is_is_silent(&[away], None, When::Bar, into);
    a_ramp_to_where_it_is_is_silent(&[Act::Launch { clip }], None, When::Bar, into);
    a_ramp_to_where_it_is_is_silent(&[], Some(90.0), When::Bar, into);
    // Around the very tick that it comes round on. A tick is about 33 samples here, and the stage is this far ahead.
    let ahead = 32 + 288 + 144;
    for off in [-99, -66, -33, -16, 0, 16, 33, 66] {
        let at = (3 * long - ahead).strict_add_signed(off);
        a_ramp_to_where_it_is_is_silent(&[], None, When::Now, at);
    }
}

fn someone() -> By {
    person().by
}

/// A person presses a clip while nothing plays: the music starts from the line of the bar the play marker is in, with the clip
/// from its first sample, and it's their press of Play.
#[test]
fn a_persons_launch_starts_the_music_on_the_bar_line() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let mut open = open(&grid);
    let line = bar(&song, 2);
    link::Dawai::moves_the_play_marker(&mut open, Ticks(line.0 + 700)).unwrap();
    let acts = launch(&clips[..1]);
    let asked = open.performs("launch Bass/Idea", acts, None, someone());
    assert!(asked.unwrap().waiting.is_none());
    assert!(open.sounding().is_playing && open.has_everything_landed());
    assert_eq!(open.sounding().at, line);
    assert!(open.sounding().clips.contains(&clips[0]));
    // It was told on the line, which is where it's kept from.
    let bass = track(&song, "Bass");
    let plays = open.stage().tracks();
    let told = plays.iter().find(|one| one.track == bass).unwrap();
    assert_eq!(told.told_at, Some(line));
    // They went to the line and pressed Play.
    let noted = open.stage().log_since(0).filter_map(|entry| entry.noted);
    let presses = noted.filter_map(|noted| match noted.what {
        stage::What::Press(press) => Some((press, noted.by.clone().unwrap().who)),
        _ => None,
    });
    let presses: Vec<_> = presses.collect();
    let p1 = || Who::new("p1");
    let both = [(stage::Press::Jump, p1()), (stage::Press::Play, p1())];
    assert_eq!(presses, both);

    let mut twin = self::open(&written(&song, 0, line, Ticks(0)));
    twin.jump(line).unwrap();
    twin.play().unwrap();
    let long = 3 * RATE as usize;
    same(&played(&mut open, long), &played(&mut twin, long), "Play");
}

/// Paused in the middle of a launched clip and played again, the song begins at the play marker, and the clip at its first
/// sample right with it. It's no louder than it would be from nothing, and the same for a person and an agent.
#[test]
fn play_begins_at_the_marker_with_the_clips_at_their_top() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let line = bar(&song, 2);
    for is_agent in [false, true] {
        let mut open = open(&grid);
        open.cue("launch", launch(&clips[..1]), person()).unwrap();
        open.play().unwrap();
        played(&mut open, 70_000);
        open.pause().unwrap();
        let stands = open.sounding().at;
        link::Dawai::moves_the_play_marker(&mut open, line).unwrap();
        assert_eq!(open.sounding().at, stands);
        played(&mut open, 8 * RATE as usize); // what still rings
        match is_agent {
            true => {
                let play = vec![Act::Play { from: None }];
                open.cue("play", play, agent()).unwrap();
            }
            false => link::Dawai::play(&mut open, false, someone()).unwrap(),
        }
        assert!(open.sounding().clips.contains(&clips[0]));
        played(&mut open, AHEAD);

        // The same clip is written on the timeline from there, in a song that has never played.
        let mut twin = self::open(&written(&song, 0, line, Ticks(0)));
        twin.jump(line).unwrap();
        twin.play().unwrap();
        let long = 3 * RATE as usize;
        let [heard, should] = [&mut open, &mut twin].map(|each| played(each, long));
        assert!(apart(&should, &vec![[0.0; 2]; long]) > 0.05);
        let much = apart(&heard, &should);
        assert!(much < 0.001, "an agent's: {is_agent}. {much}");
        assert_eq!(open.stage().play_marker(), line);
        let how = open.how_are_you();
        assert_eq!((how.refused, how.late), (None, Default::default()));
    }
}

/// A loop further on takes it nowhere: the music starts at the bar the play marker is in, and plays on into the loop.
#[test]
fn a_persons_launch_before_the_bars_that_go_round_starts_at_the_play_marker() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let mut open = open(&grid);
    let (from, to) = (bar(&song, 2), bar(&song, 3));
    let round = Loops::These { from, to };
    open.cue("loop", vec![Act::Loop(round)], person()).unwrap();
    // Choosing the bars has put it at the first of them.
    assert_eq!(open.stage().play_marker(), from);
    link::Dawai::moves_the_play_marker(&mut open, Ticks(300)).unwrap();
    let acts = launch(&clips[..1]);
    open.performs("launch", acts, None, someone()).unwrap();
    assert_eq!(open.sounding().at, Ticks(0));
    assert_eq!(open.stage().course().goes_round(), Some((from, to)));
}

/// While the song plays it's the next bar line, or the moment they say. A stop and the way back are the same acts.
#[test]
fn a_persons_launch_while_it_plays_comes_on_the_next_bar() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let mut open = open(&grid);
    let mut twin = self::open(&written(&song, 0, bar(&song, 2), Ticks(0)));
    for each in [&mut open, &mut twin] {
        each.play().unwrap();
    }
    let mut heard = played(&mut open, 1_000);
    let acts = launch(&clips[..1]);
    let asked = open.performs("launch", acts, None, someone()).unwrap();
    assert!(asked.landed.is_none());
    assert_eq!(open.stage().waiting()[0].asked, When::Bar);
    let long = 3 * RATE as usize;
    heard.extend(played(&mut open, long - 1_000));
    same(&heard, &played(&mut twin, long), "on the bar");
    assert!(open.sounding().clips.contains(&clips[0]));

    let bass = track(&song, "Bass");
    let stop = vec![Act::Silence { track: bass }];
    let asked = open.performs("stop Bass", stop, Some(When::Now), someone());
    assert!(asked.unwrap().landed.is_some());
    played(&mut open, 2_000);
    assert!(!open.sounding().clips.contains(&clips[0]));
    let plays = open.stage().tracks();
    let stopped = plays.iter().find(|one| one.track == bass).unwrap();
    assert!(matches!(stopped.plays, stage::OnTrack::Nothing { .. }));
    let back = vec![Act::Back { track: None }];
    open.performs("back", back, Some(When::Now), someone())
        .unwrap();
    let plays = open.stage().tracks();
    let follows = |one: &stage::TrackPlays| matches!(one.plays, stage::OnTrack::Timeline);
    assert!(plays.iter().all(follows));
}

/// It doesn't start the music, and it's there when someone does.
#[test]
fn a_persons_stop_while_nothing_plays_happens_at_once() {
    let song = a_song(8);
    let mut open = open(&song);
    let tracks = ["Bass", "Tune"].map(|name| track(&song, name));
    let stop = tracks.map(|track| Act::Silence { track });
    let asked = open.performs("stop every track", stop.into(), None, someone());
    assert!(asked.unwrap().landed.is_some());
    assert!(!open.sounding().is_playing && open.has_everything_landed());
    let stopped = |one: &stage::TrackPlays| matches!(one.plays, stage::OnTrack::Nothing { .. });
    assert_eq!(
        open.stage()
            .tracks()
            .iter()
            .filter(|one| stopped(one))
            .count(),
        2
    );
    open.play().unwrap();
    assert_eq!(played(&mut open, 20_000), vec![[0.0; 2]; 20_000]);
}

/// In the second half of its time round, so its place in the loop is in the half that wasn't there before. The note held across the
/// loop's end is cut there in the one and in the other.
#[test]
fn a_launched_clip_whose_loop_is_doubled_plays_on_without_a_jump() {
    let song = a_song(8);
    let (grid, clips) = with_a_row(&song);
    let [mut open, mut twin] = [&grid, &grid].map(open);
    for each in [&mut open, &mut twin] {
        each.play().unwrap();
        played(each, 1_000);
        each.cue("launch", launch(&clips[..1]), agent()).unwrap();
    }
    // It began at bar 2, and is some way into the second half of its second time round.
    let at = Ticks(bar(&song, 2).0 + ROUND[0].0 * 7 / 4);
    let much = sample(&song, at) - 1_000;
    let [before, same_before] = [&mut open, &mut twin].map(|each| played(each, much));
    same(&before, &same_before, "before it");
    let steps = open.make_steps(|song| {
        let mut draft = song.draft();
        draft.double_loop(clips[0]).unwrap();
        draft.done().0
    });
    open.edit(steps, person()).unwrap();
    let [heard, should] = [&mut open, &mut twin].map(|each| played(each, 6 * RATE as usize));
    assert!(apart(&should, &vec![[0.0; 2]; should.len()]) > 0.05);
    // The edit is a new plan, and the last digits of a sound that's under way can be rounded another way in it.
    let much = apart(&heard, &should);
    assert!(much < 1e-4, "{much}");
}
