//! A song that's open, played on a clock that only moves when it's told to.
use dawai::{Moves, OpenSong, RATE, test_song};
use song::random::Dice;
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::{Act, Ask, Loops, Press, When};
use time::Ticks;

#[path = "common/echo.rs"]
mod echo;

const BEAT: Ticks = Ticks(960);

/// So many beats a minute that a song is soon over.
const FAST: f64 = 350.0;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn person() -> Ask {
    Ask::person(by())
}

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

fn open(number: u32) -> OpenSong {
    OpenSong::new(test_song(number).unwrap(), Moves::Steps)
}

/// The same, as fast as that.
fn open_short(number: u32) -> OpenSong {
    let mut open = open(number);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let faster = Step::set(tempo.unwrap().0, "bpm", FAST);
    open.edit(vec![faster], person()).unwrap();
    open
}

/// A person has these bars go round from now on, out to whole ones, or nothing any more.
fn goes_round(open: &mut OpenSong, bars: Option<(Ticks, Ticks)>) {
    let loops = bars.map_or(Loops::Off, |(from, to)| Loops::These { from, to });
    let now = person().at(When::Now);
    open.cue("loop", vec![Act::Loop(loops)], now).unwrap();
}

fn rendered(open: &mut OpenSong) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let render = open.to_render();
    let went = render.run(|piece| sound.extend_from_slice(piece));
    let went = went.unwrap();
    assert_eq!((went.samples, went.off), (sound.len(), vec![]));
    sound
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    assert_eq!(sound.len(), samples);
    sound
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    sound
        .as_flattened()
        .iter()
        .fold(0.0, |most, x| x.abs().max(most))
}

/// A program that's just been handed the finished song.
fn a_new_one_with(song: &Song) -> OpenSong {
    OpenSong::new(song.clone(), Moves::Steps)
}

fn own(open: &OpenSong, name: &str, part: Part) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| records.name(*id) == Some(name)).unwrap();
    records.own_node(track, part).unwrap()
}

/// What sounded before rings on over it, so it's only the same once that has faded. A sample early or late is much further from
/// it.
#[track_caller]
fn is_the_same_once_it_has_rung_out(heard: &[[f32; 2]], should: &[[f32; 2]]) {
    let much = |by: usize| {
        let pairs = heard[10_000 + by..].iter().zip(&should[10_000..]);
        pairs.fold(0.0, |most: f32, (a, b)| most.max((a[0] - b[0]).abs()))
    };
    assert!(much(0) < much(1) / 10.0, "{} {}", much(0), much(1));
}

/// The stage is ahead of what's heard, by no more than it has to be: a block, what the nodes delay, and the 6 ms
/// that a plan is taken before its moment.
#[track_caller]
fn is_in_step(open: &OpenSong) {
    let map = open.stage().time_map();
    let samples = |at: Ticks| map.seconds(at).0 * f64::from(RATE);
    let ahead = samples(open.stage().now().song) - samples(open.sounding().at);
    // Each says the next tick, so they can be one further apart.
    let tick = samples(Ticks(1));
    let most = match open.sounding().is_playing {
        true => (32 + 288 + 144) as f64 + tick + 1.0,
        false => 0.0,
    };
    assert!((0.0..=most).contains(&ahead), "{ahead} samples ahead");
}

/// How far the stage is ahead of the sound, in samples: a block, the 6 ms that a plan is taken before its moment, and what the
/// limiter on the final mix delays. An edit or a jump by hand is heard so much later.
const AHEAD: usize = 32 + 288 + 144;

#[test]
fn rendering_is_the_same_as_playing_sample_for_sample() {
    rendering_is_playing(&[99]); // the fastest, so it's the shortest
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn rendering_is_the_same_as_playing_sample_for_sample_in_full() {
    rendering_is_playing(&[1, 2, 3]);
}

fn rendering_is_playing(songs: &[u32]) {
    for &number in songs {
        let mut open = open(number);
        let render = rendered(&mut open);
        assert!(loudest(&render) > 0.05);
        // The final mix ends in a limiter, which delays the sound by 3 ms. Neither lets that be heard.
        let mut nodes = open.stage().song().records().of(Kind::Node);
        assert!(nodes.any(|(_, node)| node.get("is") == Some(&"limiter".into())));
        drop(nodes);
        let mut dice = Dice::new(number.into());
        open.play().unwrap();
        let mut heard = vec![];
        while heard.len() < render.len() {
            let much = dice.whole(1, 4_000) as usize;
            heard.extend(played(&mut open, much));
            // The player and the stage agree on where that is.
            is_in_step(&open);
        }
        assert!(heard[..render.len()] == render);
        // Rendering while it plays gives the same, and doesn't disturb it.
        assert!(rendered(&mut open) == render);
    }
}

#[test]
fn what_is_done_while_it_plays_is_in_the_next_render() {
    let mut open = open_short(1);
    let before = rendered(&mut open);
    let level = own(&open, "Bass", Part::Level);
    let records = open.stage().song().records();
    let note = records.of(Kind::Note).next().unwrap().0;
    let set = |id, field, to: Value| vec![Step::set(id, field, to)];
    open.play().unwrap();
    played(&mut open, 1_000);

    // A person's is there at once, and an agent's once its bar has come.
    let mine = open.edit(set(level, "set.level", (-20.0).into()), person());
    let mine = mine.unwrap().unwrap().number;
    let softer = rendered(&mut open);
    assert!(softer != before);
    open.edit(set(note, "pitch", 70i64.into()), agent())
        .unwrap();
    let taken_back = open.edit(set(note, "vel", 1i64.into()), agent());
    let taken_back = taken_back.unwrap().unwrap().number;
    open.cancel(taken_back, by()).unwrap();
    assert!(!open.has_everything_landed());
    assert!(rendered(&mut open) == softer, "it's still waiting");
    played(&mut open, RATE as usize);
    assert!(open.has_everything_landed());
    let both = rendered(&mut open);
    assert!(both != softer);
    open.undo(mine, person()).unwrap();
    assert!(rendered(&mut open) != both);

    // The same as in a new program that's handed the finished song.
    assert!(open.has_everything_landed());
    let song = open.stage().song().clone();
    assert!(rendered(&mut open) == rendered(&mut a_new_one_with(&song)));
}

/// So a long render needn't keep anybody waiting for the song.
#[test]
fn a_render_goes_on_elsewhere_while_the_song_is_changed() {
    let mut open = open_short(1);
    let before = rendered(&mut open);
    let render = open.to_render();
    let level = own(&open, "Bass", Part::Level);
    let quieter = Step::set(level, "set.level", -30.0);
    open.edit(vec![quieter], person()).unwrap();
    let elsewhere = std::thread::spawn(move || {
        let mut sound = vec![];
        render.run(|piece| sound.extend_from_slice(piece)).unwrap();
        sound
    });
    assert!(rendered(&mut open) != before);
    assert!(elsewhere.join().unwrap() == before);
}

#[test]
fn after_an_edit_a_jump_and_a_new_start_play_the_finished_song() {
    let mut open = open(1);
    let level = own(&open, "Bass", Part::Level);
    open.play().unwrap();
    played(&mut open, 10_000);
    let step = Step::set(level, "set.level", -30.0);
    open.edit(vec![step], person()).unwrap();
    let song = open.stage().song().clone();
    let from = |at: Ticks| {
        let mut new = a_new_one_with(&song);
        new.jump(at).unwrap();
        new.play().unwrap();
        played(&mut new, 20_000)
    };

    // Right after the edit the jump would have to wait for that, and its notes would begin a little late.
    played(&mut open, 2_000);
    open.jump(BEAT).unwrap();
    played(&mut open, AHEAD);
    is_the_same_once_it_has_rung_out(&played(&mut open, 20_000), &from(BEAT));

    open.pause().unwrap();
    let at = open.sounding().at;
    open.play().unwrap();
    played(&mut open, AHEAD);
    is_the_same_once_it_has_rung_out(&played(&mut open, 20_000), &from(at));
    for nowhere in [Ticks(-1), Ticks(song::LONGEST + 1), Ticks(i64::MAX)] {
        assert!(open.jump(nowhere).is_err());
        is_in_step(&open);
    }
}

/// What an agent asked for on a bar: the sound is the old song up to that exact sample, and from there it's the song from the
/// other place, with the edit that landed on the same bar.
#[test]
fn a_cue_jumps_and_stops_on_the_exact_sample() {
    let [mut open, mut same] = [1, 1].map(open);
    let bar = open
        .stage()
        .time_map()
        .ticks_at_bar_beat(time::BarBeat { bar: 2, beat: 1.0 });
    let bar = bar.unwrap();
    let to_bar = open
        .stage()
        .time_map()
        .seconds(bar)
        .nearest_sample(RATE.into()) as usize;
    for each in [&mut open, &mut same] {
        each.play().unwrap();
        played(each, 1_000);
    }
    let level = own(&open, "Bass", Part::Level);
    let quieter = vec![Step::set(level, "set.level", -30.0)];
    let to = Ticks(5 * 960);
    let jump = vec![Act::Play { from: Some(to) }];
    open.cue("play from there", jump, agent()).unwrap();
    open.edit(quieter, agent()).unwrap();
    let song = open.stage().song().clone();
    let heard = played(&mut open, to_bar - 1_000 + 20_000);
    let (before, after) = heard.split_at(to_bar - 1_000);
    // The level is there by the bar, so it slides just before that.
    let left = played(&mut same, to_bar - 1_000);
    let slides = before.len() - 320;
    assert!(before[..slides] == left[..slides]);
    let mut new = a_new_one_with(&song);
    new.jump(to).unwrap();
    new.play().unwrap();
    // What sounded before the bar rings on over it, so it's only the same once that has faded. A sample early or late is much
    // further from it.
    let new_sound = played(&mut new, 20_000);
    let apart = |by: usize| {
        let pairs = after[10_000 + by..].iter().zip(&new_sound[10_000..]);
        let most = pairs.map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()));
        most.fold(0.0, f32::max)
    };
    assert!(apart(0) < apart(1) / 10.0, "{} {}", apart(0), apart(1));
    is_in_step(&open);
    assert_eq!(open.sounding().at, new.sounding().at);

    // On the next beat, because by the next bar the song is over.
    let stop = agent().at(When::Beat);
    open.cue("stop", vec![Act::Stop], stop).unwrap();
    let at = open.stage().waiting()[0].lands.unwrap();
    played(&mut open, 5 * RATE as usize);
    assert!(!open.sounding().is_playing);
    assert_eq!(open.sounding().at, at.song);
    assert!(loudest(&played(&mut open, 1_000)) < 0.001);
    // And it goes on from there. The bass is turned down by now, so it's not loud.
    open.cue("play", vec![Act::Play { from: None }], agent())
        .unwrap();
    let mut new = a_new_one_with(&song);
    new.jump(at.song).unwrap();
    new.play().unwrap();
    played(&mut open, AHEAD);
    let heard = played(&mut open, RATE as usize);
    is_the_same_once_it_has_rung_out(&heard, &played(&mut new, RATE as usize));
    assert!(loudest(&heard) > 0.001, "{}", loudest(&heard));
}

/// Someone pauses and plays again, and nothing stops it later because of what was asked before.
#[test]
fn a_persons_hand_takes_out_what_an_agent_would_do() {
    let mut open = open(1);
    link::Dawai::play(&mut open, by()).unwrap();
    played(&mut open, 1_000);
    let stop = open.cue("stop", vec![Act::Stop], agent().at(When::Bar));
    let stop = stop.unwrap().number;
    link::Dawai::pause(&mut open, by()).unwrap();
    assert!(open.stage().waiting().is_empty());
    link::Dawai::play(&mut open, by()).unwrap();
    played(&mut open, 3 * RATE as usize);
    assert!(open.sounding().is_playing);
    let who = Who::new("a1");
    assert_eq!(
        tools::Dawai::told(&mut open, &who),
        [(stop, stage::Told::PersonFirst)]
    );
    assert_eq!(tools::Dawai::told(&mut open, &who), []);
}

/// Each press is one entry with who pressed it, however many things it takes, and one that does nothing isn't there.
#[test]
fn what_a_person_presses_is_in_the_log() {
    let mut open = open(1);
    let presses = |open: &OpenSong| -> Vec<(Press, String, Vec<u64>)> {
        let noted = open.stage().log_since(0).filter_map(|entry| entry.noted);
        let presses = noted.filter_map(|noted| match noted.what {
            stage::What::Press(press) => {
                let who = noted.by.as_ref().expect("someone did").who.to_string();
                Some((press, who, noted.took_out.clone()))
            }
            _ => None,
        });
        presses.collect()
    };
    link::Dawai::pause(&mut open, by()).unwrap();
    assert_eq!(presses(&open), []);
    link::Dawai::play(&mut open, by()).unwrap();
    link::Dawai::play(&mut open, by()).unwrap();
    played(&mut open, 1_000);
    link::Dawai::jump(&mut open, Ticks(2 * 3840), by()).unwrap();
    played(&mut open, 30_000);
    let stop = open.cue("stop", vec![Act::Stop], agent().at(When::Bar));
    let stop = stop.unwrap().number;
    link::Dawai::pause(&mut open, by()).unwrap();
    let is = |press, out: &[u64]| (press, "p1".to_string(), out.to_vec());
    let all = [
        is(Press::Play, &[]),
        is(Press::Jump, &[]),
        is(Press::Pause, &[stop]),
    ];
    assert_eq!(presses(&open), all);
    // Nothing else moved the song, so nothing is said to have moved by itself.
    let mut noted = open.stage().log_since(0).filter_map(|entry| entry.noted);
    assert!(noted.all(|noted| noted.what != stage::What::Itself));
}

/// The bar line is right where the stop would land.
#[test]
fn a_person_who_jumps_onto_a_bar_isnt_stopped_there() {
    let mut open = open(1);
    link::Dawai::play(&mut open, by()).unwrap();
    played(&mut open, 1_000);
    open.cue("stop", vec![Act::Stop], agent()).unwrap();
    link::Dawai::jump(&mut open, Ticks(2 * 3840), by()).unwrap();
    played(&mut open, 3 * RATE as usize);
    assert!(open.sounding().is_playing && open.sounding().at > Ticks(2 * 3840));
}

#[test]
fn play_does_nothing_when_it_already_plays() {
    let [mut open, mut same] = [1, 1].map(open);
    for each in [&mut open, &mut same] {
        each.play().unwrap();
        played(each, 10_000);
    }
    open.play().unwrap();
    assert!(played(&mut open, 10_000) == played(&mut same, 10_000));
}

#[test]
fn a_pause_lets_it_ring_and_playing_goes_on_from_there() {
    let mut open = open(2);
    assert_eq!(
        loudest(&played(&mut open, 1_000)),
        0.0,
        "it isn't playing yet"
    );
    open.play().unwrap();
    open.play().unwrap(); // it is already
    played(&mut open, 5_000);
    open.pause().unwrap();
    open.pause().unwrap();
    let at = open.sounding();
    assert!(!at.is_playing && at.clips.is_empty());
    let rings = played(&mut open, 2 * RATE as usize);
    assert!(loudest(&rings[..100]) > 0.0);
    assert!(loudest(&rings[RATE as usize..]) < 0.001);
    assert_eq!(open.sounding(), at, "the song stands still");

    open.play().unwrap();
    assert_eq!(open.sounding().at, at.at);
    played(&mut open, 5_000);
    is_in_step(&open);
}

/// The same player goes on, so what still rings isn't cut. From where the song begins it's as if it had been started there.
#[test]
fn play_after_a_pause_cuts_nothing_that_rings() {
    let [mut open, mut same] = [1, 1].map(open);
    for each in [&mut open, &mut same] {
        each.play().unwrap();
        // In the middle of a note: this song has no echo, so all that rings is a note that's let go.
        played(each, 20_000);
        each.pause().unwrap();
        played(each, 100);
    }
    let at = open.sounding().at;
    open.play().unwrap();
    let rings = played(&mut same, 20_000);
    assert!(loudest(&rings[..AHEAD]) > 0.001, "nothing rings");
    // Up to where the song is heard again, to the sample.
    assert!(played(&mut open, AHEAD - 32) == rings[..AHEAD - 32]);
    played(&mut open, 32);
    let mut new = self::open(1);
    new.jump(at).unwrap();
    new.play().unwrap();
    let [heard, should] = [&mut open, &mut new].map(|each| played(each, 20_000));
    // Both together are what's heard now, so there's no click between them either. The limiter has nothing to do here.
    let over = heard.iter().zip(&should).zip(&rings[AHEAD..]);
    let apart = over.map(|((heard, new), rings)| (heard[0] - new[0] - rings[0]).abs());
    let apart = apart.fold(0.0, f32::max);
    assert!(apart < 0.01, "{apart}");
    is_the_same_once_it_has_rung_out(&heard, &should);
    is_in_step(&open);
}

/// A test song whose tune goes through an echo too, so that something rings for seconds.
fn with_an_echo() -> OpenSong {
    let mut open = open(1);
    echo::add(&mut open, 50.0);
    open
}

/// Over what rings on there's the song as if it had just been started there, and never more than the two together: nothing that
/// has been let go comes back.
#[test]
fn what_rings_never_comes_back_louder() {
    const LONG: usize = 4_800;
    for (jumps, gap) in [(false, 100), (false, 24_000), (true, 0)] {
        let [mut goes_on, mut stops, mut new] = [with_an_echo(), with_an_echo(), with_an_echo()];
        for each in [&mut goes_on, &mut stops] {
            each.play().unwrap();
            played(each, 60_000);
        }
        stops.pause().unwrap();
        let at = match jumps {
            true => Ticks(0),
            false => stops.sounding().at,
        };
        if jumps {
            goes_on.jump(at).unwrap();
        } else {
            goes_on.pause().unwrap();
            played(&mut goes_on, gap);
            goes_on.play().unwrap();
        }
        played(&mut stops, gap);
        new.jump(at).unwrap();
        new.play().unwrap();
        let [heard, rings, begins] = [&mut goes_on, &mut stops, &mut new].map(|each| {
            let sound = played(each, 20 * LONG);
            sound.chunks(LONG).map(loudest).collect::<Vec<_>>()
        });
        assert!(rings[1] > 0.001, "nothing rings: {rings:?}");
        for i in 0..heard.len() {
            // It begins a moment later than the new one, so what's next to it counts too.
            let near = |all: &[f32]| {
                let near = &all[i.saturating_sub(1)..(i + 2).min(all.len())];
                near.iter().fold(0.0, |most: f32, x| most.max(*x))
            };
            let most = near(&rings) + near(&begins);
            assert!(
                heard[i] <= 1.01 * most,
                "{jumps} {gap}, {i}: {} {most}",
                heard[i]
            );
        }
    }
}

/// The test song with an echo that never fades, or gets louder until the limiter holds it.
fn with_a_howl() -> OpenSong {
    let mut open = open(1);
    echo::add(&mut open, 110.0);
    open
}

/// The furthest from one sample to the next.
fn steepest(sound: &[[f32; 2]]) -> f32 {
    let steps = sound.windows(2).map(|w| (w[0][0] - w[1][0]).abs());
    steps.fold(0.0, f32::max)
}

#[test]
fn a_howl_is_cut_at_once_and_the_next_play_has_none_of_it() {
    let stop = || serde_json::json!({ "do": [{ "stop": true }], "when": "now" });
    for (by_agent, plays) in [(false, true), (false, false), (true, false)] {
        let mut open = with_a_howl();
        open.play().unwrap();
        let mut before = played(&mut open, 200_000);
        if !plays {
            // An agent's first stop lets it ring.
            match by_agent {
                true => drop(cues(&mut open, stop()).unwrap()),
                false => open.pause().unwrap(),
            }
            played(&mut open, 100_000);
            before = played(&mut open, 100_000);
            assert!(loudest(&before) > 0.05, "it doesn't howl");
        }
        match by_agent {
            true => assert!(cues(&mut open, stop()).unwrap().contains("is cut now")),
            false => link::Dawai::silence(&mut open, by()).unwrap(),
        }
        assert!(!open.sounding().is_playing);
        let after = played(&mut open, 50_000);
        let last = &before[before.len() - 10_000..];
        let all = [&last[last.len() - 1..], &after[..]].concat();
        let most = steepest(last) + loudest(last) / 100.0;
        assert!(steepest(&all) <= most, "a step: {} {most}", steepest(&all));
        assert_eq!(loudest(&after[480..]), 0.0, "10 ms later it's silent");
        // The next one begins like a song that has never played.
        let mut new = with_a_howl();
        new.jump(open.sounding().at).unwrap();
        for each in [&mut open, &mut new] {
            each.play().unwrap();
        }
        let [heard, should] = [&mut open, &mut new].map(|each| played(each, 20_000));
        let apart = heard.iter().zip(&should).map(|(a, b)| (a[0] - b[0]).abs());
        let apart = apart.fold(0.0, f32::max);
        assert!(apart < 0.001, "{apart}");
        is_in_step(&open);
    }
}

/// Only a stop that's asked for once the song stands still cuts.
#[test]
fn two_stops_at_one_moment_and_a_pause_after_a_stop_let_it_ring() {
    let stop = |when: &str| serde_json::json!({ "do": [{ "stop": true }], "when": when });
    let rings = |stops: usize, when: &str, pauses: bool| {
        let mut open = with_an_echo();
        open.play().unwrap();
        played(&mut open, 60_000);
        for _ in 0..stops {
            cues(&mut open, stop(when)).unwrap();
        }
        while open.stage().is_playing() {
            played(&mut open, 512);
        }
        if pauses {
            link::Dawai::pause(&mut open, by()).unwrap();
        }
        played(&mut open, 48_000)
    };
    let once = rings(1, "bar", false);
    assert!(loudest(&once[24_000..]) > 0.001, "nothing rings");
    assert!(rings(2, "bar", false) == once);
    assert!(rings(1, "bar", true) == once);
}

/// It's heard some 10 ms after Play here, so the first of these pauses come before that.
#[test]
fn a_pause_right_after_play_stands_still_and_stays_so() {
    for ms in [0, 1, 5, 9, 10, 20, 60] {
        let mut open = open(1);
        open.play().unwrap();
        played(&mut open, 30_000);
        open.pause().unwrap();
        played(&mut open, 1_000);
        let before = open.stage().now();
        open.play().unwrap();
        played(&mut open, ms * RATE as usize / 1_000);
        open.pause().unwrap();
        let at = open.stage().now();
        // Both clocks have gone on by what was heard, and that's nothing in the first three.
        let gone = at.song.0 - before.song.0;
        assert_eq!(gone, at.running.0 - before.running.0, "{ms} ms");
        assert!(gone >= 0 && (ms > 9 || gone == 0), "{ms} ms: {gone}");
        assert!(ms < 20 || gone > 0, "{ms} ms: {gone}");
        let rest = played(&mut open, 4 * RATE as usize);
        assert!(loudest(&rest[3 * RATE as usize..]) < 0.001, "{ms} ms");
        assert_eq!(open.sounding().at, at.song, "{ms} ms");
        open.play().unwrap();
        played(&mut open, 5_000);
        is_in_step(&open);
        assert!(open.sounding().at > at.song, "{ms} ms");
    }
}

/// The running clock and the song go back together at a pause. So a clip that's placed by one from the other stays in step.
#[test]
fn many_pauses_and_new_tempos_never_put_the_running_clock_out_of_step() {
    let mut open = open(1);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let tempo = tempo.unwrap().0;
    let apart = |open: &OpenSong| {
        let now = open.stage().now();
        now.running.0 - now.song.0
    };
    let before = apart(&open);
    for i in 0..40 {
        open.play().unwrap();
        played(&mut open, 1_000 + 333 * i);
        let bpm = Step::set(tempo, "bpm", 70.0 + 5.0 * i as f64);
        open.edit(vec![bpm], person()).unwrap();
        played(&mut open, 700);
        let playback = link::Dawai::playback(&open);
        assert_eq!(playback.running.0 - playback.at.0, before, "as it's heard");
        open.pause().unwrap();
        assert_eq!(open.stage().now().song, open.sounding().at);
        assert_eq!(apart(&open), before);
    }
    // A jump while it plays leaves out nothing, and the same player goes on.
    open.play().unwrap();
    played(&mut open, 5_000);
    let heard = link::Dawai::playback(&open).running;
    open.jump(Ticks(9_600)).unwrap();
    assert_eq!(link::Dawai::playback(&open).running, heard);
    played(&mut open, 5_000);
    let gone = link::Dawai::playback(&open).running.0 - heard.0;
    let at = open.sounding().at.0 - 9_600;
    assert!(at > 0 && at < gone, "{at} {gone}");
    is_in_step(&open);
}

/// With a limiter on the final mix, so plans have to wait for each other and some tempos share one.
#[test]
fn sixty_new_tempos_a_second_leave_the_sound_and_the_stage_in_step() {
    let mut open = open(1);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let tempo = tempo.unwrap().0;
    open.play().unwrap();
    let mut dice = Dice::new(5);
    for _ in 0..300 {
        let bpm = Step::set(tempo, "bpm", dice.whole(60, 200) as f64);
        open.edit(vec![bpm], person()).unwrap();
        played(&mut open, 800);
    }
    played(&mut open, 5_000);
    is_in_step(&open);
    let last = link::Dawai::playback(&open);
    assert_eq!(last.running.0 - last.at.0, 0);
    assert_eq!(open.how_are_you().refused, None);
}

/// Each of two edits that land close together is heard on its own moment, and none of them late.
#[test]
fn each_moment_gets_its_own_plan() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let levels: Vec<Id> = (records.of(Kind::Node))
        .filter(|(_, node)| node.get("is") == Some(&"level".into()))
        .map(|(id, _)| id)
        .collect();
    open.play().unwrap();
    played(&mut open, 1_000);
    for (level, when) in levels.iter().zip([When::Beat, When::Bar, When::AtBar(3)]) {
        let step = Step::set(*level, "set.level", -9.0);
        let ask = Ask::agent(by()).at(when);
        open.edit(vec![step], ask).unwrap();
    }
    let mut landed = vec![];
    for _ in 0..700 {
        landed.extend(open.go_on(512, |_| {}).unwrap());
    }
    assert_eq!(landed.len(), 3);
    assert_eq!(open.how_are_you().late, Default::default());
}

/// An edit for now lands at each distance before a bar on which a note begins that an edit there lets be heard. The note is
/// just as it would have been, and nothing is late but what was for now.
#[test]
fn an_edit_right_before_a_bar_leaves_what_lands_on_the_bar_whole() {
    // Not long before the bar.
    let from = Ticks(3 * 960 + 800);
    for limited in [true, false] {
        let play = |left: Option<i64>| {
            let mut open = open(1);
            let (limiter, _) = open.stage().song().records().final_mix_louder().unwrap();
            let bass = own(&open, "Bass", Part::Level);
            let [mute, tune] = [Part::Mute, Part::Level].map(|part| own(&open, "Tune", part));
            let steps = vec![
                Step::set(limiter, "on", limited),
                Step::set(bass, "set.level", -60.0),
                Step::set(mute, "set.mute", true),
            ];
            open.edit(steps, person()).unwrap();
            open.jump(from).unwrap();
            open.play().unwrap();
            let mut sound = played(&mut open, 1_000);
            let louder = Step::set(bass, "set.level", 0.0);
            open.edit(vec![louder], agent().at(When::Bar)).unwrap();
            let map = open.stage().time_map();
            let [from, bar] =
                [from, Ticks(3_840)].map(|at| map.seconds(at).nearest_sample(RATE.into()));
            let bar = bar - from;
            // Nobody hears this one, because its track is muted.
            if let Some(left) = left {
                let ahead = open.stage().played() - 1_000;
                sound.extend(played(&mut open, (bar - left - ahead - 1_000) as usize));
                let quieter = Step::set(tune, "set.level", -9.0);
                open.edit(vec![quieter], person()).unwrap();
            }
            let more = 12_000 - sound.len();
            sound.extend(played(&mut open, more));
            assert_eq!(open.how_are_you().late, Default::default(), "{left:?}");
            assert!(open.has_everything_landed());
            (sound, bar as usize)
        };
        let (whole, bar) = play(None);
        assert!(loudest(&whole[..bar - 320]) == 0.0);
        assert!(loudest(&whole[bar..bar + 4_000]) > 0.05);
        for left in (0..1_440)
            .step_by(96)
            .chain([1, 351, 352, 353, 495, 496, 497])
        {
            assert!(play(Some(left)).0 == whole, "{left} samples before the bar");
        }
    }
}

/// Up to where the jump is heard nothing changes. From there on what sounded is let go and rings, and the new place begins.
#[test]
fn a_jump_by_hand_cuts_nothing() {
    let [mut open, mut same] = [1, 1].map(open);
    for each in [&mut open, &mut same] {
        each.play().unwrap();
        played(each, 30_000);
    }
    open.jump(Ticks(5 * 960 + 100)).unwrap();
    assert!(played(&mut open, AHEAD - 32) == played(&mut same, AHEAD - 32));
    let heard = played(&mut open, 2_000);
    let step = |sound: &[[f32; 2]]| {
        let steps = sound.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        steps.fold(0.0, f32::max)
    };
    // A saw has steps of its own.
    assert!(step(&heard[..300]) < 2.0 * step(&played(&mut same, 20_000)));
    // Two in a row, and both before the first is heard: it's the last that counts.
    for to in [Ticks(960), Ticks(3 * 960)] {
        open.jump(to).unwrap();
    }
    played(&mut open, 4_000);
    is_in_step(&open);
    let at = open.sounding().at.0 - 3 * 960;
    assert!((0..200).contains(&at), "{at}");
}

/// It's heard some 10 ms after it's asked for here, so the first two pauses come before that.
#[test]
fn a_pause_right_after_a_jump_by_hand_stands_where_the_person_went() {
    let to = Ticks(5 * 960);
    for (ms, heard) in [(0, false), (5, false), (60, true)] {
        let mut open = open(1);
        open.play().unwrap();
        played(&mut open, 30_000);
        open.jump(to).unwrap();
        played(&mut open, ms * RATE as usize / 1_000);
        open.pause().unwrap();
        let at = open.sounding().at;
        let map = open.stage().time_map();
        let past = (map.seconds(at).0 - map.seconds(to).0) * f64::from(RATE);
        // Of the 60 ms it has played what's left after it was heard.
        let should = if heard { (2_880 - AHEAD) as f64 } else { 0.0 };
        assert!((past - should).abs() < 70.0, "{ms} ms: {past}");
        assert!(heard || at == to);
        // And Play goes on from there.
        open.play().unwrap();
        played(&mut open, 5_000);
        is_in_step(&open);
        assert!(open.sounding().at > at);
    }
}

/// The jump has to wait for the edit's plan, so it's heard later than it was meant for.
#[test]
fn a_jump_by_hand_that_comes_late_isnt_lost_by_a_pause_either() {
    let to = Ticks(5 * 960);
    let mut came = false;
    for ms in 0..=40 {
        let mut open = open(1);
        let level = own(&open, "Bass", Part::Level);
        open.play().unwrap();
        played(&mut open, 5_000);
        let quieter = Step::set(level, "set.level", -9.0);
        open.edit(vec![quieter], person()).unwrap();
        open.jump(to).unwrap();
        played(&mut open, ms * RATE as usize / 1_000);
        open.pause().unwrap();
        let at = open.sounding().at;
        assert!(
            (to..Ticks(to.0 + 60)).contains(&at),
            "after {ms} ms: {at:?}"
        );
        came |= at > to;
    }
    assert!(came, "it was heard in the end");
}

/// What waits for a bar is there when someone jumps right onto one.
#[test]
fn what_waits_for_a_bar_comes_with_a_jump_onto_one() {
    let mut open = open(1);
    let level = own(&open, "Bass", Part::Level);
    open.play().unwrap();
    played(&mut open, 10_000);
    let quieter = Step::set(level, "set.level", -30.0);
    open.edit(vec![quieter], agent()).unwrap();
    open.jump(Ticks(3_840)).unwrap();
    assert!(open.has_everything_landed());
    played(&mut open, 5_000);
    assert_eq!(open.how_are_you().late, Default::default());
}

/// The loop is turned on and off, and its ends move, many times while it plays.
#[test]
fn however_often_another_stretch_goes_round_the_stage_and_the_sound_agree() {
    let mut open = open_short(1);
    open.play().unwrap();
    let mut dice = Dice::new(5);
    let mut back = 0;
    for i in 0..150 {
        let here = open.stage().now().song.0;
        let from = (here - dice.whole(0, 900)).max(0);
        let round = (Ticks(from), Ticks(here + dice.whole(1, 600)));
        goes_round(&mut open, Some(round).filter(|_| i % 3 > 0));
        // Long enough for that to be heard.
        played(&mut open, dice.whole(1_500, 9_000) as usize);
        let heard = link::Dawai::playback(&open);
        let (now, course) = (open.stage().now(), open.stage().course());
        let ahead = now.running.0 - heard.running.0;
        assert!((0..=56).contains(&ahead), "{ahead} ticks ahead after {i}");
        let should = course.place_of(heard.running, open.stage().time_map()).1;
        assert_eq!(heard.at, should, "after {i}");
        back = back.max(heard.running.0 - heard.at.0);
    }
    assert!(back > 5_000, "it hardly ever went round");
    assert_eq!(open.how_are_you().refused, None);
}

/// The bars and the sound change together, and the same player goes on.
#[test]
fn a_new_tempo_while_it_plays_is_heard_at_once_and_in_step() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let tempo = records.of(Kind::Tempo).next().unwrap().0;
    open.play().unwrap();
    played(&mut open, 10_000);
    let before = open.sounding().at;
    let step = Step::set(tempo, "bpm", 200.0);
    open.edit(vec![step], person()).unwrap();
    assert!((open.sounding().at.0 - before.0).abs() <= 1);
    is_in_step(&open);
    played(&mut open, 48_000);
    let gone = open.sounding().at.0 - before.0;
    assert!(
        (gone - 3_200).abs() <= 20,
        "{gone}: 200 beats a minute for a second"
    );
    is_in_step(&open);
}

/// One that an agent asks for at a bar comes in the middle of what's played in one go.
#[test]
fn a_new_tempo_at_a_bar_keeps_the_stage_and_the_sound_together() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let tempo = records.of(Kind::Tempo).next().unwrap().0;
    open.play().unwrap();
    // Right on a bar it would land at once.
    played(&mut open, 1_000);
    open.edit(vec![Step::set(tempo, "bpm", 180.0)], agent())
        .unwrap();
    assert!(!open.has_everything_landed());
    played(&mut open, 4 * RATE as usize);
    assert!(open.has_everything_landed());
    is_in_step(&open);
}

/// The same for the bars.
#[test]
fn a_new_signature_while_it_plays_moves_the_bars() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let signature = records.of(Kind::Signature).next().unwrap().0;
    open.play().unwrap();
    open.jump(Ticks(3 * 960)).unwrap();
    played(&mut open, 2 * AHEAD);
    let place = |open: &OpenSong| {
        (
            open.sounding().place.bar,
            open.sounding().place.beat.floor(),
        )
    };
    assert_eq!(place(&open), (1, 4.0));
    let step = Step::set(signature, "top", 3);
    open.edit(vec![step], person()).unwrap();
    // It's told once it's heard.
    played(&mut open, 2_400);
    assert_eq!(place(&open), (2, 1.0));
}

#[test]
fn new_bars_are_not_heard() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let signature = records.of(Kind::Signature).next().unwrap().0;
    open.play().unwrap();
    let mut other = a_new_one_with(open.stage().song());
    other.play().unwrap();
    assert!(played(&mut open, 10_000) == played(&mut other, 10_000));
    // What rings goes on ringing, so it's still the same player.
    let step = Step::set(signature, "top", 3);
    open.edit(vec![step], person()).unwrap();
    assert!(played(&mut open, 60_000) == played(&mut other, 60_000));
    let apart = open.sounding().at.0 - open.stage().now().song.0;
    assert!(apart.abs() <= 20, "{apart} ticks");
}

/// In samples, for the first test song at 91 beats a minute.
fn beats(count: f64) -> usize {
    (count * 60.0 / 91.0 * f64::from(RATE)) as usize
}

#[test]
fn what_is_edited_while_it_plays_is_heard_and_then_it_is_the_finished_song() {
    is_the_finished_song(1..=1);
}

/// A test of its own, so that both run side by side.
#[test]
fn what_is_edited_while_it_plays_becomes_the_finished_song_with_other_edits() {
    is_the_finished_song(2..=2);
}

#[test]
#[ignore = "checks/deep/song-open-random-sessions runs it"]
fn what_is_edited_while_it_plays_becomes_the_finished_song_all_of_it() {
    is_the_finished_song(1..=40);
}

fn is_the_finished_song(seeds: std::ops::RangeInclusive<u64>) {
    for seed in seeds {
        let mut dice = Dice::new(seed);
        let mut open = open(1);
        let before = rendered(&mut open);
        let level = own(&open, "Bass", Part::Level);
        let records = open.stage().song().records();
        let of = |kind, is: &str| {
            let mut all = records.of(kind);
            let found = all.find(|(_, one)| one.get("is") == Some(&is.into()));
            found.unwrap().0
        };
        let filter = of(Kind::Node, "filter");
        let notes: Vec<Id> = records.of(Kind::Note).map(|(id, _)| id).collect();
        open.play().unwrap();
        let mut heard = vec![];
        // All of it in the first three beats. The second time round, from the fourth on, is the finished song.
        let mut edits = 0;
        while heard.len() < beats(3.0) {
            let much = dice.whole(1, 3_000) as usize;
            heard.extend(played(&mut open, much));
            let note = dice.pick(notes.iter().copied()).unwrap();
            let step = match dice.whole(1, 4) {
                1 => Step::set(level, "set.level", dice.whole(-20, 0) as f64),
                2 => Step::set(filter, "set.cutoff", dice.whole(200, 4_000) as f64),
                3 => Step::set(note, "pitch", dice.whole(40, 70)),
                _ => Step::set(note, "vel", dice.whole(1, 127)),
            };
            open.edit(vec![step], person()).unwrap();
            edits += 1;
        }
        assert!(edits > 20);
        let finished = rendered(&mut open);
        let left = finished.len() - heard.len();
        heard.extend(played(&mut open, left));
        let apart = |other: &[[f32; 2]], from: usize, to: usize| {
            let pairs = heard[from..to].iter().zip(&other[from..to]);
            pairs.fold(0.0, |most: f32, (a, b)| most.max((a[0] - b[0]).abs()))
        };
        assert!(apart(&before, 0, beats(3.0)) > 0.02, "nothing was heard");
        assert!(apart(&before, beats(4.5), beats(8.0)) > 0.02);
        // What still rings or slides from before is over by then, and the limiter has let go.
        let left = apart(&finished, beats(4.5), beats(8.0));
        assert!(left < 1e-3, "seed {seed}: {left} apart");
    }
}

/// Makes the sound 80 ms late.
mod slow {
    use kit::*;
    node! {
        id: "test_slow", name: "Slow", about: "Only for tests.", takes: [sound], gives: Sound, delays: 80.0 ms,
        settings: {}
    }
    pub struct State<const V: usize>(Vec<Stereo<V>>, usize);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State(vec![Stereo::SILENCE; rate.samples(80.0)], 0)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            for x in &mut io.sound {
                std::mem::swap(x, &mut self.0[self.1]);
                self.1 = (self.1 + 1) % self.0.len();
            }
        }
    }
}

/// Puts one after everything on a track, right before its mute.
fn slow_down(open: &mut OpenSong) {
    let mute = own(open, "Bass", Part::Mute);
    let records = open.stage().song().records();
    let track = records.get(mute).unwrap().owner().unwrap();
    let mut cables = records.of(Kind::Cable);
    let last = cables.find(|(_, cable)| cable.get("to") == Some(&mute.into()));
    let last = last.unwrap().0;
    drop(cables);
    let (slow, cable) = open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let node: [(&str, Value); 4] = [
        ("in", track.into()),
        ("is", "test_slow".into()),
        ("name", "Slow".into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", slow.into()),
        ("to", mute.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![
        Step::make(slow, node),
        Step::make(cable, ends),
        Step::set(last, "to", slow),
    ];
    open.edit(steps, person()).unwrap();
}

/// The stage runs ahead by what the nodes delay too, so the plan is there in time.
#[test]
fn a_note_that_lands_on_its_own_bar_is_heard_however_much_the_nodes_delay() {
    for is_slow in [false, true] {
        let mut open = open(1);
        if is_slow {
            slow_down(&mut open);
        }
        // Only the first note of the bass is left, and it's silent until bar 2.
        let records = open.stage().song().records();
        let notes: Vec<_> = records.of(Kind::Note).map(|(id, _)| id).collect();
        let away = notes[1..].iter().map(|id| Step::Remove(*id));
        open.edit(away.collect(), person()).unwrap();
        let clip = open.stage().song().records().get(notes[0]).unwrap();
        let clip = clip.owner().unwrap();
        // It's moved to the second bar, which is the second time round, when that bar comes.
        open.edit(vec![Step::set(clip, "at", Ticks(100 * 960))], person())
            .unwrap();
        open.play().unwrap();
        // Right on a bar it would land at once, and so would a clip that's silent until then. A knob makes all of it wait.
        let mut heard = played(&mut open, 1_000);
        let mut nodes = open.stage().song().records().of(Kind::Node);
        let filter = nodes.find(|(_, node)| node.get("is") == Some(&"filter".into()));
        let filter = filter.unwrap().0;
        drop(nodes);
        let steps = vec![
            Step::set(clip, "at", Ticks(4 * 960)),
            Step::set(filter, "set.cutoff", 410.0),
        ];
        open.edit(steps, agent()).unwrap();
        assert!(!open.has_everything_landed());
        heard.extend(played(&mut open, beats(6.0)));
        let first = heard.iter().position(|x| x[0].abs() > 1e-4);
        let first = first.expect("it's heard");
        let late = first as i64 - beats(4.0) as i64;
        // Right on its beat, but for what the sound needs to rise. It may come up to a block early.
        let most = 100;
        assert!((-64..most).contains(&late), "{late} samples late");
    }
}

#[test]
fn it_says_what_is_sounding() {
    let mut open = open(1);
    let records = open.stage().song().records();
    let clips: Vec<Id> = records.of(Kind::Clip).map(|(id, _)| id).collect();
    // The second clip only comes in at beat 4, on the second bar.
    let step = Step::set(clips[1], "at", Ticks(4 * 960));
    open.edit(vec![step], person()).unwrap();
    open.play().unwrap();
    let now = open.sounding();
    assert_eq!((now.place.bar, now.place.beat), (1, 1.0));
    assert_eq!((now.is_playing, now.clips), (true, vec![clips[0]]));
    for (at, bar, beat, playing) in [
        (Ticks(4 * 960 + 480), 2, 1.5, &clips[..]),
        (Ticks(8 * 960), 3, 1.0, &clips[1..]),
        (Ticks(12 * 960), 4, 1.0, &[]),
    ] {
        open.jump(at).unwrap();
        played(&mut open, 2 * AHEAD);
        let now = open.sounding();
        assert_eq!(now.place.bar, bar);
        assert!((beat..beat + 0.1).contains(&now.place.beat), "{now:?}");
        assert_eq!(now.clips, playing);
    }
}

/// A node that goes wrong as soon as it plays.
mod broken {
    use kit::*;
    node! {
        id: "test_broken", name: "Broken", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
        }
    }
}

/// The first is a node of this sort on the bass, where the sound goes through. The second is the cable from it.
fn with_a_broken_node(open: &mut OpenSong, is: &'static str) -> (Id, Id) {
    with_a_node_called(open, is, "Broken")
}

fn with_a_node_called(open: &mut OpenSong, is: &'static str, name: &str) -> (Id, Id) {
    let mute = own(open, "Bass", Part::Mute);
    let (broken, cable) =
        open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let track = open.stage().song().records().get(mute).unwrap().owner();
    let node: [(&str, Value); 4] = [
        ("in", track.unwrap().into()),
        ("is", is.into()),
        ("name", name.into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", broken.into()),
        ("to", mute.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(broken, node), Step::make(cable, ends)];
    open.edit(steps, person()).unwrap();
    (broken, cable)
}

#[test]
fn it_says_how_it_goes_and_what_it_cannot_know() {
    let mut open = open(1);
    let health = open.how_are_you();
    assert!(!health.is_saved && health.off.is_empty());
    let unknown = (health.dropouts, health.longest_wait, health.memory_reserved);
    assert_eq!(unknown, (None, None, None), "only a sound device can tell");

    let (broken, _) = with_a_broken_node(&mut open, "test_broken");
    open.play().unwrap();
    assert!(
        loudest(&played(&mut open, 10_000)) > 0.0,
        "the rest plays on"
    );
    for _ in 0..2 {
        let off = open.how_are_you().off;
        assert_eq!(off.iter().map(|off| off.node).collect::<Vec<_>>(), [broken]);
    }
    let went = open.to_render().run(|_| {}).unwrap();
    assert_eq!(went.off, open.how_are_you().off);
}

fn looks(open: &mut OpenSong, at: serde_json::Value) -> String {
    let mut call = tools::Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: at.as_object().unwrap(),
        here: &[],
        dawai: open,
    };
    tools::look(&mut call).unwrap()
}

#[test]
fn an_agent_reads_which_node_failed_until_that_is_over() {
    use serde_json::json;
    let mut open = open(1);
    let (broken, cable) = with_a_broken_node(&mut open, "test_broken");
    let line = "Failed while it played, and switched off: Bass/Broken.";
    let why = "It failed while it played, and is switched off: what came out of it wasn't sound, or was far too loud";
    assert!(!looks(&mut open, json!({})).contains("Failed while"));
    open.play().unwrap();
    played(&mut open, 10_000);
    let says = looks(&mut open, json!({}));
    assert!(says.contains(line), "{says}");
    for at in ["bass", "bass/broken"] {
        let says = looks(&mut open, json!({ "at": [at] }));
        assert_eq!(says.matches(why).count(), 1, "{says}");
    }
    // Something else about the song changes, and it stays off.
    let level = own(&open, "Bass", Part::Level);
    let quieter = Step::set(level, "set.level", -6.0);
    open.edit(vec![quieter], person()).unwrap();
    played(&mut open, 10_000);
    assert!(looks(&mut open, json!({})).contains(line));
    // Switched off by somebody, it isn't off because it failed any more. Switched on again, it fails again.
    for on in [false, true] {
        let switch = Step::set(broken, "on", on);
        open.edit(vec![switch], person()).unwrap();
        played(&mut open, 10_000);
        assert_eq!(looks(&mut open, json!({})).contains(line), on);
    }
    let gone = vec![Step::Remove(cable), Step::Remove(broken)];
    open.edit(gone, person()).unwrap();
    assert!(!looks(&mut open, json!({})).contains("Failed while"));
    played(&mut open, 10_000);
    assert_eq!(open.how_are_you().off, []);
}

/// Breaks as long as its switch is on, and lets the sound through if not.
mod breaks_when_told {
    use kit::*;
    node! {
        id: "test_fragile", name: "Fragile", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: { bad: Switch = true, "Whether it breaks."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            if set.bad.at(0) {
                io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
            }
        }
    }
}

fn starts_again(open: &mut OpenSong, node: &str, when: Option<&str>) -> Result<String, String> {
    let when = when.unwrap_or("now");
    let restart = serde_json::json!({ "do": [{ "restart": node }], "when": when });
    cues(open, restart)
}

fn cues(open: &mut OpenSong, fields: serde_json::Value) -> Result<String, String> {
    let mut call = tools::Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().unwrap(),
        here: &[],
        dawai: open,
    };
    tools::cue(&mut call).map_err(|no| no.to_string())
}

fn is_told(open: &mut OpenSong) -> Vec<tools::Tried> {
    tools::Dawai::tried(open, &Who::new("a1"))
}

#[test]
fn a_failed_node_is_started_again_once_and_it_is_said_how_that_went() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    let no = starts_again(&mut open, "bass/broken", None).unwrap_err();
    assert!(no.contains("hasn't failed"), "{no}");
    open.play().unwrap();
    played(&mut open, 10_000);

    // It fails again at once.
    let says = starts_again(&mut open, "bass/broken", None).unwrap();
    assert!(says.contains("is done: restart Bass/Broken."), "{says}");
    played(&mut open, 10_000);
    let all = is_told(&mut open);
    let why = Some(tools::WhyFailed::NotSound);
    assert_eq!((all.len(), &all[0].went[..]), (1, &[(broken, why)][..]));
    played(&mut open, 100_000);
    assert_eq!(is_told(&mut open), [], "nothing starts it a second time");
    assert_eq!(open.how_are_you().off.len(), 1);

    // It's made well, which doesn't start it. Its track is named this time, and the next bar.
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    played(&mut open, 10_000);
    assert_eq!(open.how_are_you().off.len(), 1);
    for _ in 0..2 {
        let says = starts_again(&mut open, "bass", Some("bar")).unwrap();
        assert!(
            says.contains(
                "restart what failed on Bass. Your next reply after that says whether it runs."
            ),
            "{says}"
        );
    }
    played(&mut open, 200_000);
    let went: Vec<_> = is_told(&mut open).into_iter().map(|one| one.went).collect();
    // Both land on the same bar line and in the same plan, so both are about that one try.
    assert_eq!(went, [vec![(broken, None)], vec![(broken, None)]]);
    assert_eq!(open.how_are_you().off, []);
    assert!(starts_again(&mut open, "bass", None).is_err());

    // It breaks much later. That's told too, once.
    let bad = Step::set(broken, "set.bad", true);
    open.edit(vec![bad], person()).unwrap();
    played(&mut open, 10_000);
    assert_eq!(is_told(&mut open).len(), 1);
    played(&mut open, 10_000);
    assert_eq!(is_told(&mut open), []);
}

/// Doing it again would cut what it plays.
#[test]
fn a_node_that_runs_again_by_then_is_left_alone() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    open.play().unwrap();
    played(&mut open, 10_000);
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    starts_again(&mut open, "bass/broken", Some("bar")).unwrap();
    starts_again(&mut open, "bass/broken", None).unwrap();
    played(&mut open, 200_000);
    let went: Vec<_> = is_told(&mut open).into_iter().map(|one| one.went).collect();
    // First the one that was for now. When the bar came there was nothing left to do.
    assert_eq!(went, [vec![(broken, None)], vec![]]);
}

#[test]
fn after_a_pause_play_gives_a_failed_node_another_try() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    open.play().unwrap();
    played(&mut open, 10_000);
    assert_eq!(open.how_are_you().off.len(), 1);
    open.pause().unwrap();
    played(&mut open, 1_000);
    let says = starts_again(&mut open, "bass/broken", None).unwrap();
    let nothing =
        "Nothing is playing, so nothing was done. Bass/Broken gets another try with the next play.";
    assert_eq!(says, nothing);
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    open.play().unwrap();
    played(&mut open, 10_000);
    assert_eq!(open.how_are_you().off, []);
}

/// A track's two failed nodes are started again, one fails at once and is started again before the first restart has said how
/// it went. The first then doesn't say that it runs (#794).
#[test]
fn a_restart_does_not_say_that_a_node_runs_which_failed_and_was_started_once_more() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    let (other, _) = with_a_node_called(&mut open, "test_fragile", "Other");
    open.play().unwrap();
    played(&mut open, 10_000);
    assert_eq!(open.how_are_you().off.len(), 2);
    let well = Step::set(other, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    starts_again(&mut open, "bass", None).unwrap();
    // Far less than the quarter of a second after which it's said to run.
    played(&mut open, 2_000);
    assert_eq!(is_told(&mut open), []);
    assert_eq!(open.how_are_you().off.len(), 1);
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    starts_again(&mut open, "bass/broken", None).unwrap();
    played(&mut open, 100_000);
    let all = is_told(&mut open);
    let once_more: Vec<_> = all.iter().map(|one| one.once_more.clone()).collect();
    assert_eq!(once_more, [vec![broken], vec![]]);
    let went: Vec<_> = all.into_iter().map(|one| one.went).collect();
    let why = Some(tools::WhyFailed::NotSound);
    let first = vec![(broken, why), (other, None)];
    assert_eq!(went, [first, vec![(broken, None)]]);
    assert_eq!(open.how_are_you().off, []);
}

/// It was asked for the next bar and promised a word. The song stops before that and is moved to where a bar begins, so it
/// lands with the next Play (#794).
#[test]
fn a_restart_that_lands_with_the_next_play_still_says_how_it_went() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    open.play().unwrap();
    played(&mut open, 10_000);
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    let says = starts_again(&mut open, "bass/broken", Some("bar")).unwrap();
    assert!(says.contains("Your next reply after that says"), "{says}");
    open.pause().unwrap();
    open.jump(Ticks(4 * 3_840)).unwrap();
    assert_eq!(is_told(&mut open), []);
    open.play().unwrap();
    assert!(open.stage().waiting().is_empty(), "it landed with Play");
    played(&mut open, 20_000);
    let went: Vec<_> = is_told(&mut open).into_iter().map(|one| one.went).collect();
    assert_eq!(went, [vec![(broken, None)]]);
    assert_eq!(open.how_are_you().off, []);
    played(&mut open, 100_000);
    assert_eq!(is_told(&mut open), [], "it's said once");
}

/// The same after Shift Space, which leaves no player. The next one begins with every node anew, so nothing is off by then.
#[test]
fn a_restart_that_lands_with_play_after_a_silence_says_there_was_nothing_to_do() {
    let mut open = open(1);
    let (broken, _) = with_a_broken_node(&mut open, "test_fragile");
    open.play().unwrap();
    played(&mut open, 10_000);
    let well = Step::set(broken, "set.bad", false);
    open.edit(vec![well], person()).unwrap();
    starts_again(&mut open, "bass/broken", Some("bar")).unwrap();
    open.silence();
    open.jump(Ticks(4 * 3_840)).unwrap();
    assert_eq!(is_told(&mut open), []);
    open.play().unwrap();
    assert!(open.stage().waiting().is_empty(), "it landed with Play");
    played(&mut open, 20_000);
    let went: Vec<_> = is_told(&mut open).into_iter().map(|one| one.went).collect();
    assert_eq!(went, [vec![]]);
    assert_eq!(open.how_are_you().off, []);
}

#[test]
fn without_anything_to_move_the_clock_it_does_not_play() {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Nothing);
    let why = open.play().unwrap_err();
    assert!(why.contains("there's no sound device"), "{why}");
    assert!(open.go_on(100, |_| {}).is_err());
    assert!(!open.sounding().is_playing);
    assert!(
        loudest(&rendered(&mut open)) > 0.05,
        "it renders all the same"
    );
}

#[test]
fn a_song_with_nothing_in_it_is_silent() {
    let mut open = OpenSong::new(Song::new(translator::nodes()), Moves::Steps);
    let sound = rendered(&mut open);
    assert_eq!((sound.len(), loudest(&sound)), (2 * RATE as usize, 0.0));
    open.play().unwrap();
    assert_eq!(loudest(&played(&mut open, 1_000)), 0.0);
}

#[test]
fn every_test_song_is_its_own_and_can_be_heard() {
    let mut all: Vec<Vec<[f32; 2]>> = vec![];
    for number in [0, 1, 2, 3, 100, 101, u32::MAX] {
        let mut open = open(number);
        open.play().unwrap();
        let sound = played(&mut open, 12_000);
        assert!(loudest(&sound) > 0.05, "{number}");
        assert!(!all.contains(&sound), "{number}");
        all.push(sound);
    }
}

/// Its last notes ring for a moment after the clip.
#[test]
fn it_ends_two_seconds_after_the_last_sound_that_is_heard() {
    let ends_right = |open: &mut OpenSong, beats: f64| {
        let clip = (beats * 60.0 / FAST * f64::from(RATE)).round() as usize;
        let sound = rendered(open);
        let is_heard = |sample: &[f32; 2]| sample.iter().any(|x| x.abs() > 0.001);
        let last = 1 + sound.iter().rposition(is_heard).unwrap();
        assert_eq!(sound.len(), last.max(clip) + 2 * RATE as usize);
        assert!(last < clip + 480, "it rings for {} samples", last - clip);
    };
    let mut open = open_short(1);
    ends_right(&mut open, 8.0);
    // The other one goes on for four beats more.
    let clip = open.stage().song().records().of(Kind::Clip).last();
    let later = Step::set(clip.unwrap().0, "at", Ticks(4 * 960));
    open.edit(vec![later], person()).unwrap();
    ends_right(&mut open, 12.0);
}

/// A clip across it is cut there, and a file and playing agree about that and about what's after it. What somebody set is the
/// same sound as clips that end there, and a set end that's later is the same file as an empty clip that ends there.
#[test]
fn a_song_ends_where_it_is_set_to_when_it_is_played_and_in_its_file() {
    let ends = |open: &mut OpenSong, beats: f64| {
        let end = Step::set(Id::SONG, "end", Ticks::from_quarters(beats));
        open.edit(vec![end], person()).unwrap();
    };
    let mut open = open_short(1);
    let whole = rendered(&mut open);
    ends(&mut open, 6.0);
    let cut = rendered(&mut open);
    let end = (6.0 * 60.0 / FAST * f64::from(RATE)).round() as usize;
    assert!(cut.len() < whole.len() && cut.len() >= end + 2 * RATE as usize);
    // The limiter is 3 ms late, and hears as much ahead.
    assert!(cut[..end - 480] == whole[..end - 480]);
    assert!(loudest(&cut[end - 4_800..end]) > 0.01);
    assert!(loudest(&cut[end + RATE as usize..]) < 0.001);
    open.play().unwrap();
    assert!(played(&mut open, cut.len()) == cut);

    // Eight beats of clips, and an end at 20.
    let mut open = open_short(1);
    ends(&mut open, 20.0);
    let set = rendered(&mut open);
    let mut open = open_short(1);
    let track = open.stage().song().records().of(Kind::Clip).next();
    let track = track.unwrap().1.get("in").unwrap().clone();
    let empty = open.make_steps(|song| song.new_id(Kind::Clip));
    let fields: [(&str, Value); 6] = [
        ("in", track),
        ("name", "Nothing".into()),
        ("loop", Ticks(960).into()),
        ("from", Ticks(0).into()),
        ("at", Ticks::from_quarters(16.0).into()),
        ("for", Ticks::from_quarters(4.0).into()),
    ];
    open.edit(vec![Step::make(empty, fields)], person())
        .unwrap();
    assert!(rendered(&mut open) == set && set.len() > whole.len());
}

#[test]
fn whoever_joins_is_on_the_list_once() {
    let mut open = open(1);
    let one = Who::new("a1");
    open.joins(&one, "Moss");
    open.joins(&one, "Pico");
    // Someone else can't have a name that's taken.
    open.joins(&Who::new("a2"), "Moss");
    let all = link::Dawai::people(&open);
    let all: Vec<_> = all.iter().map(|one| (&*one.name, one.is_person)).collect();
    assert_eq!(all, [("You", true), ("Pico", false), ("Moss 2", false)]);
}

/// Who listens keeps the music. Where nobody asked to hear it, only an agent can have started it.
#[test]
fn stopping_the_agents_ends_a_silent_song_and_not_one_thats_heard() {
    for is_heard in [false, true] {
        let mut open = open(1);
        let play = vec![Act::Play { from: None }];
        open.cue("play", play, agent()).unwrap();
        played(&mut open, 1_000);
        if is_heard {
            open.play_aloud().unwrap();
        }
        let level = own(&open, "Bass", Part::Level);
        let quieter = vec![Step::set(level, "set.level", -30.0)];
        open.edit(quieter, agent()).unwrap();
        played(&mut open, 1_000);
        let stopped = open.stop_agents(by()).unwrap();
        assert_eq!((stopped.cancelled.len(), stopped.song), (1, !is_heard));
        assert_eq!(open.stage().is_playing(), is_heard);
        assert!(open.has_everything_landed());
        // It sounds as if the edit had never been, or not at all.
        let mut same = a_new_one_with(&test_song(1).unwrap());
        same.play().unwrap();
        played(&mut same, 2_000);
        let [sound, as_it_was] = [&mut open, &mut same].map(|open| played(open, 200_000));
        if is_heard {
            assert!(loudest(&sound) > 0.01 && sound == as_it_was);
        } else {
            assert!(loudest(&sound[100_000..]) < 0.01, "{}", loudest(&sound));
        }
    }
}
