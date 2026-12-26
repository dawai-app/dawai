//! What the person has chosen, as an agent reads it.
use super::*;
use std::time::Duration;

const AFTER: &str = " If they say \"this\" or \"here\", it's probably that. By itself it doesn't ask you to change anything.";

/// The line on it, without what it always says after that.
fn says(made: &Made, chosen: Chosen) -> Option<String> {
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        stage: &made.stage,
        is_playing: false,
        is_silent: false,
        volume: None,
        would_be_heard: false,
        while_playing: true,
        failed: &[],
        chosen: Some(chosen),
        not_loaded: &[],
        at: made.stage.now().song,
        heard_up_to: made.stage.now().running,
        unheard: &[],
        here: &[],
        name_of: &name_of,
    };
    let mut seen = Seen::from_now(made.song());
    let text = read(&room, &who("me"), &mut seen, &Asked::default()).unwrap();
    let mut lines = text.lines().filter(|line| line.contains("The person has"));
    let line = lines.next()?;
    assert_eq!(lines.next(), None, "it's said once");
    let what = line.strip_suffix(AFTER);
    Some(what.unwrap_or_else(|| panic!("{line}")).into())
}

fn chosen(ids: &[Id]) -> Chosen {
    Chosen {
        ids: ids.to_vec(),
        bars: None,
        are_more: false,
        ago: Duration::ZERO,
    }
}

#[test]
fn each_kind_by_the_names_edit_takes() {
    let Small {
        mut made,
        bass,
        filter,
        answer,
        idea,
        ..
    } = small();
    let says = |made: &Made, chosen: Chosen| says(made, chosen).unwrap();
    assert_eq!(says(&made, chosen(&[bass])), "The person has Bass open.");
    let line = says(&made, chosen(&[Id::MAIN]));
    assert_eq!(line, "The person has Master open.");
    let line = says(&made, chosen(&[filter]));
    assert_eq!(line, "The person has Bass/Filter chosen.");
    let line = says(&made, chosen(&[answer, idea]));
    assert_eq!(line, "The person has Bass/Answer and Bass/Idea chosen.");

    // Two with one name go by their bars, and only three of many are named.
    let later: Vec<Id> = (0..5)
        .map(|n| made.clip(bass, "Answer", 32.0 + 8.0 * n as f64, 8.0, 8.0))
        .collect();
    let line = says(&made, chosen(&later[..1]));
    assert_eq!(line, "The person has Bass@9 chosen.");
    let mut all = chosen(&later);
    let line = says(&made, all.clone());
    let names = "The person has Bass@9, Bass@11, Bass@13";
    assert_eq!(line, format!("{names} and 2 more chosen."));
    all.are_more = true;
    assert_eq!(says(&made, all), format!("{names} and 2 or more chosen."));

    // Two in the grid that share a name have only their ids, and that alone says nothing to anyone.
    let row = made.make(Kind::Row, [("name", "Row 2".into()), ("order", 2.0.into())]);
    let twin = made.grid_clip(bass, "Idea", row);
    let line = says(&made, chosen(&[twin]));
    assert_eq!(line, format!("The person has Idea ({twin}) chosen."));

    // Of notes, the bars are the clip's own, also in one that starts at bar 9.
    let notes = [0.0, 4.0, 5.0].map(|at| made.note(later[0], at, 40));
    let line = says(&made, chosen(&notes));
    assert_eq!(
        line,
        "The person has 3 notes chosen in Bass@9, in its bars 1-2."
    );
    let line = says(&made, chosen(&notes[2..]));
    assert_eq!(
        line,
        "The person has 1 note chosen in Bass@9, in its bar 2."
    );
}

#[test]
fn bars_of_some_tracks_and_of_all() {
    let Small { made, bass, .. } = small();
    let tracks: Vec<Id> = made
        .song()
        .records()
        .of(Kind::Track)
        .map(|(id, _)| id)
        .collect();
    let tracks: Vec<Id> = tracks.into_iter().filter(|id| *id != Id::MAIN).collect();
    let bars = |ids: &[Id], from, to| Chosen {
        bars: Some((Ticks::from_quarters(from), Ticks::from_quarters(to))),
        ..chosen(ids)
    };
    let line = says(&made, bars(&tracks[..2], 16.0, 32.0)).unwrap();
    assert_eq!(line, "The person has bars 5-8 of Bass and Pads chosen.");
    let line = says(&made, bars(&[bass], 16.0, 20.0)).unwrap();
    assert_eq!(line, "The person has bar 5 of Bass chosen.");
    let line = says(&made, bars(&tracks, 16.0, 32.0)).unwrap();
    assert_eq!(line, "The person has bars 5-8 chosen, on every track.");
}

#[test]
fn since_when_and_nothing_of_what_is_gone() {
    let Small {
        mut made,
        answer,
        idea,
        ..
    } = small();
    let ago = |minutes: u64| Chosen {
        ago: Duration::from_secs(60 * minutes + 1),
        ..chosen(&[answer, idea])
    };
    let line = |made: &Made, minutes| says(made, ago(minutes));
    let both = "The person has Bass/Answer and Bass/Idea chosen";
    assert_eq!(line(&made, 4), Some(format!("{both}.")));
    let since = |ago| Some(format!("{both}, since {ago} ago."));
    assert_eq!(line(&made, 12), since("12 minutes"));
    assert_eq!(line(&made, 200), since("3 hours"));

    made.edit(vec![Step::Remove(answer)], "Robin");
    let left = "The person has Bass/Idea chosen.";
    assert_eq!(line(&made, 0).as_deref(), Some(left));
    made.edit(vec![Step::Remove(idea)], "Robin");
    assert_eq!(line(&made, 0), None);
}

/// What it says after the names is what matters most, so a long name never pushes it out.
#[test]
fn long_names_leave_room_for_the_rest() {
    let Small { mut made, bass, .. } = small();
    let long = "la ".repeat(60);
    let clips =
        [0.0, 8.0, 16.0].map(|at| made.clip(bass, &format!("{long}{at}"), 64.0 + at, 8.0, 8.0));
    assert!(says(&made, chosen(&clips)).is_some());
}
