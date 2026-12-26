//! That the Mac can't keep up with the song, as an agent reads it.
use super::*;
use crate::{Busy, HowBusy};

#[test]
fn it_stands_right_after_whether_its_playing_in_one_of_three_sentences() {
    let Small { made, bass, .. } = small();
    let says = |how, tracks: &[Id]| {
        let room = Room {
            cant_save: None,
            busy: Some(Busy {
                how,
                tracks: tracks.to_vec(),
            }),
            tries: None,
            stage: &made.stage,
            is_playing: true,
            is_silent: false,
            volume: None,
            would_be_heard: false,
            while_playing: true,
            failed: &[],
            chosen: None,
            not_loaded: &[],
            at: made.stage.now().song,
            heard_up_to: made.stage.now().running,
            unheard: &[],
            here: &[],
            name_of: &name_of,
        };
        let mut seen = Seen::from_now(made.song());
        let text = read(&room, &who("me"), &mut seen, &Asked::default()).unwrap();
        let mut lines = text.lines().skip_while(|line| !line.starts_with("Playing"));
        lines.nth(1).unwrap().to_string()
    };
    let gone = Id::new(Kind::Track, 999);
    for (how, tracks, wanted) in [
        (
            HowBusy::Nearly,
            &[bass, gone, Id::MAIN][..],
            "This Mac can hardly keep up with the song. Bass and Master use the most. If more is added, the sound may break up.",
        ),
        (
            HowBusy::Breaking,
            &[bass],
            "The sound is breaking up, because this Mac can't keep up with the song. Bass uses the most. Tell the person, and offer to switch off an effect or take out a track: that uses less.",
        ),
        (
            HowBusy::Breaking,
            &[],
            "The sound is breaking up, because this Mac can't keep up with the song. Tell the person, and offer to switch off an effect or take out a track: that uses less.",
        ),
        (
            HowBusy::NotTheSong,
            &[],
            "The sound is breaking up, but not because of the song: it uses less than half of what this Mac can give it. Tell the person that another app may be the cause. Don't change the song because of it.",
        ),
    ] {
        assert_eq!(says(how, tracks), wanted);
    }
}
