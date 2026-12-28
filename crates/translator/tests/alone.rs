//! Which cables are shut so that only some tracks are heard.
mod common;
use common::*;
use engine::{CableId, Ready, Render, Start};
use song::{Id, Kind, Part, Value};
use time::Ticks;
use translator::{cable_id, idle_but, node_id, shut_all_but, unheard_but};

/// A drum group with a kick and a hat in it, a bass that ducks under the whole group, and a reverb that the bass and the
/// hat send to. All but the kick and the hat go to the final mix.
struct Mix {
    desk: Desk,
    kick: Id,
    hat: Id,
    drums: Id,
    bass: Id,
    reverb: Id,
}

impl Mix {
    fn new() -> Mix {
        let mut desk = Desk::default();
        desk.no_limiter();
        let [kick, hat, drums, bass, reverb] =
            ["Kick", "Hat", "Drums", "Bass", "Reverb"].map(|name| desk.track(name));
        for track in [kick, hat] {
            let to_main = way(&desk, track, Id::MAIN);
            desk.edit(vec![song::Step::Remove(to_main)]);
            desk.cable(track, drums);
        }
        // Without a Notes box it plays all the time.
        for (track, tune) in [(kick, -24.0), (hat, 24.0), (bass, -12.0)] {
            let tone = desk.node(track, "saw", &[("tune", tune.into())]);
            let mute = desk.own(track, Part::Mute);
            desk.cable(tone, mute);
        }
        for track in [bass, hat] {
            desk.cable(track, reverb);
        }
        Mix {
            desk,
            kick,
            hat,
            drums,
            bass,
            reverb,
        }
    }

    /// The cables that go on, as the tracks they join.
    fn goes_on(&self, tracks: &[Id]) -> Vec<(Id, Id)> {
        let records = self.desk.song.records();
        let shut = shut_all_but(records, tracks);
        let all = records.of(Kind::Cable);
        let between = all.filter_map(|(id, cable)| {
            let end = |field| cable.get(field).and_then(Value::id);
            let ends = (end("from")?, end("to")?);
            let tracks = ends.0.kind() == Kind::Track && ends.1.kind() == Kind::Track;
            (tracks && !shut.contains(&cable_id(id))).then_some(ends)
        });
        let mut all: Vec<_> = between.collect();
        all.sort();
        all
    }
}

/// The cable from one track to another.
fn way(desk: &Desk, from: Id, to: Id) -> Id {
    let mut cables = desk.song.records().of(Kind::Cable);
    let is = |cable: &song::Record, field, id| cable.get(field).and_then(Value::id) == Some(id);
    let way = cables.find(|(_, cable)| is(cable, "from", from) && is(cable, "to", to));
    way.unwrap().0
}

fn sorted(mut all: Vec<(Id, Id)>) -> Vec<(Id, Id)> {
    all.sort();
    all
}

#[test]
fn what_comes_from_a_track_and_what_leads_into_it_goes_on() {
    let mix = Mix::new();
    let Mix {
        kick,
        hat,
        drums,
        bass,
        reverb,
        ..
    } = mix;
    let main = Id::MAIN;
    // The bass keeps its reverb.
    assert_eq!(
        mix.goes_on(&[bass]),
        sorted(vec![(bass, main), (bass, reverb), (reverb, main)])
    );
    // The group keeps what's in it, but not their reverb.
    assert_eq!(
        mix.goes_on(&[drums]),
        sorted(vec![(kick, drums), (hat, drums), (drums, main)])
    );
    // The hat goes through the group without the kick.
    assert_eq!(
        mix.goes_on(&[hat]),
        sorted(vec![
            (hat, drums),
            (hat, reverb),
            (drums, main),
            (reverb, main)
        ])
    );
    // The reverb by itself has everything that's sent to it.
    assert_eq!(
        mix.goes_on(&[reverb]),
        sorted(vec![(bass, reverb), (hat, reverb), (reverb, main)])
    );
    assert_eq!(mix.goes_on(&[]).len(), 7, "nothing is shut");
    assert_eq!(mix.goes_on(&[drums, bass, reverb]).len(), 7);
}

#[test]
fn a_group_that_isnt_heard_still_triggers_what_is() {
    let mut mix = Mix::new();
    let Mix {
        kick,
        hat,
        drums,
        bass,
        reverb,
        ..
    } = mix;
    let idle = |mix: &Mix| sorted_ids(&idle_but(mix.desk.song.records(), &[bass]));
    assert_eq!(idle(&mix), sorted_ids(&[kick, hat, drums]));
    let duck = mix.desk.node(bass, "compressor", &[]);
    mix.desk.join(drums, "raw", duck, "trigger", None);
    assert!(idle(&mix).is_empty(), "all of the group plays a part");
    assert_eq!(
        mix.goes_on(&[bass]),
        sorted(vec![
            (bass, Id::MAIN),
            (bass, reverb),
            (reverb, Id::MAIN),
            (kick, drums),
            (hat, drums),
        ]),
        "what goes into the group goes on, and its own way out is shut"
    );
    // With the reverb as the trigger too, only the bass is in that: it's heard.
    let second = mix.desk.node(bass, "compressor", &[]);
    mix.desk.join(reverb, "raw", second, "trigger", None);
    assert!(!mix.goes_on(&[bass]).contains(&(hat, reverb)));
}

#[test]
fn a_ducked_bass_by_itself_is_the_same_as_in_the_mix() {
    let mut mix = Mix::new();
    let Mix { bass, drums, .. } = mix;
    let desk = &mut mix.desk;
    let mut nodes = desk.song.records().naming_of(bass, Kind::Node);
    let tone = nodes.find(|id| desk.is(*id) == "saw").unwrap();
    drop(nodes);
    // The bass goes through a compressor that the whole group triggers.
    let set = [("threshold", (-40.0).into()), ("ratio", 10.0.into())];
    let duck = desk.node(bass, "compressor", &set);
    let mute = desk.own(bass, Part::Mute);
    let straight = {
        let mut cables = desk.song.records().of(Kind::Cable);
        let from = cables.find(|(_, c)| c.get("from").and_then(Value::id) == Some(tone));
        from.unwrap().0
    };
    desk.edit(vec![song::Step::Remove(straight)]);
    desk.cable(tone, duck);
    desk.cable(duck, mute);
    let ducks = desk.join(drums, "raw", duck, "trigger", None);

    let out = node_id(desk.own(bass, Part::Out));
    let mut hear = |tracks: &[Id]| {
        let shut = shut_all_but(desk.song.records(), tracks);
        let ready = Ready::new(desk.plan(), RATE).unwrap();
        let mut render = Render::new(ready, Start::at(Ticks(0)), &[out], &shut).unwrap();
        render.skip(4_800);
        let heard = render.next(512);
        (heard[0].clone(), heard[1].clone())
    };
    let (whole, in_the_mix) = hear(&[]);
    let (alone, by_itself) = hear(&[bass]);
    assert!(in_the_mix == by_itself);
    assert!(by_itself.iter().any(|x| x[0] != 0.0));
    assert!(whole != alone, "the drums can be heard");
    // And it does duck.
    desk.edit(vec![song::Step::Remove(ducks)]);
    let shut = shut_all_but(desk.song.records(), &[bass]);
    let ready = Ready::new(desk.plan(), RATE).unwrap();
    let mut render = Render::new(ready, Start::at(Ticks(0)), &[out], &shut).unwrap();
    render.skip(4_800);
    let loudest = |x: &[[f32; 2]]| x.iter().fold(0.0f32, |most, x| most.max(x[0].abs()));
    assert!(loudest(&render.next(512)[1]) != loudest(&by_itself));
}

#[test]
fn a_node_that_sends_from_inside_a_track_counts_as_the_track() {
    let mut mix = Mix::new();
    let Mix { bass, kick, .. } = mix;
    // A send is a node on the track it comes from.
    let desk = &mut mix.desk;
    let echo = desk.track("Echo");
    let feeds = [bass, kick].map(|track| {
        let feed = desk.node(track, "feed", &[]);
        let out = desk.own(track, Part::Out);
        desk.cable(out, feed);
        desk.cable(feed, echo)
    });
    let shut: Vec<CableId> = shut_all_but(desk.song.records(), &[bass]);
    assert!(!shut.contains(&cable_id(feeds[0])));
    assert!(shut.contains(&cable_id(feeds[1])));
}

/// What leaves a track before its mute has cables of its own, copied from those into the mute.
#[test]
fn what_goes_straight_into_a_groups_mute_is_shut_for_what_leaves_before_it_too() {
    let mut desk = Desk::default();
    desk.no_limiter();
    let [kick, bass, group, reverb] =
        ["Kick", "Bass", "Group", "Reverb"].map(|name| desk.track(name));
    let mute = desk.own(group, Part::Mute);
    let tone =
        |desk: &mut Desk, track, tune: f64| desk.node(track, "saw", &[("tune", tune.into())]);
    let thud = tone(&mut desk, kick, -24.0);
    desk.cable(thud, mute);
    desk.cable(bass, group);
    desk.join(group, "raw", reverb, "sound", None);
    let main = way(&desk, group, Id::MAIN);
    desk.edit(vec![song::Step::Remove(main)]);

    let loudest = |desk: &mut Desk, tracks: &[Id]| {
        let shut = shut_all_but(desk.song.records(), tracks);
        let ready = Ready::new(desk.plan(), RATE).unwrap();
        let mut render = Render::new(ready, Start::at(Ticks(0)), &[], &shut).unwrap();
        let heard = render.next(512);
        heard[0].iter().fold(0.0f32, |most, x| most.max(x[0].abs()))
    };
    assert!(loudest(&mut desk, &[]) > 0.01, "the kick is in the reverb");
    assert_eq!(loudest(&mut desk, &[bass]), 0.0, "the bass plays nothing");
    assert!(loudest(&mut desk, &[kick]) > 0.01);
    let own = tone(&mut desk, bass, -12.0);
    let mute = desk.own(bass, Part::Mute);
    desk.cable(own, mute);
    assert!(
        loudest(&mut desk, &[bass]) > 0.01,
        "it's heard through both"
    );
}

/// Each line: the tracks that are heard alone, and the ones nothing is heard of then.
#[test]
fn the_tracks_that_arent_heard_are_those_whose_cables_out_are_all_shut() {
    let mix = Mix::new();
    let Mix {
        kick,
        hat,
        drums,
        bass,
        reverb,
        ..
    } = mix;
    let table: [(&[Id], &[Id]); 6] = [
        (&[], &[]),
        (&[bass], &[kick, hat, drums]),
        (&[drums], &[bass, reverb]),
        (&[hat], &[kick, bass]),
        (&[reverb], &[kick, drums]),
        (&[bass, drums], &[]),
    ];
    let records = mix.desk.song.records();
    for (alone, unheard) in table {
        let mut found = unheard_but(records, alone);
        found.sort();
        assert_eq!(found, sorted_ids(unheard), "alone: {alone:?}");
        // Whatever leaves one of them for another track is shut, so the two lists say the same.
        let on = mix.goes_on(alone);
        for track in &found {
            let leaves = on.iter().find(|(from, _)| from == track);
            assert_eq!(leaves, None, "alone: {alone:?}");
        }
    }
}

fn sorted_ids(ids: &[Id]) -> Vec<Id> {
    let mut all = ids.to_vec();
    all.sort();
    all
}

/// The song lets a cable go elsewhere and keep its id. The answer is by where it goes now.
#[test]
fn a_cable_that_gets_another_end_is_shut_or_open_by_where_it_goes_now() {
    let mut mix = Mix::new();
    let Mix {
        kick, bass, reverb, ..
    } = mix;
    let send = way(&mix.desk, bass, reverb);
    let shut = |mix: &Mix| shut_all_but(mix.desk.song.records(), &[bass]);
    assert!(!shut(&mix).contains(&cable_id(send)), "the bass's own send");
    // Now it's the kick's send, with the same id.
    mix.desk.set(send, "from", kick);
    assert!(shut(&mix).contains(&cable_id(send)));
    mix.desk.set(send, "from", bass);
    assert!(!shut(&mix).contains(&cable_id(send)));
}
