//! A song that's left playing stops by itself: after its end once it has died away, or after five minutes without a sound. On a
//! clock that only moves when it's told to. "At the end of the song" in plan/core.md has the rules.
mod common;

use agent::{Agent, opens};
use common::{Dawai, Place};
use dawai::{Moves, OpenSong, RATE, test_song};
use link::StoppedItself;
use serde_json::{Value as Json, json};
use song::{By, ClipAt, Id, Kind, NewClip, Part, RowAt, Song, Step, Who};
use stage::{Act, Ask, Loops, What, When};
use time::Ticks;

#[path = "common/agent.rs"]
mod agent;
#[path = "common/echo.rs"]
mod echo;
#[path = "../../link/tests/common/window.rs"]
mod window;

/// So many beats a minute that a song is soon over: a bar takes 0.69 s, and the test song has two.
const FAST: f64 = 350.0;
const BAR: f64 = 4.0 * 60.0 / FAST;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn person() -> Ask {
    Ask::person(by())
}

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

fn open() -> OpenSong {
    with_tempo(test_song(1).unwrap(), FAST)
}

fn with_tempo(song: Song, bpm: f64) -> OpenSong {
    let mut open = OpenSong::new(song, Moves::Steps);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let set = Step::set(tempo.unwrap().0, "bpm", bpm);
    open.edit(vec![set], person()).unwrap();
    open
}

fn own(open: &OpenSong, name: &str, part: Part) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| records.name(*id) == Some(name)).unwrap();
    records.own_node(track, part).unwrap()
}

/// The first device of this sort in the song.
fn device(open: &OpenSong, is: &'static str) -> Id {
    let mut nodes = open.stage().song().records().of(Kind::Node);
    let found = nodes.find(|(_, node)| node.get("is") == Some(&is.into()));
    found.unwrap().0
}

/// Plays on for so many seconds, or until it has stopped. Gives what was heard, and says whether it stopped.
fn goes(open: &mut OpenSong, seconds: f64) -> (Vec<[f32; 2]>, bool) {
    let most = (seconds * f64::from(RATE)) as usize;
    let mut sound = vec![];
    while sound.len() < most && open.sounding().is_playing {
        open.go_on(480, |piece| sound.extend_from_slice(piece))
            .unwrap();
    }
    (sound, !open.sounding().is_playing)
}

/// It plays on for so long, and not only because nobody has looked.
#[track_caller]
fn plays_on(open: &mut OpenSong, seconds: f64) {
    assert!(!goes(open, seconds).1, "it stopped");
}

/// After how many seconds it stops, which has to be because it has ended.
#[track_caller]
fn ends(open: &mut OpenSong) -> f64 {
    let (sound, stopped) = goes(open, 30.0);
    assert!(stopped, "it plays on");
    let now = link::Dawai::playback(open);
    assert_eq!(
        (now.stopped, now.stopped_by, now.at),
        (Some(StoppedItself::Ended), None, Ticks(0))
    );
    sound.len() as f64 / f64::from(RATE)
}

fn is_loud(sample: &[f32; 2]) -> bool {
    sample.iter().any(|side| side.abs() >= 0.001)
}

/// An empty clip in the grid, on the bass.
fn in_the_grid(open: &mut OpenSong) -> Id {
    let mut clip = None;
    let records = open.stage().song().records();
    let track = records.track_of(own(open, "Bass", Part::Level)).unwrap();
    let steps = open.make_steps(|song| {
        let mut draft = song.draft();
        let new = NewClip {
            name: "Idea".into(),
            repeats: Ticks(3_840),
            from: Ticks(0),
            notes: vec![],
            curves: vec![],
            signature: None,
            to: ClipAt::Grid {
                track,
                row: RowAt::New("Row 1".into()),
            },
        };
        clip = Some(draft.put_clip(new).unwrap().clip);
        draft.steps().to_vec()
    });
    open.edit(steps, person()).unwrap();
    clip.unwrap()
}

#[test]
fn it_ends_once_it_has_died_away_and_nothing_that_rings_is_cut() {
    let mut open = open();
    echo::add(&mut open, 70.0);
    let mut file = vec![];
    let render = open.to_render();
    render.run(|piece| file.extend_from_slice(piece)).unwrap();
    let changes = open.stage().song().since(0).count();
    open.play().unwrap();
    let before = open.stage().log_since(0).last().unwrap().number;
    let turn = link::Dawai::playback(&open).turn;
    let (heard, stopped) = goes(&mut open, 60.0);
    assert!(stopped);
    let last = file.iter().rposition(is_loud).unwrap();
    let seconds = |samples: usize| samples as f64 / f64::from(RATE);
    // The echo goes on long after the clips.
    assert!(seconds(last) > 2.0 * BAR + 1.0, "{last}");
    assert!(heard.len() > last, "{} of {last}", heard.len());
    assert!(heard[..=last] == file[..=last]);
    let quiet = seconds(heard.len() - last);
    assert!((1.9..2.2).contains(&quiet), "stopped after {quiet} s");

    let now = link::Dawai::playback(&open);
    assert_eq!((now.at, now.turn), (Ticks(0), turn + 1));
    assert_eq!(
        (now.stopped, now.stopped_by, now.by),
        (Some(StoppedItself::Ended), None, None)
    );
    // One entry, by nobody, and the song is as it was.
    let since: Vec<_> = open.stage().log_since(before).collect();
    assert_eq!(since.len(), 1, "{since:?}");
    let noted = since[0].noted.unwrap();
    assert_eq!((&noted.what, &noted.by), (&What::Itself, &None));
    assert_eq!(open.stage().song().since(0).count(), changes);

    // Play begins the song again, and it ends again.
    open.play().unwrap();
    assert_eq!(link::Dawai::playback(&open).stopped, None);
    let (again, _) = goes(&mut open, BAR);
    assert!(again.iter().any(is_loud));
    assert!((0.5..1.5).contains(&(open.sounding().at.quarters() / 4.0)));
    ends(&mut open);
}

#[test]
fn an_echo_that_never_dies_away_plays_on() {
    let mut open = open();
    echo::add(&mut open, 105.0);
    open.play().unwrap();
    plays_on(&mut open, 20.0);
    // Turned down, it dies away, and then the song ends.
    let echo = device(&open, "echo");
    let down = Step::set(echo, "set.feedback", 0.0);
    open.edit(vec![down], person()).unwrap();
    ends(&mut open);
}

#[test]
fn what_could_still_begin_holds_it_up() {
    let now = || person().at(When::Now);
    let usual = {
        let mut open = open();
        open.play().unwrap();
        ends(&mut open)
    };
    assert!(usual < 7.0, "{usual}");

    // A launched clip, though it's empty.
    let mut open = open();
    let clip = in_the_grid(&mut open);
    open.play().unwrap();
    open.cue("launch", vec![Act::Launch { clip }], now())
        .unwrap();
    plays_on(&mut open, 12.0);
    let back = vec![Act::Back { track: None }];
    open.cue("back", back, now()).unwrap();
    let after = ends(&mut open);
    assert!((1.9..2.3).contains(&after), "{after}");

    // Bars that go round.
    let bars = Loops::These {
        from: Ticks(0),
        to: Ticks(3_840),
    };
    open.cue("loop", vec![Act::Loop(bars)], now()).unwrap();
    open.play().unwrap();
    plays_on(&mut open, 12.0);
    open.cue("off", vec![Act::Loop(Loops::Off)], now()).unwrap();
    ends(&mut open);

    // Bars after the end that go round in silence, and a jump behind it, are no end that was played to.
    let bars = Loops::These {
        from: Ticks(4 * 3_840),
        to: Ticks(5 * 3_840),
    };
    open.cue("loop", vec![Act::Loop(bars)], now()).unwrap();
    open.play().unwrap();
    plays_on(&mut open, 8.0);
    open.cue("off", vec![Act::Loop(Loops::Off)], now()).unwrap();
    plays_on(&mut open, 8.0);
    open.pause().unwrap();
}

#[test]
fn a_change_that_waits_holds_it_up_until_it_has_landed() {
    let mut open = open();
    open.play().unwrap();
    let level = own(&open, "Bass", Part::Level);
    let later = Step::set(level, "set.level", -9.0);
    let ask = agent().at(When::AtBar(16));
    open.edit(vec![later], ask).unwrap();
    let stopped = ends(&mut open);
    assert!(open.has_everything_landed());
    let landed = 15.0 * BAR;
    assert!(
        (landed + 1.8..landed + 2.4).contains(&stopped),
        "{stopped}, and it landed at {landed}"
    );
}

#[test]
fn a_clip_put_further_on_moves_the_end_and_one_behind_does_not() {
    let clip = |open: &OpenSong| {
        open.stage()
            .song()
            .records()
            .of(Kind::Clip)
            .next()
            .unwrap()
            .0
    };
    let mut open = open();
    open.play().unwrap();
    // Its two bars are over, and it's still dying away.
    goes(&mut open, 2.5 * BAR);
    let moved = Step::set(clip(&open), "at", Ticks(9 * 3_840));
    open.edit(vec![moved], person()).unwrap();
    let stopped = ends(&mut open) + 2.5 * BAR;
    // Its last note is over a little before that, and two quiet seconds are counted from there.
    let end = 11.0 * BAR;
    assert!((end..end + 2.2).contains(&stopped), "{stopped}");

    let moved = Step::set(clip(&open), "at", Ticks(0));
    open.edit(vec![moved], person()).unwrap();
    open.play().unwrap();
    goes(&mut open, 2.5 * BAR);
    let shorter = Step::set(clip(&open), "for", Ticks(3_840));
    open.edit(vec![shorter], person()).unwrap();
    let stopped = ends(&mut open) + 2.5 * BAR;
    assert!(stopped < 7.0, "{stopped}");
}

#[test]
fn an_end_that_is_set_is_ahead_until_its_there() {
    let mut open = open();
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(40.0));
    open.edit(vec![end], person()).unwrap();
    open.play().unwrap();
    // It has been quiet for long by then, so it stops right there.
    let stopped = ends(&mut open);
    let end = 10.0 * BAR;
    assert!((end - 0.01..end + 0.1).contains(&stopped), "{stopped}");
}

#[test]
fn a_hand_on_a_knob_and_a_key_that_is_held_hold_it_up() {
    let mut open = open();
    let level = own(&open, "Bass", Part::Level);
    let turned = |to: f64| vec![Step::set(level, "set.level", to)];
    let drag = || person().in_group("a drag");
    open.play().unwrap();
    link::Dawai::turns(&mut open, turned(-7.0), drag()).unwrap();
    plays_on(&mut open, 10.0);
    link::Dawai::lets_go(&mut open, turned(-7.0), drag()).unwrap();
    ends(&mut open);

    // On a track that's muted, so nobody hears the key.
    let mute = own(&open, "Bass", Part::Mute);
    let track = open.stage().song().records().track_of(mute).unwrap();
    let muted = Step::set(mute, "set.mute", true);
    open.edit(vec![muted], person()).unwrap();
    open.play().unwrap();
    let note = link::TryNote {
        track,
        pitch: 40,
        velocity: 100,
    };
    link::Dawai::try_note(&mut open, (1, 1), note).unwrap();
    plays_on(&mut open, 10.0);
    link::Dawai::let_go_note(&mut open, (1, 1));
    ends(&mut open);
}

/// It ends as at Pause: what a hand did is in the song, and nothing is written over the song's beginning.
#[test]
fn what_was_recorded_is_kept() {
    let recorded = |pauses: bool| {
        let mut open = open();
        let filter = device(&open, "filter");
        let turned = |to: f64| vec![Step::set(filter, "set.cutoff", to)];
        let drag = || person().in_group("a drag");
        open.play().unwrap();
        goes(&mut open, 0.2);
        link::Dawai::records(&mut open, true, by()).unwrap();
        link::Dawai::turns(&mut open, turned(900.0), drag()).unwrap();
        goes(&mut open, 0.3);
        link::Dawai::lets_go(&mut open, turned(1_500.0), drag()).unwrap();
        match pauses {
            true => {
                goes(&mut open, 1.0);
                open.pause().unwrap();
            }
            false => {
                ends(&mut open);
            }
        }
        let is_on = open.stage().recording().is_some();
        link::Dawai::records(&mut open, false, by()).unwrap();
        let points = open.stage().song().records().of(Kind::Point);
        let points: Vec<_> = points
            .map(|(_, point)| (point.get("at").cloned(), point.get("value").cloned()))
            .collect();
        (is_on, points)
    };
    let (kept, paused) = (recorded(false), recorded(true));
    assert!(!kept.1.is_empty());
    assert_eq!(kept, paused);
}

/// The last playback a window was told of among these.
fn playback(all: &[Json]) -> &Json {
    let last = all.iter().rfind(|one| one["is"] == "playback");
    &last.expect("it's about playing")["playback"]
}

/// Everything a window hears up to now.
fn hears(window: &mut window::Window) -> Vec<Json> {
    let no = window.asks(json!({"is": "record", "set": "no"}));
    window.until(no)
}

#[test]
fn a_window_and_an_agent_are_told_that_it_ended() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, _) = opens(&dawai, &place);
    let agent = Agent::joins(&place, &dawai);
    let other = Agent::joins(&place, &dawai);
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"]["playing"], true);
    // Eight beats at 91 a minute, and what rings.
    dawai.does(r#"{"do":"go on","samples":800000}"#);
    let all = hears(&mut window);
    let now = playback(&all);
    assert_eq!(
        (&now["playing"], &now["stopped"], &now["stopped_by"]),
        (&json!(false), &json!("ended"), &Json::Null)
    );
    assert_eq!(now["place"]["at"], 0.0);
    let told = "\n\nThe song ended and stands at 1|1 again.\n\n";
    let said = agent.does("look", json!({}));
    assert!(said.contains(told), "{said}");
    let said = agent.does("look", json!({}));
    assert!(!said.contains("The song ended"), "{said}");
    // Once it plays again nobody has to know.
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"].get("stopped"), None);
    let said = other.does("look", json!({}));
    assert!(!said.contains("The song ended"), "{said}");
}

/// A song without a clip, at any tempo.
fn silent(bpm: f64) -> OpenSong {
    with_tempo(Song::new(translator::nodes()), bpm)
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn five_minutes_without_a_sound_stop_it_where_it_is_in_full() {
    // Nothing is on the timeline, and an agent's change waits for a bar it never gets to.
    let mut open = silent(120.0);
    let level = open
        .stage()
        .song()
        .records()
        .own_node(Id::MAIN, Part::Level);
    let later = Step::set(level.unwrap(), "set.level", -9.0);
    open.play().unwrap();
    open.edit(vec![later], agent().at(When::AtBar(900)))
        .unwrap();
    let (sound, stopped) = goes(&mut open, 310.0);
    let after = sound.len() as f64 / f64::from(RATE);
    assert!(stopped && (299.9..300.2).contains(&after), "{after}");
    let now = link::Dawai::playback(&open);
    assert_eq!(
        (now.stopped, now.stopped_by),
        (Some(StoppedItself::Silent), None)
    );
    assert!((599.0..601.0).contains(&now.at.quarters()), "{:?}", now.at);
    assert!(!open.has_everything_landed(), "it goes on waiting");
    // Play goes on from there, and has five minutes of its own.
    open.play().unwrap();
    plays_on(&mut open, 20.0);
    assert!(open.sounding().at > now.at);

    // An end that's set lies ahead.
    let mut open = silent(120.0);
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(620.0));
    open.edit(vec![end], person()).unwrap();
    open.play().unwrap();
    let (sound, stopped) = goes(&mut open, 320.0);
    let after = sound.len() as f64 / f64::from(RATE);
    assert!(stopped && (309.9..310.2).contains(&after), "{after}");
    let now = link::Dawai::playback(&open);
    assert_eq!(
        (now.stopped, now.at),
        (Some(StoppedItself::Ended), Ticks(0))
    );
}

/// An agent's `look` that waits for its change ends when the song stops before that, and says why.
#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_look_that_waits_ends_when_the_song_stops_in_full() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, _) = opens(&dawai, &place);
    let agent = Agent::joins(&place, &dawai);
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    let turns = json!({"steps": [{"set": {"bass.level": -9}}], "when": "bar 900"});
    agent.does("edit", turns);
    let waits = {
        let agent = agent.clone();
        std::thread::spawn(move || agent.does("look", json!({"wait": 50})))
    };
    // So that it's asleep. The song has minutes to go, and they take longer than this.
    std::thread::sleep(std::time::Duration::from_millis(300));
    // The song is over after 5 s, and some more ring.
    for _ in 0..32 {
        dawai.does(r#"{"do":"go on","samples":480000}"#);
    }
    let said = waits.join().unwrap();
    let told = "The song was silent for 5 minutes, so it stopped at ";
    assert!(said.contains("\n\nWaited "), "{said}");
    assert!(said.contains(told), "{said}");
    let all = hears(&mut window);
    assert_eq!(playback(&all)["stopped"], "silent");
}
