//! With the song stopped, a person's hand is heard at once on whatever still rings (#1164), and so is every edit, whoever's it is
//! (#2108). It's all judged by the sound itself.
use dawai::{Moves, OpenSong, test_song};
use link::{Dawai, TryNote};
use song::{By, Id, Kind, Part, Step, Value, Who};
use stage::{Act, Ask, When};
use time::Ticks;

#[path = "common/echo.rs"]
mod echo;

/// A tenth of a second.
const PIECE: usize = 4_800;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn drag(name: &str) -> Ask {
    Ask::person(by()).in_group(name)
}

fn played(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

/// The furthest from one sample to the next, on either side.
fn steepest(sound: &[[f32; 2]]) -> f32 {
    let steps = sound
        .windows(2)
        .flat_map(|w| [0, 1].map(|i| w[1][i] - w[0][i]));
    steps.fold(0.0, |most, step| step.abs().max(most))
}

/// How far apart two sounds are at most.
fn apart(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    let pairs = a.as_flattened().iter().zip(b.as_flattened());
    pairs.fold(0.0, |most, (a, b)| (a - b).abs().max(most))
}

fn node(open: &OpenSong, is: &str) -> Id {
    let mut nodes = open.stage().song().records().of(Kind::Node);
    let found = nodes.find(|(_, node)| node.get("is") == Some(&is.into()));
    found.unwrap().0
}

fn tune(open: &OpenSong) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    tracks.find(|id| records.name(*id) == Some("Tune")).unwrap()
}

fn tunes_level(open: &OpenSong) -> Id {
    let records = open.stage().song().records();
    records.own_node(tune(open), Part::Level).unwrap()
}

/// A test song with an echo on its tune.
fn with_an_echo(feedback: f64) -> OpenSong {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    echo::add(&mut open, feedback);
    open
}

/// A macro on the tune's track that stands at 100 % and moves these settings by so much.
fn add_a_macro(open: &mut OpenSong, moves: &[(Id, &'static str, f64)]) -> Id {
    let track = tune(open);
    let knob = open.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", track.into()),
        ("is", "macro".into()),
        ("name", "Ride".into()),
        ("on", true.into()),
        ("set.value", 100.0.into()),
    ];
    let mut steps = vec![Step::make(knob, fields)];
    for (to, into, amount) in moves {
        let cable = open.make_steps(|song| song.new_id(Kind::Cable));
        let ends = [
            ("from", knob.into()),
            ("to", (*to).into()),
            ("into", (*into).into()),
            ("amount", (*amount).into()),
        ];
        steps.push(Step::make(cable, ends));
    }
    open.edit(steps, Ask::person(by())).unwrap();
    knob
}

/// It plays for a while, the person presses Pause, and it rings.
fn stopped(open: &mut OpenSong) -> Vec<[f32; 2]> {
    open.play().unwrap();
    played(open, 100_000);
    open.pause().unwrap();
    played(open, 48_000)
}

/// A hand goes evenly from one value to another in half a second, sixty moves a second, and lets go there. Gives what's heard.
fn drags(open: &mut OpenSong, node: Id, id: &str, (from, to): (f64, f64)) -> Vec<[f32; 2]> {
    let field = format!("set.{id}");
    let step = |x: f64| Step::set(node, field.clone(), x);
    let mut heard = vec![];
    for i in 1..=30 {
        let x = from + (to - from) * f64::from(i) / 30.0;
        open.turns(vec![step(x)], drag("drag")).unwrap();
        heard.extend(played(open, 800));
    }
    let edits = |open: &OpenSong| open.stage().song().since(0).count();
    let before = edits(open);
    open.lets_go(vec![step(to)], drag("drag")).unwrap();
    assert_eq!(edits(open), before + 1, "it's one edit");
    let stored = open.stage().song().records().value(node, &field);
    assert_eq!(stored.and_then(|x| x.number()), Some(to));
    heard
}

/// A tail that grows by itself, turned down by whatever this makes: it dies away, with no click, and Play brings none of it back.
fn dies_away(turned: impl FnOnce(&mut OpenSong) -> (Id, &'static str, (f64, f64)), feedback: f64) {
    let mut open = with_an_echo(feedback);
    let (node, id, way) = turned(&mut open);
    stopped(&mut open);
    let first = loudest(&played(&mut open, 20 * PIECE));
    played(&mut open, 40 * PIECE);
    let before = played(&mut open, 20 * PIECE);
    assert!(
        loudest(&before) > 0.05 && loudest(&before) > first,
        "it doesn't grow"
    );
    let at = open.sounding();

    let heard = drags(&mut open, node, id, way);
    let after = played(&mut open, 100 * PIECE);
    let all = [&before[..], &heard, &after].concat();
    assert!(steepest(&all) <= 1.05 * steepest(&before), "a click");
    assert!(loudest(&heard) <= 1.05 * loudest(&before));
    let ends = loudest(&after[80 * PIECE..]);
    assert!(ends < loudest(&before) / 100.0, "it still rings: {ends}");
    assert_eq!(open.sounding(), at, "the song stands still");

    // And with Play there's what a song that never rang plays, so the value holds.
    let song = open.stage().song().clone();
    let mut new = OpenSong::new(song, Moves::Steps);
    assert_eq!(open.stage().is_at(node, id), new.stage().is_at(node, id));
    new.jump(at.at).unwrap();
    for each in [&mut open, &mut new] {
        each.play().unwrap();
    }
    let [a, b] = [&mut open, &mut new].map(|open| loudest(&played(open, 40 * PIECE)));
    assert!(a < 1.1 * b, "{a} after Play, and {b} without what rang");
}

#[test]
fn a_tail_that_grows_by_itself_is_turned_down_by_its_macro() {
    let with_macro = |open: &mut OpenSong| {
        let echo = node(open, "echo");
        let moves = [(echo, "feedback", 100.0), (echo, "sides", 50.0)];
        (add_a_macro(open, &moves), "value", (100.0, 0.0))
    };
    dies_away(with_macro, 10.0);
}

#[test]
fn a_tail_that_grows_by_itself_is_turned_down_by_its_knob() {
    dies_away(
        |open| (node(open, "echo"), "feedback", (110.0, 10.0)),
        110.0,
    );
}

/// Up again as well as down, and to one side: each is just as much louder or quieter as while playing, and as soon.
#[test]
fn a_level_and_a_pan_are_heard_on_what_rings() {
    let [mut open, mut same] = [with_an_echo(100.0), with_an_echo(100.0)];
    for each in [&mut open, &mut same] {
        // So that nothing but the level says how loud it is.
        let (limiter, _) = each.stage().song().records().final_mix_louder().unwrap();
        let off = Step::set(limiter, "on", false);
        each.edit(vec![off], Ask::person(by())).unwrap();
        stopped(each);
    }
    let level = tunes_level(&open);
    // By how much the tail is louder than without a hand, left and right.
    let mut is = |open: &mut OpenSong| {
        played(open, 1_000);
        played(&mut same, 1_000);
        let [a, b] = [open, &mut same].map(|open| played(open, 48_000));
        let most = |sound: &[[f32; 2]], side: usize| {
            sound
                .iter()
                .fold(0.0, |most: f32, x| x[side].abs().max(most))
        };
        [0, 1].map(|side| most(&a, side) / most(&b, side))
    };
    let near = |[a, b]: [f32; 2], [c, d]: [f32; 2]| {
        assert!((a - c).abs() < 0.01 && (b - d).abs() < 0.01, "{a} {b}");
    };
    let quiet = 10f32.powf(-20.0 / 20.0);
    near(is(&mut open), [1.0; 2]);
    let turn = |open: &mut OpenSong, id: &str, x: f64| {
        let step = Step::set(level, format!("set.{id}"), x);
        open.turns(vec![step], drag(id)).unwrap();
    };
    turn(&mut open, "level", -20.0);
    near(is(&mut open), [quiet; 2]);
    // Up again with one big move: it slides.
    turn(&mut open, "level", 0.0);
    near(is(&mut open), [1.0; 2]);
    turn(&mut open, "pan", 100.0);
    near(is(&mut open), [0.0, 1.0]);
}

/// A hand that turns up by far in one move: what rings gets louder over 5 ms, with no step in it.
#[test]
fn turned_up_in_one_move_nothing_jumps() {
    let mut open = with_an_echo(100.0);
    let level = tunes_level(&open);
    let to = |x: f64| Step::set(level, "set.level", x);
    open.edit(vec![to(-40.0)], Ask::person(by())).unwrap();
    stopped(&mut open);
    let before = played(&mut open, 60_000);
    open.turns(vec![to(0.0)], drag("up")).unwrap();
    let up = played(&mut open, 60_000);
    let later = played(&mut open, 60_000);
    let [quiet, loud] = [&before, &later].map(|sound| loudest(sound));
    assert!(loud > 50.0 * quiet, "{quiet}, then {loud}");
    // 40 dB in the 240 samples of 5 ms are 0.17 dB from one to the next, so 2 % of how loud it is, and a slide is up to twice as
    // steep in its middle.
    let all = [&before[59_999..], &up].concat();
    let (is, itself) = (steepest(&all), steepest(&later));
    println!("steepest {is}, the tail itself {itself}, as loud as {loud}");
    assert!(is <= itself + 0.04 * loud, "{is} {itself} {loud}");
}

/// Notes that were let go still ring in their Notes box. One macro there moves the filter and the level of every voice.
#[test]
fn a_macro_moves_several_settings_of_notes_that_still_ring() {
    let ready = || {
        let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
        let nodes = open.stage().song().records().of(Kind::Node);
        let notes = nodes.filter(|(_, node)| node.get("is") == Some(&"notes".into()));
        let long: Vec<Step> = notes
            .map(|(id, _)| Step::set(id, "set.release", 10_000.0))
            .collect();
        open.edit(long, Ask::person(by())).unwrap();
        // It would hold back the loud end.
        let (limiter, _) = open.stage().song().records().final_mix_louder().unwrap();
        let off = Step::set(limiter, "on", false);
        open.edit(vec![off], Ask::person(by())).unwrap();
        let mut moves = vec![];
        for (id, node) in open.stage().song().records().of(Kind::Node) {
            match node.get("is").and_then(Value::text) {
                Some("saw") => moves.push((id, "level", 20.0)),
                Some("filter") => moves.push((id, "cutoff", 36.0)),
                _ => {}
            }
        }
        assert_eq!(moves.len(), 4);
        let knob = add_a_macro(&mut open, &moves);
        stopped(&mut open);
        (open, knob)
    };
    let [(mut open, knob), (mut same, _)] = [ready(), ready()];
    let ratio = |open: &mut OpenSong, same: &mut OpenSong| {
        let [a, b] = [open, same].map(|open| loudest(&played(open, 9_600)));
        assert!(b > 0.01, "nothing rings: {b}");
        a / b
    };
    assert_eq!(ratio(&mut open, &mut same), 1.0);
    let heard = drags(&mut open, knob, "value", (100.0, 0.0));
    let should = played(&mut same, heard.len());
    assert!(steepest(&heard) <= 1.05 * steepest(&should), "a click");
    let down = ratio(&mut open, &mut same);
    assert!(down < 0.1, "20 dB down, and duller: {down}");
}

/// What the window shows is what's heard, also after an undo, a typed value, and a hand that gives up or is taken off.
#[test]
fn undone_typed_or_given_up_what_rings_follows() {
    let [mut open, mut same] = [with_an_echo(100.0), with_an_echo(100.0)];
    let _ = [&mut open, &mut same].map(stopped);
    let level = tunes_level(&open);
    let to = |x: f64| Step::set(level, "set.level", x);
    let mut is = |open: &mut OpenSong| {
        let _ = [&mut *open, &mut same].map(|open| played(open, 1_000));
        let [a, b] = [open, &mut same].map(|open| loudest(&played(open, 48_000)));
        20.0 * (a / b).log10()
    };
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} dB, not {b}");
    open.turns(vec![to(-30.0)], drag("one")).unwrap();
    near(is(&mut open), -30.0);
    let one = open.lets_go(vec![to(-30.0)], drag("one")).unwrap().unwrap();
    near(is(&mut open), -30.0);
    open.undo(one.number, Ask::person(by())).unwrap();
    near(is(&mut open), 0.0);
    open.edit(vec![to(-20.0)], Ask::person(by())).unwrap();
    near(is(&mut open), -20.0);
    open.turns(vec![to(-40.0)], drag("two")).unwrap();
    near(is(&mut open), -40.0);
    open.gives_up(vec![(level, "set.level".into())], drag("two"));
    near(is(&mut open), -20.0);
    // And an agent's edit and undo.
    let two = open.edit(vec![to(0.0)], agents()).unwrap().unwrap();
    near(is(&mut open), 0.0);
    open.undo(two.number, agents()).unwrap();
    near(is(&mut open), -20.0);
}

fn agents() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

/// An echo that grows by itself while the song stands still, and the last second of it. `ready` is done before Play.
fn howling(ready: fn(&mut OpenSong)) -> (OpenSong, Vec<[f32; 2]>) {
    let mut open = with_an_echo(110.0);
    ready(&mut open);
    stopped(&mut open);
    played(&mut open, 10 * PIECE);
    let before = played(&mut open, 10 * PIECE);
    assert!(loudest(&before) > 0.05, "it doesn't howl");
    (open, before)
}

/// The tune goes only through its echo, and that's in a rack.
fn echo_in_a_rack(open: &mut OpenSong) {
    let echo = node(open, "echo");
    let own = tune(open);
    let records = open.stage().song().records();
    let mute = records.own_node(own, Part::Mute).unwrap();
    let is_box = |r: &song::Record| r.owner() == Some(own) && r.get("is") == Some(&"notes".into());
    let voices = records.of(Kind::Node).find(|(_, r)| is_box(r)).unwrap().0;
    let is_dry = |(_, cable): &(Id, &song::Record)| {
        cable.get("from") == Some(&voices.into()) && cable.get("to") == Some(&mute.into())
    };
    let cables = records.of(Kind::Cable).filter(is_dry);
    let dry: Vec<Id> = cables.map(|(id, _)| id).collect();
    assert_eq!(dry.len(), 1);
    let rack = open.make_steps(|song| song.new_id(Kind::Rack));
    let fields = [("in", tune(open).into()), ("name", "Far".into())];
    let steps = vec![
        Step::Remove(dry[0]),
        Step::make(rack, fields),
        Step::set(echo, "rack", rack),
    ];
    open.edit(steps, Ask::person(by())).unwrap();
}

/// Turning things down is the only way to end a howl. So each way does it at once, whoever does it: these steps, on a howl.
fn ends_at_once(
    ask: Ask,
    ready: fn(&mut OpenSong),
    steps: fn(&mut OpenSong) -> Vec<Step>,
) -> OpenSong {
    let (mut open, before) = howling(ready);
    let at = open.sounding();
    let steps = steps(&mut open);
    open.edit(steps, ask).unwrap();
    let after = played(&mut open, 4 * PIECE);
    let last = before.last().unwrap();
    let all = [&[*last][..], &after].concat();
    let howl = loudest(&before);
    let rings = |x: &[f32; 2]| x[0].abs().max(x[1].abs()) > howl / 1_000.0;
    let quiet = after.iter().rposition(rings).map_or(0, |i| i + 1);
    let (is, itself) = (steepest(&all), steepest(&before));
    println!("quiet after {quiet} samples, steepest {is}, the howl {itself}");
    assert!(quiet < 1_440, "{quiet} samples, not 30 ms");
    assert!(is <= itself + howl / 50.0, "a click");
    assert!(loudest(&after) <= 1.15 * howl, "louder");
    assert_eq!(open.sounding(), at, "the song stands still");
    assert!(!open.needs_waking(), "nothing is left to do");
    open
}

fn echo_off(open: &mut OpenSong) -> Vec<Step> {
    vec![Step::set(node(open, "echo"), "on", false)]
}

#[test]
fn a_howl_ends_once_a_person_turns_its_echo_off() {
    let mut open = ends_at_once(Ask::person(by()), |_| (), echo_off);
    // And Play is what a song that never rang plays.
    let mut new = OpenSong::new(open.stage().song().clone(), Moves::Steps);
    new.jump(open.sounding().at).unwrap();
    for each in [&mut open, &mut new] {
        each.play().unwrap();
    }
    let [a, b] = [&mut open, &mut new].map(|open| loudest(&played(open, 10 * PIECE)));
    assert!(a < 1.1 * b, "{a} after Play, and {b} without the howl");
}

#[test]
fn a_howl_ends_once_an_agent_turns_its_echo_off() {
    ends_at_once(agents(), |_| (), echo_off);
}

#[test]
fn a_howl_ends_once_an_agent_removes_its_echo() {
    let gone = |open: &mut OpenSong| vec![Step::Remove(node(open, "echo"))];
    ends_at_once(agents(), |_| (), gone);
}

#[test]
fn a_howl_ends_once_a_person_turns_its_rack_off() {
    let off = |open: &mut OpenSong| {
        let mut racks = open.stage().song().records().of(Kind::Rack);
        vec![Step::set(racks.next().unwrap().0, "on", false)]
    };
    ends_at_once(Ask::person(by()), echo_in_a_rack, off);
}

/// With a dry way past the rack it can't be off: the tune would be heard twice. What it says to do instead ends the howl.
#[test]
fn where_a_rack_cant_go_off_its_advice_ends_the_howl() {
    let ready = |open: &mut OpenSong| {
        let rack = open.make_steps(|song| song.new_id(Kind::Rack));
        let fields = [("in", tune(open).into()), ("name", "Far".into())];
        let echo = Step::set(node(open, "echo"), "rack", rack);
        let steps = vec![Step::make(rack, fields), echo];
        open.edit(steps, Ask::person(by())).unwrap();
    };
    let away = |open: &mut OpenSong| {
        let mut racks = open.stage().song().records().of(Kind::Rack);
        let rack = racks.next().unwrap().0;
        drop(racks);
        let off = vec![Step::set(rack, "on", false)];
        let no = format!("{:?}", open.edit(off, Ask::person(by())).unwrap_err());
        let says = "without the one through Echo, nothing of Echo is heard";
        assert!(no.contains(says), "{no}");
        let echo = node(open, "echo");
        let mut cables = open.stage().song().records().of(Kind::Cable);
        let from = cables.find(|(_, cable)| cable.get("from") == Some(&echo.into()));
        vec![Step::Remove(from.unwrap().0)]
    };
    ends_at_once(Ask::person(by()), ready, away);
}

#[test]
fn a_howl_ends_once_a_person_mutes_its_track() {
    let muted = |open: &mut OpenSong| {
        let records = open.stage().song().records();
        let mute = records.own_node(tune(open), Part::Mute).unwrap();
        vec![Step::set(mute, "set.mute", true)]
    };
    ends_at_once(Ask::person(by()), |_| (), muted);
}

#[test]
fn a_howl_ends_once_an_agent_turns_its_track_down() {
    let down = |open: &mut OpenSong| vec![Step::set(tunes_level(open), "set.level", -60.0)];
    ends_at_once(agents(), |_| (), down);
}

/// Its feedback turned down: what's there dies away by itself.
#[test]
fn a_howl_dies_away_when_an_agent_turns_its_feedback_down() {
    let (mut open, before) = howling(|_| ());
    let less = Step::set(node(&open, "echo"), "set.feedback", 10.0);
    open.edit(vec![less], agents()).unwrap();
    let after = played(&mut open, 30 * PIECE);
    let last = before.last().unwrap();
    let is = steepest(&[&[*last][..], &after].concat());
    // What had come round last is a tenth louder than the time before.
    let most = 1.1 * steepest(&before) + loudest(&before) / 50.0;
    assert!(is <= most, "a click: {is}, not {most}");
    assert!(loudest(&after) <= 1.15 * loudest(&before));
    let ends = loudest(&after[20 * PIECE..]);
    assert!(ends < loudest(&before) / 100.0, "it still rings: {ends}");
}

/// An edit can make what rings louder too. That's up to whoever does it, but it comes in evenly: with no step, and no sooner than
/// a slide or a fade.
#[test]
fn an_edit_that_makes_what_rings_louder_comes_in_without_a_jump() {
    let limiter = |open: &OpenSong| open.stage().song().records().final_mix_louder().unwrap().0;
    let mute = |open: &OpenSong| {
        let records = open.stage().song().records();
        records.own_node(tune(open), Part::Mute).unwrap()
    };
    for is_mute in [false, true] {
        let mut open = with_an_echo(110.0);
        if is_mute {
            let off = Step::set(mute(&open), "set.mute", true);
            stopped(&mut open);
            open.edit(vec![off], Ask::person(by())).unwrap();
        } else {
            // So that the limiter has something to hold back.
            let up = Step::set(limiter(&open), "set.push", 12.0);
            open.edit(vec![up], Ask::person(by())).unwrap();
            stopped(&mut open);
        }
        played(&mut open, 10 * PIECE);
        let before = played(&mut open, 10 * PIECE);
        let step = match is_mute {
            true => Step::set(mute(&open), "set.mute", false),
            false => Step::set(limiter(&open), "on", false),
        };
        open.edit(vec![step], agents()).unwrap();
        let up = played(&mut open, 10 * PIECE);
        let later = played(&mut open, 10 * PIECE);
        let [quiet, loud] = [&before, &later].map(|sound| loudest(sound));
        let all = [&before[before.len() - 1..], &up].concat();
        let (is, itself) = (steepest(&all), steepest(&later).max(steepest(&before)));
        println!("mute {is_mute}: {quiet}, then {loud}. Steepest {is}, and {itself} by itself");
        assert!(loud > 0.05, "nothing is heard of it");
        // 5 ms are 240 samples, and a slide is up to twice as steep in its middle.
        assert!(is <= itself + 0.02 * loud.max(quiet), "a step");
        assert!(loudest(&up) <= 1.1 * loud.max(quiet), "a jump");
    }
}

/// The tune's level is moved by a curve that holds each of these values from its place on. The other song has none.
fn with_a_curve(points: &[(i64, f64)]) -> ([OpenSong; 2], Id) {
    let [mut open, same] = [with_an_echo(100.0), with_an_echo(100.0)];
    let level = tunes_level(&open);
    let curve = open.make_steps(|song| song.new_id(Kind::Curve));
    let of = [("node", level.into()), ("setting", "level".into())];
    let mut steps = vec![Step::make(curve, of)];
    for (at, value) in points {
        let point = open.make_steps(|song| song.new_id(Kind::Point));
        let fields = [
            ("in", curve.into()),
            ("at", Ticks(*at).into()),
            ("value", (*value).into()),
            ("then", "hold".into()),
        ];
        steps.push(Step::make(point, fields));
    }
    open.edit(steps, Ask::person(by())).unwrap();
    ([open, same], level)
}

/// By how many dB what rings in the first is louder than in the second.
fn louder(open: &mut OpenSong, same: &mut OpenSong) -> f32 {
    let [a, b] = [open, same].map(|open| {
        played(open, 1_000);
        loudest(&played(open, 48_000))
    });
    20.0 * (a / b).log10()
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.5, "{a} dB, not {b}");
}

fn gives_back(open: &mut OpenSong, node: Id) {
    let setting = "level".into();
    let back = vec![Act::GiveBack { node, setting }];
    open.cue("Back", back, Ask::person(by()).at(When::Now))
        .unwrap();
}

/// A curve has the level. A hand takes it while the song is stopped, and given back it's where the curve is there.
#[test]
fn a_setting_with_automation_is_taken_and_given_back() {
    let ([mut open, mut same], level) = with_a_curve(&[(0, -6.0)]);
    let _ = [&mut open, &mut same].map(stopped);
    near(louder(&mut open, &mut same), -6.0);
    let to = Step::set(level, "set.level", -30.0);
    open.turns(vec![to.clone()], drag("one")).unwrap();
    near(louder(&mut open, &mut same), -30.0);
    open.lets_go(vec![to], drag("one")).unwrap();
    near(louder(&mut open, &mut same), -30.0);
    gives_back(&mut open, level);
    near(louder(&mut open, &mut same), -6.0);
}

/// Then nothing in the song changes, but the curve hasn't got the setting any more.
#[test]
fn the_stored_value_typed_again_is_heard_when_a_curve_had_the_setting() {
    let ([mut open, mut same], level) = with_a_curve(&[(0, -20.0)]);
    let to = || vec![Step::set(level, "set.level", 0.0)];
    let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1));
    open.edit(to(), agent.at(When::Now)).unwrap();
    let _ = [&mut open, &mut same].map(stopped);
    near(louder(&mut open, &mut same), -20.0);
    let typed = open.edit(to(), Ask::person(by())).unwrap();
    assert_eq!(typed, None, "nothing in the song is another");
    near(louder(&mut open, &mut same), 0.0);
}

/// The song stands right where a curve steps. The window shows what's heard from there on, and so that's what rings gets.
#[test]
fn given_back_right_on_a_step_it_has_the_value_from_there_on() {
    const BAR_2: i64 = 3_840;
    let ([mut open, mut same], level) = with_a_curve(&[(0, -6.0), (BAR_2, -26.0)]);
    let _ = [&mut open, &mut same].map(stopped);
    open.jump(Ticks(BAR_2)).unwrap();
    let to = Step::set(level, "set.level", -12.0);
    open.turns(vec![to.clone()], drag("one")).unwrap();
    open.lets_go(vec![to], drag("one")).unwrap();
    near(louder(&mut open, &mut same), -12.0);
    gives_back(&mut open, level);
    let shown = Dawai::moving(&mut open);
    let shown = shown.iter().find(|one| one.node == level).unwrap().is;
    near(shown, -26.0);
    near(louder(&mut open, &mut same), shown);
}

/// A multiply's amount is in percent, and a drive's in decibels. One that was swapped while the song is stopped is there with the
/// next plan, and what's meant for it never reaches the one that still rings until then.
#[test]
fn a_node_that_was_swapped_since_never_gets_the_others_number() {
    let [mut open, mut same] = [with_an_echo(100.0), with_an_echo(100.0)];
    let before = [&mut open, &mut same].map(|open| loudest(&stopped(open)));
    let echo = node(&open, "echo");
    let records = open.stage().song().records();
    let had = records.get(echo).unwrap().fields();
    let had = had.map(|(field, _)| field.to_string());
    let had = had.filter(|field| field.starts_with("set."));
    let mut steps: Vec<Step> = had.map(|field| Step::clear(echo, field)).collect();
    steps.push(Step::set(echo, "is", "delay"));
    // 0.75 beats and 300 ms are both a `time`.
    let to = Step::set(echo, "set.time", 300.0);
    let whole = steps.iter().cloned().chain([to.clone()]).collect();
    same.edit(whole, Ask::person(by())).unwrap();
    open.edit(steps, Ask::person(by())).unwrap();
    open.turns(vec![to.clone()], drag("one")).unwrap();
    open.lets_go(vec![to], drag("one")).unwrap();
    let [a, b] = [&mut open, &mut same].map(|open| played(open, 48_000));
    assert_eq!(apart(&a, &b), 0.0);
    // What rang was in the echo, and went with it.
    assert!(loudest(&a[1_440..]) < before[0] / 100.0);
}

/// Far more moves than there's room for before the player takes any. The last one is a hand that turns down, and it isn't lost.
#[test]
fn the_last_of_too_many_moves_is_heard_all_the_same() {
    for lets_go in [true, false] {
        let [mut open, mut same] = [with_an_echo(100.0), with_an_echo(100.0)];
        let _ = [&mut open, &mut same].map(stopped);
        let level = tunes_level(&open);
        let to = |x: f64| Step::set(level, "set.level", x);
        for i in 0..5_000 {
            open.turns(vec![to(-f64::from(i % 10))], drag("wild"))
                .unwrap();
        }
        open.turns(vec![to(-20.0)], drag("wild")).unwrap();
        if lets_go {
            open.lets_go(vec![to(-20.0)], drag("wild")).unwrap();
        }
        let _ = [&mut open, &mut same].map(|open| played(open, 4_000));
        let [a, b] = [&mut open, &mut same].map(|open| loudest(&played(open, 48_000)));
        let is = 20.0 * (a / b).log10();
        assert!((is + 20.0).abs() < 0.5, "{is} dB");
        assert!(!open.needs_waking(), "nothing is left to do");
    }
}

/// Whatever is turned after everything that rings was cut, it stays silent.
#[test]
fn a_hand_never_brings_back_what_was_cut() {
    let mut open = with_an_echo(110.0);
    stopped(&mut open);
    Dawai::silence(&mut open, by()).unwrap();
    played(&mut open, 480);
    let (echo, level) = (node(&open, "echo"), tunes_level(&open));
    for (node, field, x) in [(echo, "set.feedback", 120.0), (level, "set.level", 6.0)] {
        open.turns(vec![Step::set(node, field, x)], drag(field))
            .unwrap();
        assert_eq!(loudest(&played(&mut open, 48_000)), 0.0);
        open.lets_go(vec![Step::set(node, field, x)], drag(field))
            .unwrap();
        assert_eq!(loudest(&played(&mut open, 48_000)), 0.0);
    }
}

/// Somebody goes to where the curve has the track much quieter, presses a key there, and goes back. The player stays the same.
#[test]
fn after_a_jump_a_key_is_as_loud_as_the_song_is_there() {
    const BAR_2: i64 = 3_840;
    let ([mut open, mut same], _) = with_a_curve(&[(0, 0.0), (BAR_2, -26.0)]);
    let track = tune(&open);
    for each in [&mut open, &mut same] {
        // It repeats once, so each key is over before the next.
        let once = Step::set(node(each, "echo"), "set.feedback", 0.0);
        each.edit(vec![once], Ask::person(by())).unwrap();
    }
    for (note, (at, quieter)) in [(0, 0.0), (BAR_2, -26.0), (0, 0.0)].into_iter().enumerate() {
        open.jump(Ticks(at)).unwrap();
        let by = (1, note as u64);
        for each in [&mut open, &mut same] {
            let (pitch, velocity) = (60, 100);
            let key = TryNote {
                track,
                pitch,
                velocity,
            };
            Dawai::try_note(each, by, key).unwrap();
        }
        near(louder(&mut open, &mut same), quieter);
        for each in [&mut open, &mut same] {
            Dawai::let_go_note(each, by);
            played(each, 240_000);
            assert!(loudest(&played(each, 4_800)) < 1e-4);
        }
    }
}
