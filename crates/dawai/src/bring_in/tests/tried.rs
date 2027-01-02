//! Sound files in agents' private tries: what stays and what goes, in the song's folder and in memory.
use super::*;
use std::sync::Arc;
use tools::Recording;

/// What a second of sound takes.
const SECOND: u64 = 8 * RATE as u64;

impl Desk {
    #[track_caller]
    fn asks(&mut self, who: &str, fields: Json) -> String {
        let says = self.call_by(who, edit, fields.clone());
        says.unwrap_or_else(|no| panic!("{who} {fields}: {no}"))
    }

    /// Adds these to the try "a" of this agent. The song stays as it is.
    #[track_caller]
    fn tries(&mut self, who: &str, steps: Json) {
        let before = self.records().clone();
        self.asks(who, json!({"try": "a", "steps": steps}));
        assert!(before == *self.records(), "it changed the song");
    }

    fn drops(&mut self, who: &str) {
        self.asks(who, json!({"drop": "a"}));
    }

    /// The sound this agent's tries have, if they have that file.
    fn tried(&mut self, who: &str, file: &str) -> Option<Recording> {
        let tries = self.song().private.get(&Who::new(who));
        tries.and_then(|tries| tries.sound(file)).cloned()
    }

    /// Until everything that was let go of by now is done with. So what's there then stays.
    fn has_let_go(&mut self) {
        let (tell, told) = channel();
        let works = self.song().works().unwrap();
        works.ask(move || tell.send(()).unwrap());
        told.recv_timeout(Duration::from_secs(20)).unwrap();
    }

    /// Undoes something in the song, and then does what dawai does after each call.
    fn undoes(&mut self, fields: Json) {
        self.call(undo, fields).unwrap();
        self.song().read_soon();
    }

    fn newest(&mut self) -> u64 {
        let song = self.song().stage().song();
        song.since(0).next_back().unwrap().number
    }
}

#[test]
fn a_sound_goes_with_the_last_edit_of_the_try_that_has_it() {
    let mut desk = Desk::new();
    let original = desk.wav("hits.wav", &hits());
    let theirs = fs::read(&original).unwrap();
    desk.wav("quiet.wav", &vec![[0.25; 2]; RATE as usize]);
    desk.tries("Juniper", json!([add("hits.wav")]));
    let first = desk.kept();
    assert_eq!((first.len(), desk.memory.used()), (1, SECOND));
    // What plays hasn't got it.
    assert!(desk.song().sound_of(&first[0]).is_err());

    desk.tries(
        "Juniper",
        json!([add("quiet.wav"), {"set": {"hits.slices": "hits"}}]),
    );
    assert_eq!((desk.kept().len(), desk.memory.used()), (2, 2 * SECOND));
    desk.call(undo, json!({"try": "a"})).unwrap();
    desk.is_left(&first, SECOND);
    desk.has_let_go();
    desk.is_left(&first, SECOND);
    desk.call(undo, json!({"try": "a"})).unwrap();
    desk.is_left(&[], 0);

    desk.tries("Juniper", json!([add("hits.wav")]));
    desk.drops("Juniper");
    desk.is_left(&[], 0);

    // A later edit of the try took it away again, so the song gets nothing of it.
    desk.tries("Juniper", json!([add("hits.wav")]));
    desk.tries(
        "Juniper",
        json!([{"remove": "hits"}, {"set": {"song.tempo": 90}}]),
    );
    desk.asks("Juniper", json!({"apply": "a"}));
    desk.is_left(&[], 0);

    // Nor does anything stay when dawai closes.
    desk.tries("Juniper", json!([add("hits.wav")]));
    assert_eq!(desk.kept(), first);
    desk.song.take().unwrap().close().unwrap();
    assert_eq!(desk.kept(), [""; 0]);
    assert!(fs::read(&original).unwrap() == theirs);
}

#[test]
fn a_recording_that_the_song_has_too_stays() {
    let mut desk = Desk::new();
    desk.wav("hits.wav", &hits());
    // Before the try, and after it.
    for is_first in [true, false] {
        desk.opens(1 << 30);
        if is_first {
            desk.does(json!([add("hits.wav")]));
        }
        desk.tries("Juniper", json!([add("hits.wav")]));
        if !is_first {
            desk.does(json!([add("hits.wav")]));
        }
        let kept = desk.kept();
        assert_eq!((kept.len(), desk.memory.used()), (1, SECOND));
        desk.drops("Juniper");
        desk.has_let_go();
        desk.is_left(&kept, SECOND);
        assert!(desk.song().sound_of(&kept[0]).is_ok());

        // Only Undo needs it now, and it stays for that.
        desk.tries("Juniper", json!([add("hits.wav")]));
        desk.undoes(json!({}));
        let undone = desk.newest();
        desk.drops("Juniper");
        desk.has_let_go();
        desk.is_left(&kept, SECOND);
        assert!(desk.memory.spare(&kept[0]).is_some());
        desk.undoes(json!({"change": undone}));
        assert!(desk.sound("hits") == hits());
        desk.undoes(json!({}));
    }
}

#[test]
fn two_agents_tries_share_a_sound_and_the_last_one_lets_it_go() {
    let mut desk = Desk::new();
    desk.wav("hits.wav", &hits());
    for who in ["Juniper", "Moss"] {
        desk.tries(who, json!([add("hits.wav")]));
    }
    let kept = desk.kept();
    assert_eq!((kept.len(), desk.memory.used()), (1, SECOND));
    let both = ["Juniper", "Moss"].map(|who| desk.tried(who, &kept[0]).unwrap().sound);
    assert!(Arc::ptr_eq(&both[0], &both[1]), "it's in memory twice");
    drop(both);
    desk.drops("Juniper");
    desk.has_let_go();
    desk.is_left(&kept, SECOND);
    desk.drops("Moss");
    desk.is_left(&[], 0);

    // One of them puts it in the song, and the other's goes on.
    for who in ["Juniper", "Moss"] {
        desk.tries(who, json!([add("hits.wav")]));
    }
    desk.asks("Juniper", json!({"apply": "a"}));
    let songs = desk.song().sound_of(&kept[0]).unwrap().1;
    let theirs = desk.tried("Moss", &kept[0]).unwrap().sound;
    assert!(Arc::ptr_eq(&songs, &theirs), "it's in memory twice");
    desk.drops("Moss");
    desk.has_let_go();
    desk.is_left(&kept, SECOND);
}

/// dawai was started again after the undo, so the song hasn't read it. Then that's undone while a try has it.
#[test]
fn what_the_song_reads_by_itself_is_the_sound_that_the_try_has() {
    let mut desk = Desk::new();
    desk.wav("hits.wav", &hits());
    desk.does(json!([add("hits.wav")]));
    desk.undoes(json!({}));
    let undone = desk.newest();
    desk.opens(1 << 30);
    assert_eq!(desk.memory.used(), 0);
    desk.tries("Juniper", json!([add("hits.wav")]));
    let kept = desk.kept();
    desk.undoes(json!({"change": undone}));
    assert!(desk.sound("hits") == hits());
    let songs = desk.song().sound_of(&kept[0]).unwrap().1;
    let theirs = desk.tried("Juniper", &kept[0]).unwrap().sound;
    assert!(Arc::ptr_eq(&songs, &theirs), "it's in memory twice");
    drop((songs, theirs));
    desk.drops("Juniper");
    desk.has_let_go();
    desk.is_left(&kept, SECOND);
    assert!(desk.sound("hits") == hits());
}

#[test]
fn tries_can_have_a_quarter_of_the_memory_and_the_song_has_the_rest() {
    // So that's a second and a half.
    let mut desk = Desk::with_room(6 * SECOND);
    desk.wav("hits.wav", &hits());
    desk.wav("other.wav", &vec![[0.25; 2]; RATE as usize]);
    desk.tries("Juniper", json!([add("hits.wav")]));
    let kept = desk.kept();
    for who in ["Juniper", "Moss"] {
        let other = json!({"try": "b", "steps": [add("other.wav")]});
        let no = desk.call_by(who, edit, other).expect_err("it's full");
        let says = "The sounds of this edit need 1 MB, and there's room for 0 MB more in private tries. All tries together can have 0 MB";
        assert!(no.starts_with(says), "{no}");
        // Nobody is told who has what in a try.
        assert!(who == "Juniper" || !no.contains("Juniper"), "{no}");
        desk.is_left(&kept, SECOND);
    }
    // The same sound takes no more.
    desk.tries("Moss", json!([add("hits.wav")]));
    // A plain edit still has room, and what the song has too isn't counted for the tries.
    desk.does(json!([add("other.wav")]));
    desk.tries("Juniper", json!([add("other.wav")]));
    assert_eq!(desk.memory.used(), 2 * SECOND);
}
