//! Another song is opened and then this one again: what was played is still there, and nothing moves by itself.
use crate::common::by;
use crate::common::movers::{Tried, cutoff, tried};
use crate::{agent, cue, edit, level, nothing, person, ramp, ramps, waits};
use song::{Kind, Step};
use stage::{Act, Long, PlayerIs, ToKeep, When, WhichBars};

#[test]
fn what_was_played_is_there_and_nothing_goes_on_by_itself() {
    let mut t = tried(false);
    let bass = t.tracks[0];
    let now = |who| agent(who, When::Now);
    let [start, other] = [t.starts(0), t.starts(1)];
    cue(&mut t.stage, start, now("a1"));
    let launch = Act::Launch { clip: t.clips[1] };
    cue(&mut t.stage, launch, now("a1"));
    cue(&mut t.stage, Act::Solo { track: bass }, now("a1"));
    let bass_level = level(&t.stage, bass);
    cue(&mut t.stage, ramp(bass_level, "level", -20.0), now("a1"));
    let tempo = Act::RampTempo {
        to: 160.0,
        over: Long::Bars(8),
    };
    cue(&mut t.stage, tempo, person(When::Now));
    t.plays_on(4.5, |_, _| cutoff(500.0));
    // Each has something that waits. Only the edit stays.
    let later = Step::set(t.filter, "set.resonance", 30.0);
    let waiting = edit(&mut t.stage, later, agent("a2", When::AtBar(8)));
    cue(
        &mut t.stage,
        Act::Unsolo { track: None },
        person(When::AtBar(7)),
    );
    cue(&mut t.stage, other, agent("a2", When::AtBar(7)));
    t.stage.pause();
    let to_keep = ToKeep {
        bars: WhichBars::Last(2),
        moment: t.stage.now().running,
        at: None,
    };
    let keeps = |t: &Tried| {
        let keep = t.stage.would_keep(&to_keep).unwrap();
        let moved: Vec<_> = keep.moved.into_keys().collect();
        (keep.heard, keep.bars, keep.at, moved)
    };
    let kept = keeps(&t);
    assert_eq!((kept.1, kept.3.len()), (2, 2), "{kept:?}");
    let is = |t: &Tried| {
        let level = t.stage.is_at(bass_level, "level").unwrap();
        (level, t.stage.tempo(), t.is(), t.stage.now())
    };
    let before = is(&t);
    let tracks = t.stage.tracks();
    assert!(before.0 < -1.0 && before.1 > 125.0, "{before:?}");

    t.stage.rests(&by("a3").who);
    let opened = t.stage.song().clone();
    assert!(t.stage.goes_on_with(&opened));
    assert_eq!(waits(&t.stage), [waiting].into());
    assert!(matches!(
        t.stage.player(t.players[0]),
        PlayerIs::Ended { .. }
    ));
    assert_eq!(ramps(&t.stage), []);
    assert!(t.stage.take_news().is_empty());
    assert_eq!(is(&t), before);
    assert_eq!(keeps(&t), kept);

    t.stage.play();
    t.plays_on(6.5, nothing);
    let after = is(&t);
    assert_eq!((after.0, after.1, after.2), (before.0, before.1, before.2));
    let soloed = t.stage.soloed();
    assert_eq!(soloed, [(bass, by("a1").who)]);
    assert_eq!(t.stage.tracks(), tracks);
    assert!(!t.runs(0) && !t.runs(1));
    // By now that bar has come.
    assert_eq!(waits(&t.stage), [].into());
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn a_recording_has_to_come_again_before_an_edit_with_it_lands() {
    let mut t = tried(false);
    t.stage.pause();
    let sample = t.stage.make_steps(|song| song.new_id(Kind::Sample));
    t.stage.loaded(&["rain.wav"]);
    let mut stays = t.stage.clone();
    t.stage.rests(&by("a3").who);
    let opened = t.stage.song().clone();
    assert!(t.stage.goes_on_with(&opened));
    let fields = [
        ("name", "Rain".into()),
        ("file", "rain.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let step = Step::make(sample, fields);
    edit(&mut stays, step.clone(), person(When::Now));
    assert_eq!(waits(&stays), [].into());
    let waiting = edit(&mut t.stage, step, person(When::Now));
    assert_eq!(waits(&t.stage), [waiting].into());
    t.stage.loaded(&["rain.wav"]);
    assert_eq!(waits(&t.stage), [].into());
}

#[test]
fn another_song_in_its_place_is_noticed() {
    let mut t = tried(false);
    t.edits(Step::set(t.filter, "set.cutoff", 3_000.0));
    let older = t.stage.song().clone();
    t.edits(Step::set(t.filter, "set.cutoff", 400.0));
    t.stage.rests(&by("a3").who);
    assert!(!t.stage.goes_on_with(&older));
    // As many changes, and another last one.
    let mut other = older;
    let step = Step::set(t.filter, "set.cutoff", 500.0);
    other.edit(vec![step], by("p1")).unwrap();
    assert!(!t.stage.goes_on_with(&other));
}
