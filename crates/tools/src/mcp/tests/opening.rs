//! A `play` while the sound device is still being opened.
use super::*;
use std::sync::atomic::Ordering::Relaxed;

#[test]
fn a_play_waits_for_the_sound_device_and_holds_nobody_up() {
    let (desk, stand) = desk();
    let (said, _) = look(&desk, json!({}));
    assert!(said.starts_with("You are "), "{said}");
    let me = stand.lock().unwrap().people[0].name.clone();
    // It opens at the third time of asking. By then the song has been free each time, and still stood still.
    let asked = Arc::new(AtomicUsize::new(0));
    let (counts, song) = (asked.clone(), Arc::downgrade(&stand));
    stand.lock().unwrap().opens = Some(Arc::new(move || {
        let song = song.upgrade().unwrap();
        let mut song = song.try_lock().expect("nobody has the song meanwhile");
        assert!(!song.stage.is_playing());
        let opens = counts.fetch_add(1, Relaxed) < 2;
        if !opens {
            song.opens = None;
        }
        opens
    }));
    // What doesn't play doesn't wait.
    let stop = json!({"me": me, "do": [{"stop": true}]});
    let (said, is_error) = call(&desk, "cue", stop);
    assert!(!is_error, "{said}");
    assert_eq!(asked.load(Relaxed), 0);

    let play = json!({"me": me, "do": [{"play": true}]});
    let (said, is_error) = call(&desk, "cue", play);
    assert!(!is_error, "{said}");
    assert!(said.contains("It plays from 1|1"), "{said}");
    assert_eq!(asked.load(Relaxed), 3);
    assert!(stand.lock().unwrap().stage.is_playing());
}
