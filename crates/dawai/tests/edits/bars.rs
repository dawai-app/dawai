//! Bars put in or taken out, on the real nodes: what's said of fills and players.
use super::*;

/// The second part of a clip that's cut is named by its id.
fn no_new_id(text: &str) -> String {
    let words = text.split(' ').map(|word| {
        let is_id = word.parse::<Id>().is_ok();
        if is_id { "c" } else { word }
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Drums with a clip that has a player on it, and a Stutter that's held in bar 2, in bars 4-5 and in bar 7.
fn fills() -> Desk {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Kick", "to": "drums", "set": {"until": "The end"},
         "inside": [{"is": "kick", "name": "Body"}]},
        {"add": "node", "is": "stutter", "name": "Stutter", "to": "drums"},
        {"add": "clip", "to": "drums", "name": "Four", "at": "1|1", "loop": "1 bar", "for": "8 bars",
         "notes": "1|1 C2 .25 v110"}
    ]));
    desk.does(json!([
        {"add": "player", "name": "gaps", "to": "drums/Four",
         "code": "function loop({notes}) { return notes }"},
    ]));
    desk.does(json!([
        {"curve": "drums/stutter.hold",
         "are": "1|1 off\n2|1 on\n3|1 off\n4|1 on\n6|1 off\n7|1 on\n8|1 off"},
    ]));
    desk
}

#[test]
fn added_bars_say_which_fills_were_cut_and_which_players_stayed() {
    let mut desk = fills();
    let says = desk.does(json!([{"add": "bars", "at": "5|1", "for": "2 bars"}]));
    assert_eq!(
        no_new_id(&says),
        "Added 2 empty bars at bar 5. What was at bar 5 is at bar 7 now, and everything after it is 2 bars later too\n\
         Drums/Four is two now: it goes to 5|1, and c goes on at 7|1\n\
         Its player gaps stays with the first\n\
         The automation of Drums/Stutter.hold was cut at bar 5"
    );
}

#[test]
fn removed_bars_say_which_fills_went_and_which_were_cut() {
    let mut desk = fills();
    let says = desk.does(json!([{"remove": "bars", "bars": "5-7"}]));
    assert_eq!(
        no_new_id(&says),
        "Removed bars 5-7. What was at bar 8 is at bar 5 now, and everything after it is 3 bars earlier too\n\
         Drums/Four is two now: it goes to 5|1, and c goes on at 5|1\n\
         Its player gaps stays with the first\n\
         The automation of Drums/Stutter.hold was cut at bar 5\n\
         The automation of Drums/Stutter.hold in bar 7 is gone"
    );
}
