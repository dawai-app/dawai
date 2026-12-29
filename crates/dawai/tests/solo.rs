//! Soloed tracks, heard: on a clock that only moves when it's told to, sample for sample.
//!
//! Two things are compared with. A song in which the cables that should be shut were never there has to sound the same as the
//! solo. And while a track with nothing on it is soloed, every sample is 0, whatever else happens.
use dawai::{Moves, OpenSong, RATE};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::{Act, Ask, When};
use time::{BarBeat, Ticks};

/// A fade is over by its moment, and takes 5 ms and a block for where the moment is in its own.
const FADE: usize = RATE as usize / 200 + 32;

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

/// The mixer from the ticket: a kick, a bass that ducks under it, and a reverb track that both send to. And a track with
/// nothing on it. The tones play all the time, so any sample can be compared.
struct Mix {
    song: Song,
    kick: Id,
    bass: Id,
    reverb: Id,
    quiet: Id,
    /// The kick's two ways to be heard, and what makes the bass duck.
    kick_out: [Id; 2],
    ducks: Id,
}

fn edit(song: &mut Song, steps: Vec<Step>) {
    song.edit(steps, person().by).unwrap();
}

fn node(song: &mut Song, holder: Id, is: &'static str, set: &[(&'static str, f64)]) -> Id {
    let id = song.new_id(Kind::Node);
    let mut fields: Vec<(String, Value)> = vec![
        ("in".into(), holder.into()),
        ("is".into(), is.into()),
        ("name".into(), is.into()),
        ("on".into(), true.into()),
    ];
    fields.extend(
        set.iter()
            .map(|(name, x)| (format!("set.{name}"), (*x).into())),
    );
    edit(song, vec![Step::make(id, fields)]);
    id
}

/// The step that makes a cable, and its id.
fn cable(song: &mut Song, from: Id, to: Id, into: &'static str) -> (Id, Step) {
    let id = song.new_id(Kind::Cable);
    let mut fields: Vec<(&str, Value)> = vec![("from", from.into()), ("to", to.into())];
    if from.kind() == Kind::Track {
        fields.push((
            "tap",
            (if into == "trigger" { "raw" } else { "after" }).into(),
        ));
    }
    if to.kind() == Kind::Node {
        fields.push(("into", into.into()));
    }
    (id, Step::make(id, fields))
}

fn join(song: &mut Song, from: Id, to: Id, into: &'static str) -> Id {
    let (id, step) = cable(song, from, to, into);
    edit(song, vec![step]);
    id
}

/// The cable from one thing to another.
fn way(song: &Song, from: Id, to: Id) -> Id {
    let mut cables = song.records().of(Kind::Cable);
    let is = |cable: &song::Record, field, id| cable.get(field).and_then(Value::id) == Some(id);
    let way = cables.find(|(_, cable)| is(cable, "from", from) && is(cable, "to", to));
    way.unwrap().0
}

fn own(song: &Song, track: Id, part: Part) -> Id {
    song.records().own_node(track, part).unwrap()
}

fn mix() -> Mix {
    let mut song = Song::new(translator::nodes());
    // Without the limiter, what's heard is the plain sum.
    let limiter = {
        let records = song.records();
        let mut nodes = records.naming_of(Id::MAIN, Kind::Node);
        let is = |id: &Id| {
            records
                .value(*id, "is")
                .and_then(|is| is.text().map(String::from))
        };
        nodes
            .find(|id| is(id).as_deref() == Some("limiter"))
            .unwrap()
    };
    let ends = [Part::Level, Part::Out].map(|part| own(&song, Id::MAIN, part));
    edit(&mut song, vec![Step::Remove(limiter)]);
    join(&mut song, ends[0], ends[1], "sound");
    let [kick, bass, reverb, quiet] = ["Kick", "Bass", "Reverb", "Quiet"].map(|name| {
        let (track, steps) = song.new_track(name, 1, 1.0);
        edit(&mut song, steps);
        track
    });
    let thud = node(&mut song, kick, "saw", &[("tune", -24.0)]);
    let mute = own(&song, kick, Part::Mute);
    join(&mut song, thud, mute, "sound");
    let tone = node(&mut song, bass, "saw", &[("tune", -12.0)]);
    let duck = node(
        &mut song,
        bass,
        "compressor",
        &[("threshold", -40.0), ("ratio", 10.0)],
    );
    let mute = own(&song, bass, Part::Mute);
    join(&mut song, tone, duck, "sound");
    join(&mut song, duck, mute, "sound");
    let ducks = join(&mut song, kick, duck, "trigger");
    let sends = [kick, bass].map(|track| join(&mut song, track, reverb, "sound"));
    let kick_out = [way(&song, kick, Id::MAIN), sends[0]];
    Mix {
        song,
        kick,
        bass,
        reverb,
        quiet,
        kick_out,
        ducks,
    }
}

fn without(song: &Song, cables: &[Id]) -> Song {
    let mut song = song.clone();
    edit(
        &mut song,
        cables.iter().map(|id| Step::Remove(*id)).collect(),
    );
    song
}

fn open(song: &Song) -> OpenSong {
    OpenSong::new(song.clone(), Moves::Steps)
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<f32> {
    let mut sound = Vec::with_capacity(samples);
    let took = open.go_on(samples, |piece| sound.extend(piece.iter().map(|x| x[0])));
    took.unwrap();
    sound
}

fn solo(open: &mut OpenSong, track: Id, ask: Ask) {
    open.cue("Solo", vec![Act::Solo { track }], ask).unwrap();
}

fn unsolo(open: &mut OpenSong, ask: Ask) {
    let all = vec![Act::Unsolo { track: None }];
    open.cue("Unsolo", all, ask).unwrap();
}

/// The sample a bar begins on.
fn bar(song: &Song, bar: i64) -> usize {
    let map = stage::time_map(song.records());
    let at = map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).unwrap();
    map.seconds(at).nearest_sample(RATE.into()) as usize
}

fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

fn rms(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The render from the ticket's "See it".
#[test]
fn a_soloed_bass_still_ducks_and_only_its_own_reverb_is_left() {
    let mix = mix();
    let hear = |song: &Song, alone: Option<Id>| {
        let mut open = open(song);
        // Before anything plays, so the player begins with it.
        if let Some(track) = alone {
            solo(&mut open, track, agent().at(When::Now));
        }
        open.play().unwrap();
        plays(&mut open, 48_000)
    };
    let whole = hear(&mix.song, None);
    let soloed = hear(&mix.song, Some(mix.bass));
    // The kick isn't heard, in the mix or in the reverb, and still triggers the compressor.
    let no_kick = hear(&without(&mix.song, &mix.kick_out), None);
    assert!(soloed == no_kick, "it isn't the bass with its own reverb");
    let mut both = mix.kick_out.to_vec();
    both.push(mix.ducks);
    let not_ducked = hear(&without(&mix.song, &both), None);
    assert!(soloed != not_ducked, "it doesn't duck");
    assert!(soloed != whole);
    println!(
        "all {:.4}, bass soloed {:.4}, bass if it didn't duck {:.4}",
        rms(&whole),
        rms(&soloed),
        rms(&not_ducked)
    );
    // The reverb by itself has both sends, and the kick alone leaves the bass out.
    let reverb = hear(&mix.song, Some(mix.reverb));
    let ways =
        [(mix.kick, Id::MAIN), (mix.bass, Id::MAIN)].map(|(from, to)| way(&mix.song, from, to));
    assert!(reverb == hear(&without(&mix.song, &ways), None));
}

/// Adds a track with a tone on it that goes to the mix and to the reverb, and moves the kick's send to it: that cable keeps its
/// id and gets another end.
fn adds_a_track(open: &mut OpenSong, mix: &Mix, name: &str, ask: Ask) -> Id {
    let (reverb, send) = (mix.reverb, mix.kick_out[1]);
    let (track, tone, steps) = open.make_steps(|song| {
        let (track, mut steps) = song.new_track(name, 1, 1.0);
        let tone = song.new_id(Kind::Node);
        let fields: [(&str, Value); 5] = [
            ("in", track.into()),
            ("is", "saw".into()),
            ("name", "saw".into()),
            ("on", true.into()),
            ("set.tune", 7.0.into()),
        ];
        steps.push(Step::make(tone, fields));
        (track, tone, steps)
    });
    open.edit(steps, ask.clone()).unwrap();
    let steps = open.make_steps(|song| {
        let mute = song.records().own_node(track, Part::Mute).unwrap();
        vec![
            cable(song, tone, mute, "sound").1,
            cable(song, track, reverb, "sound").1,
            Step::set(send, "to", track),
        ]
    });
    open.edit(steps, ask).unwrap();
    track
}

/// Everything the ticket lists, one after another. Says what was heard, and how much of it after each thing.
fn a_busy_minute(alone: bool) -> (Vec<f32>, Vec<usize>) {
    let mix = mix();
    let mut open = open(&mix.song);
    if alone {
        solo(&mut open, mix.quiet, person());
    }
    open.play().unwrap();
    let mut heard = plays(&mut open, 20_000);
    let mut marks = vec![heard.len()];
    let mut then = |open: &mut OpenSong, samples: usize| {
        heard.extend(plays(open, samples));
        marks.push(heard.len());
    };
    // Someone adds a track and a send, for the next bar and for now.
    adds_a_track(&mut open, &mix, "Lead", agent());
    then(&mut open, 100_000);
    adds_a_track(&mut open, &mix, "Pad", person());
    then(&mut open, 30_000);
    // Plans that come late, because they come right after one another. Each brings new cables, and gives an old one another end.
    for name in ["One", "Two", "Three", "Four"] {
        adds_a_track(&mut open, &mix, name, person());
    }
    then(&mut open, 30_000);
    let tempo = mix.song.records().of(Kind::Tempo).next().unwrap().0;
    open.edit(vec![Step::set(tempo, "bpm", 97.0)], person())
        .unwrap();
    then(&mut open, 30_000);
    open.jump(Ticks(3 * 3_840 + 500)).unwrap();
    then(&mut open, 30_000);
    // The same player goes on after a pause, and then another one does.
    open.pause().unwrap();
    then(&mut open, 5_000);
    open.play().unwrap();
    then(&mut open, 30_000);
    open.pause().unwrap();
    open.drops_its_player();
    open.play().unwrap();
    then(&mut open, 30_000);
    if alone {
        unsolo(&mut open, person());
        then(&mut open, 30_000);
    }
    (heard, marks)
}

#[test]
fn while_a_silent_track_is_soloed_not_one_sample_of_the_others_is_heard_whatever_happens() {
    let (heard, marks) = a_busy_minute(true);
    let last = marks[marks.len() - 2];
    let wrong = heard[..last].iter().position(|x| *x != 0.0);
    assert_eq!(wrong, None, "{:?} of {marks:?}", wrong.map(|at| heard[at]));
    assert!(loudest(&heard[last..]) > 0.01, "taken off, it's all back");
    // Without the solo there's sound after each of those things, so each could have let some through.
    let (heard, marks) = a_busy_minute(false);
    for part in marks.windows(2) {
        // But for the pause.
        let paused = part[1] - part[0] == 5_000;
        assert!(
            paused || loudest(&heard[part[0]..part[1]]) > 0.01,
            "{part:?}"
        );
    }
}

#[test]
fn taking_a_solo_off_brings_the_sound_back_over_5_ms_and_what_begins_on_the_bar_is_whole() {
    let mix = mix();
    let (first, second) = (bar(&mix.song, 2), bar(&mix.song, 3));
    let long = second + 60_000;
    let mut plain = open(&mix.song);
    plain.play().unwrap();
    let whole = plays(&mut plain, long);

    let mut open = open(&mix.song);
    solo(&mut open, mix.quiet, agent().at(When::Now));
    open.play().unwrap();
    let mut heard = plays(&mut open, 10_000);
    // It ends on a bar, and begins again on the next.
    unsolo(&mut open, agent().at(When::Bar));
    heard.extend(plays(&mut open, first + 10_000 - heard.len()));
    solo(&mut open, mix.quiet, agent().at(When::Bar));
    heard.extend(plays(&mut open, second + 20_000 - heard.len()));
    assert!(heard[..first - FADE].iter().all(|x| *x == 0.0));
    assert!(heard[first..second - FADE] == whole[first..second - FADE]);
    assert!(heard[second..].iter().all(|x| *x == 0.0));
    // In between it rises and falls, and is never louder than the sound itself.
    for fade in [first - FADE..first, second - FADE..second] {
        let rising: Vec<_> = fade
            .clone()
            .filter(|i| heard[*i] != 0.0 && heard[*i] != whole[*i])
            .collect();
        assert!(rising.len() > 200, "it took {} samples", rising.len());
        assert!(
            fade.clone()
                .all(|i| heard[i].abs() <= whole[i].abs() + 1e-6)
        );
    }
    // A person's is at once: it begins to rise as soon as it can, and takes as long.
    unsolo(&mut open, person());
    heard.extend(plays(&mut open, long - heard.len()));
    let from = second + 20_000;
    let begins = from + heard[from..].iter().position(|x| *x != 0.0).unwrap();
    assert!(begins - from < 4_800, "it took {} samples", begins - from);
    assert!(heard[begins + FADE..] == whole[begins + FADE..]);
    let rising = (begins..begins + FADE).filter(|i| heard[*i] != whole[*i]);
    assert!(rising.count() > 150);
}

#[test]
fn a_soloed_track_that_is_removed_does_not_count_until_it_is_back() {
    let mix = mix();
    let mut plain = open(&mix.song);
    plain.play().unwrap();
    let whole = plays(&mut plain, 150_000);

    let mut open = open(&mix.song);
    let (lead, steps) = open.make_steps(|song| song.new_track("Lead", 1, 1.0));
    let made = open.edit(steps, person()).unwrap().unwrap().number;
    solo(&mut open, lead, person());
    open.play().unwrap();
    let mut heard = plays(&mut open, 30_000);
    assert!(heard.iter().all(|x| *x == 0.0));
    let gone = open.undo(made, person()).unwrap().number;
    heard.extend(plays(&mut open, 60_000));
    assert!(
        heard[60_000..] == whole[60_000..90_000],
        "everything is heard again"
    );
    open.undo(gone, person()).unwrap();
    heard.extend(plays(&mut open, 60_000));
    assert!(
        heard[120_000..].iter().all(|x| *x == 0.0),
        "it's soloed again"
    );
    assert_eq!(open.stage().heard_alone(), [lead]);
}

/// The kick's send becomes a silent track's, and that one is soloed right away. Plans are on their way then, and what plays
/// still has the cable where it was: it mustn't open there.
#[test]
fn a_cable_that_opens_for_a_solo_is_not_heard_where_it_was_before_an_edit() {
    let mix = mix();
    let mut open = open(&mix.song);
    let (other, steps) = open.make_steps(|song| song.new_track("Other", 1, 1.0));
    open.edit(steps, person()).unwrap();
    solo(&mut open, mix.quiet, person());
    open.play().unwrap();
    let mut heard = plays(&mut open, 20_000);
    let send = mix.kick_out[1];
    for round in 0..4 {
        // Each has a plan of its own, and they wait for one another.
        for level in [-3.0, -4.0, -5.0] {
            let level = level - f64::from(round);
            let node = own(&mix.song, mix.bass, Part::Level);
            let step = Step::set(node, "set.level", level);
            open.edit(vec![step], person()).unwrap();
        }
        open.edit(vec![Step::set(send, "from", other)], person())
            .unwrap();
        solo(&mut open, other, person());
        let off = vec![Act::Unsolo {
            track: Some(mix.quiet),
        }];
        open.cue("Unsolo", off, person()).unwrap();
        heard.extend(plays(&mut open, 9_600));
        solo(&mut open, mix.quiet, person());
        let off = vec![Act::Unsolo { track: Some(other) }];
        open.cue("Unsolo", off, person()).unwrap();
        open.edit(vec![Step::set(send, "from", mix.kick)], person())
            .unwrap();
        heard.extend(plays(&mut open, 9_600));
    }
    let loud = loudest(&heard);
    assert_eq!(loud, 0.0, "something that's shut was heard");
}
