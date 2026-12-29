//! Racks: made, seen, given a knob, switched off, copied, moved and taken away again.
use super::*;

fn has(says: &str, line: &str) {
    let found = no_ids(says).lines().any(|one| one.trim() == line);
    assert!(found, "{line}: {says}");
}

/// A filter and a drive on Bass, after its box, in the rack Growl with a knob for both.
fn growl() -> Pretend {
    let mut desk = desk();
    desk.does(json!([
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass"},
        {"add": "node", "is": "drive", "to": "bass"}
    ]));
    desk.does(json!([{"group": ["bass/tone", "bass/drive"], "name": "Growl"}]));
    desk.does(json!([
        {"add": "macro", "name": "Dirt", "to": "bass/growl"},
        {"connect": "bass/dirt", "to": "bass/tone.cutoff", "by": 24},
        {"connect": "bass/dirt", "to": "bass/drive.amount", "by": 12}
    ]));
    desk
}

#[test]
fn a_rack_is_made_turned_and_seen() {
    let mut desk = growl();
    let says = desk.does(json!([{"set": {"bass/dirt": "40 %", "bass/dirt.pinned": true}}]));
    has(&says, "Bass/Dirt is 40 %. It was 0 %");
    has(&says, "Bass/Dirt.pinned is on. It was off");

    let track = desk.look("bass");
    has(&track, "Sound: Voice → rack Growl [Tone → Drive] → level");
    has(&track, "Rack Growl: knobs Dirt 40 %, pinned");
    let rack = desk.look("bass/growl");
    has(&rack, "In it: Tone, Drive, Dirt");
    assert!(
        no_ids(&rack).contains("Knob Dirt 40 %, moves Bass/Tone.cutoff"),
        "{rack}"
    );
    // What's in it keeps its name.
    let says = desk.does(json!([{"set": {"bass/tone.cutoff": "500 Hz"}}]));
    assert!(says.starts_with("Bass/Tone.cutoff is 500 Hz"), "{says}");

    // Off, the rack says so, and so does what's in it.
    desk.does(json!([{"set": {"bass/growl.on": "off"}}]));
    let track = desk.look("bass");
    assert!(track.contains(", switched off) [Tone ("), "{track}");
    let tone = desk.look("bass/tone");
    assert!(tone.contains("off with its rack"), "{tone}");
    desk.does(json!([{"set": {"bass/growl.on": "on"}}]));
    assert!(!desk.look("bass").contains("switched off"));
}

#[test]
fn a_device_goes_into_a_rack_and_out_of_it() {
    let mut desk = growl();
    let says = desk.does(json!([{"add": "node", "is": "compressor", "to": "bass/growl"}]));
    has(
        &says,
        "Sound: Voice → rack Growl [Tone → Drive → Compressor] → level",
    );
    let says = desk.does(json!([{"move": "bass/compressor", "after": "bass/growl"}]));
    has(
        &says,
        "Sound: Voice → rack Growl [Tone → Drive] → Compressor → level",
    );
    // The last thing in a rack takes the rack along.
    let says = desk.does(json!([{"remove": "bass/tone"}]));
    assert!(!says.contains("so it's gone too"), "{says}");
}

#[test]
fn a_rack_is_copied_moved_ungrouped_and_removed() {
    let mut desk = growl();
    let says = desk.does(json!([{"copy": "bass/growl", "to": "pads"}]));
    assert!(
        no_ids(&says).contains("Added Pads/Growl, a copy of Bass/Growl"),
        "{says}"
    );
    // Its knob moves the copy's own devices.
    has(&desk.look("pads"), "Rack Growl: knobs Dirt 0 %");

    let says = desk.does(json!([{"move": "pads/growl", "to": "reverb", "name": "Room"}]));
    assert!(
        no_ids(&says).contains("Moved Pads/Growl to Reverb/Room"),
        "{says}"
    );

    let says = desk.does(json!([{"remove": "reverb/room"}]));
    assert!(
        no_ids(&says).starts_with("Removed the rack Reverb/Room, and with it "),
        "{says}"
    );

    let says = desk.does(json!([{"ungroup": "bass/growl"}]));
    assert!(
        no_ids(&says).contains("Still on the track: the macro Dirt"),
        "{says}"
    );
    assert!(!desk.look("bass").contains("rack"));
}

#[test]
fn what_cannot_be_done_with_a_rack_is_said() {
    let mut desk = growl();
    let no = desk.refuses(json!([{"ungroup": "bass/tone"}]));
    assert!(no.starts_with("Bass/Tone isn't a rack."), "{no}");
    let no = desk.refuses(json!([{"group": ["bass/tone", "energy"], "name": "Other"}]));
    assert!(no.contains("rack"), "{no}");
    let no = desk.refuses(json!([{"move": "bass/growl"}]));
    assert!(no.starts_with("Say where Bass/Growl goes."), "{no}");
    let no = desk.refuses(json!([{"connect": "bass/dirt", "to": "bass.level", "by": 3}]));
    assert!(no.contains("rack"), "{no}");
}

/// #1953: the refusal says it's the switch that can't, and what it points to is taken as it's said.
#[test]
fn a_curve_on_the_switch_is_refused_and_points_to_the_mix() {
    let mut desk = growl();
    let mut no = |of: &str| {
        let says = desk.refuses(json!([{"curve": of, "are": "1|1 off\n9|1 on"}]));
        no_ids(&says)
    };
    let says = no("bass/drive.on");
    assert!(
        says.contains("The switch Bass/Drive.on can't have a curve")
            && says.contains("Draw Bass/Drive.mix instead: at 0 %")
            && says.contains("still through Bass/Drive.level"),
        "{says}"
    );
    let says = no("bass/growl.on");
    assert!(
        says.contains("The switch Bass/Growl.on can't have a curve")
            && says.contains("Draw Bass/Drive.mix instead")
            && says.contains("Bass/Tone has no mix"),
        "{says}"
    );
    let says = no("bass/tone.on");
    assert!(
        says.contains("Bass/Tone has no mix. These can have a curve: Bass/Tone.kind"),
        "{says}"
    );

    // Two mixes, one knob of the rack.
    desk.does(json!([{"add": "node", "is": "echo", "to": "bass/growl"}]));
    let says = desk.refuses(json!([{"curve": "bass/growl.on", "are": ""}]));
    assert!(says.contains("connect a macro of the rack"), "{says}");
    desk.does(json!([
        {"set": {"bass/drive.mix": "0 %", "bass/echo.mix": "0 %"}},
        {"connect": "bass/dirt", "to": "bass/drive.mix", "by": "+100 %"},
        {"connect": "bass/dirt", "to": "bass/echo.mix", "by": "+30 %"},
        {"curve": "bass/dirt", "are": "1|1 0 % hold\n9|1 100 %"}
    ]));
}
