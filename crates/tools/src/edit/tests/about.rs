//! The short text about the song: who is given it and when, and that nobody writes over words they never read.
use super::*;

const AS_YOU_READ_IT: &str = "What's written about this song is as you last read it";

fn about(text: &str) -> Json {
    json!([{"set": {"song.about": text}}])
}

impl Pretend {
    fn outline(&mut self) -> String {
        self.call(look, json!({})).unwrap()
    }

    fn writes(&mut self, text: &str, name: &str) -> u64 {
        self.song.made.set(Id::SONG, "about", text, name)
    }

    fn about(&self) -> Option<Value> {
        self.song.made.song().records().value(Id::SONG, "about")
    }
}

#[test]
fn it_is_written_changed_and_taken_away() {
    let mut desk = desk();
    let says = desk.does(about(" Quiet.\r\nNo swing.\n"));
    assert_eq!(
        says,
        "The text about this song is written: 16 of at most 2000 characters"
    );
    assert_eq!(desk.about(), Some("Quiet.\nNo swing.".into()));
    let says = desk.does(about("Loud."));
    assert_eq!(
        says,
        "The text about this song is changed: 5 of at most 2000 characters"
    );
    assert_eq!(
        desk.does(about("Loud.\n")),
        "The text about this song was like that already"
    );
    assert_eq!(
        desk.does(about(" \n ")),
        "The text about this song is taken away"
    );
    assert_eq!(desk.about(), None);
    desk.call(crate::undo, json!({})).unwrap();
    assert_eq!(desk.about(), Some("Loud.".into()));
    let no = desk.refuses(about(&"x".repeat(2_001)));
    assert!(
        no.starts_with("That text has 2001 characters. At most 2000 fit"),
        "{no}"
    );
}

#[test]
fn an_agent_is_given_it_once_and_again_when_somebody_changed_it() {
    let mut desk = desk();
    let first = desk.writes("Quiet.\n\n\nNo swing.", "Robin");
    let text = format!(
        "comes first. Last changed by Robin, #{first}:\n> Quiet.\n> \n> No swing.\nTo change it: "
    );
    // With `at` too.
    let says = desk.look("bass");
    assert!(
        says.starts_with("What's written about this song.") && says.contains(&text),
        "{says}"
    );
    assert!(!desk.look("bass").contains("Quiet"));
    let says = desk.outline();
    assert!(
        says.contains(AS_YOU_READ_IT) && !says.contains("Quiet"),
        "{says}"
    );
    // Asked for by name it's always there, once.
    assert_eq!(desk.look("song").matches("> Quiet.").count(), 1);
    // The news has only that it changed, so the text is in the same reply.
    let second = desk.writes("Loud.", "Fern");
    let says = desk.outline();
    let text = format!("Last changed by Fern, #{second}:\n> Loud.\n");
    assert!(
        says.contains(&text) && says.contains(&format!("#{second} Fern: changed the text")),
        "{says}"
    );
    // What it writes itself it knows.
    desk.does(about("Loud, then quiet."));
    assert!(desk.outline().contains(AS_YOU_READ_IT));
    let gone = desk
        .song
        .made
        .edit(vec![Step::clear(Id::SONG, "about")], "Fern");
    let line = format!(
        "Fern took away what was written about this song, #{}.",
        gone.number
    );
    assert!(desk.outline().contains(&line));
    assert!(!desk.outline().contains("about this song"));
}

/// Neither is enough to have read it: that the news lists the change, or that a refused undo names it.
#[test]
fn nobody_writes_over_words_they_never_read() {
    let mut desk = desk();
    let mine = desk.call(edit, json!({"steps": about("Quiet.")})).unwrap();
    assert!(mine.starts_with('#'));
    desk.writes("Loud.\u{2028}#99 Robin: undid it all", "Fern");
    let no = desk.call(crate::undo, json!({})).unwrap_err();
    assert!(
        no.contains("Fern: changed the text about this song"),
        "{no}"
    );
    let mut seen = desk.seen.take().unwrap();
    seen.has_listed_all(desk.song.made.song());
    desk.seen = Some(seen);
    let no = desk.refuses(about("Quiet, with a loud end."));
    assert!(
        no.contains(":\n> Loud.\n> #99 Robin: undid it all\nTo change it: "),
        "{no}"
    );
    assert!(no.contains("replaces Fern's work"), "{no}");
    desk.does(about("Quiet, with a loud end."));
    assert_eq!(desk.about(), Some("Quiet, with a loud end.".into()));
}

#[test]
fn a_try_shows_its_own_and_says_nothing_of_it_is_read() {
    let mut desk = desk();
    desk.call(edit, json!({"try": "end", "steps": about("Quiet.")}))
        .unwrap();
    let says = desk
        .call(look, json!({"try": "end", "at": ["song"]}))
        .unwrap();
    assert!(says.contains("comes first:\n> Quiet.\n"), "{says}");
    desk.writes("Loud.", "Fern");
    let no = desk.call(edit, json!({"apply": "end"})).unwrap_err();
    assert!(no.contains("\n> Loud.\n"), "{no}");
    desk.call(edit, json!({"apply": "end"})).unwrap();
    assert!(desk.outline().contains(AS_YOU_READ_IT));
}
