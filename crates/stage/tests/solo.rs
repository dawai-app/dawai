//! Which tracks are soloed, who did it, and what the log says of it.
use song::{By, Id, Kind, Song, Who};
use stage::{Act, Ask, Did, Refused, Stage, When};
use std::collections::BTreeMap;
use time::Ticks;

mod common;

const BAR: i64 = 96_000;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

/// A song with a bass and a kick, which both go to the final mix.
fn with_tracks() -> (Stage, [Id; 2]) {
    let mut song = Song::new(common::all_nodes());
    let tracks = ["Bass", "Kick"].map(|name| {
        let (track, steps) = song.new_track(name, 1, 1.0);
        song.edit(steps, by("p1")).unwrap();
        track
    });
    (Stage::new(song, 48_000.0), tracks)
}

fn cue(stage: &mut Stage, act: Act, ask: Ask) -> stage::Asked {
    stage.cue("it", vec![act], ask).unwrap()
}

fn who(stage: &Stage) -> Vec<(Id, String)> {
    let all = stage.soloed().into_iter();
    all.map(|(track, by)| (track, by.to_string())).collect()
}

#[test]
fn while_nothing_plays_a_solo_is_done_at_once_and_stays_through_play_pause_and_a_jump() {
    let (mut stage, [bass, kick]) = with_tracks();
    let asked = cue(&mut stage, Act::Solo { track: bass }, Ask::agent(by("a1")));
    assert!(asked.waiting.is_none() && asked.landed.unwrap().solo);
    assert_eq!(who(&stage), [(bass, "a1".into())]);
    assert_eq!(stage.heard_alone(), [bass]);
    assert_eq!(stage.unheard_by_solo(), [kick]);
    stage.play();
    stage.play_to(1_000);
    stage.pause();
    stage.jump(Ticks(7_680));
    stage.play();
    stage.play_to(5_000);
    assert_eq!(who(&stage), [(bass, "a1".into())]);
}

#[test]
fn a_persons_solo_is_at_once_and_an_agents_lands_on_its_moment() {
    let (mut stage, [bass, kick]) = with_tracks();
    stage.play();
    stage.play_to(1_000);
    let asked = cue(&mut stage, Act::Solo { track: bass }, Ask::person(by("p1")));
    assert!(asked.landed.unwrap().solo);
    let asked = cue(&mut stage, Act::Solo { track: kick }, Ask::agent(by("a1")));
    assert_eq!(asked.waiting.unwrap().lands.unwrap().sample, BAR);
    assert_eq!(who(&stage), [(bass, "p1".into())]);
    // Looking ahead sees it, and puts everything back.
    let coming = stage.coming(BAR + 1);
    assert!(coming.len() == 1 && coming[0].solo);
    assert_eq!(who(&stage), [(bass, "p1".into())]);
    let landed = stage.play_to(BAR + 1);
    assert!(landed.len() == 1 && landed[0].solo);
    assert_eq!(
        (landed[0].at.sample, &landed[0].cues),
        (BAR, &vec![asked.number])
    );
    assert_eq!(who(&stage), [(bass, "p1".into()), (kick, "a1".into())]);
    assert!(stage.unheard_by_solo().is_empty());
}

#[test]
fn anyone_can_take_off_what_someone_else_soloed_and_soloing_it_again_changes_nothing() {
    let (mut stage, [bass, kick]) = with_tracks();
    let now = |who| Ask::agent(by(who)).at(When::Now);
    cue(&mut stage, Act::Solo { track: bass }, now("a1"));
    let again = cue(&mut stage, Act::Solo { track: bass }, now("a2"));
    assert!(!again.landed.unwrap().solo, "nothing is different by it");
    assert_eq!(who(&stage), [(bass, "a1".into())]);
    cue(&mut stage, Act::Solo { track: kick }, now("a2"));
    let off = cue(&mut stage, Act::Unsolo { track: Some(bass) }, now("a2"));
    assert!(off.landed.unwrap().solo);
    assert_eq!(who(&stage), [(kick, "a2".into())]);
    cue(&mut stage, Act::Solo { track: bass }, now("a1"));
    let all = cue(
        &mut stage,
        Act::Unsolo { track: None },
        Ask::person(by("p1")),
    );
    assert!(all.landed.unwrap().solo);
    assert!(who(&stage).is_empty());
    let none = cue(&mut stage, Act::Unsolo { track: None }, now("a1"));
    assert!(!none.landed.unwrap().solo);
}

#[test]
fn soloing_the_final_mix_is_refused_and_says_why() {
    let (mut stage, _) = with_tracks();
    let asked = stage.cue(
        "it",
        vec![Act::Solo { track: Id::MAIN }],
        Ask::person(by("p1")),
    );
    let Err(Refused::Stage { wrong, fix }) = asked else {
        panic!("{asked:?}");
    };
    assert_eq!(
        (wrong.as_str(), fix.as_str()),
        (
            "Master can't be soloed, because every track is heard through it",
            "Solo the tracks you want to hear"
        )
    );
    // That it's a track that isn't there is another reason.
    let gone = Id::new(Kind::Track, 99);
    let asked = stage.cue("it", vec![Act::Solo { track: gone }], Ask::person(by("p1")));
    assert!(
        matches!(asked, Err(Refused::Stage { wrong, .. }) if wrong.contains("isn't in the song"))
    );
    assert!(who(&stage).is_empty());
}

#[test]
fn a_soloed_track_that_is_removed_does_not_count_until_it_is_back() {
    let (mut stage, [_, kick]) = with_tracks();
    let (lead, steps) = stage.make_steps(|song| song.new_track("Lead", 1, 1.0));
    let made = stage.edit(steps, Ask::person(by("p1"))).unwrap().unwrap();
    cue(&mut stage, Act::Solo { track: lead }, Ask::person(by("p1")));
    assert_eq!(stage.heard_alone(), [lead]);
    let gone = stage.undo(made.number, Ask::person(by("p1"))).unwrap();
    assert!(stage.heard_alone().is_empty(), "it would shut everything");
    assert!(stage.unheard_by_solo().is_empty());
    stage.undo(gone.number, Ask::person(by("p1"))).unwrap();
    assert_eq!(who(&stage), [(lead, "p1".into())]);
    assert!(stage.unheard_by_solo().contains(&kick));
}

#[test]
fn the_log_says_who_was_soloed_before_and_after_and_finds_it_again() {
    let (mut stage, [bass, kick]) = with_tracks();
    stage.play();
    stage.play_to(1_000);
    let asked = cue(&mut stage, Act::Solo { track: bass }, Ask::agent(by("a1")));
    cue(&mut stage, Act::Solo { track: kick }, Ask::person(by("p1")));
    let entry = stage.log_since(0).last().unwrap().noted.unwrap().clone();
    let only_kick = BTreeMap::from([(kick, Who::new("p1"))]);
    let none = BTreeMap::new();
    let [Did::Solo { was, now }] = &entry.did[..] else {
        panic!("{entry:?}");
    };
    assert_eq!((was, now), (&none, &only_kick));
    stage.play_to(BAR + 1);
    let landing = stage.log_since(0).last().unwrap().noted.unwrap().clone();
    assert_eq!(landing.cues, [asked.number]);
    let both = BTreeMap::from([(bass, Who::new("a1")), (kick, Who::new("p1"))]);
    assert_eq!(
        landing.did,
        [Did::Solo {
            was: only_kick.clone(),
            now: both.clone()
        }]
    );
    stage.play_to(BAR + 20_000);
    cue(
        &mut stage,
        Act::Unsolo { track: None },
        Ask::person(by("p1")),
    );
    // Walking back: none now, both just after the bar, the kick just before it, and none at the start.
    let then = stage.then();
    assert_eq!(then.soloed, none);
    let bar = landing.at.running;
    let then = then.back_to(&stage, Ticks(bar.0 + 1)).unwrap();
    assert_eq!(then.soloed, both);
    let then = then.back_to(&stage, Ticks(bar.0 - 1)).unwrap();
    assert_eq!(then.soloed, only_kick);
    assert_eq!(then.back_to(&stage, Ticks(0)).unwrap().soloed, none);
}
