//! Clips with the same notes: they stand there once, and the others say whose they have.
use super::*;

const PITCHES: [i64; 4] = [36, 36, 43, 36];

/// A bass with a clip of the same four notes at each of these bars, one bar long each.
fn copies(bars: &[u32]) -> (Made, Vec<Id>) {
    let mut made = Made::new();
    let bass = made.track("Bass", 1.0);
    made.bass(bass);
    let clips = bars.iter().map(|bar| {
        let at = f64::from(bar - 1) * 4.0;
        let clip = made.clip(bass, "Loop", at, 4.0, 4.0);
        let four = PITCHES.iter().enumerate();
        notes(
            &mut made,
            clip,
            four.map(|(beat, pitch)| (beat as f64, *pitch)),
        );
        clip
    });
    let clips = clips.collect();
    (made, clips)
}

/// In one edit: one by one, this many would take long.
fn notes(made: &mut Made, clip: Id, notes: impl Iterator<Item = (f64, i64)>) {
    let steps = notes.map(|(at, pitch)| {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
        let fields = [
            ("in", clip.into()),
            ("at", quarters(at)),
            ("pitch", pitch.into()),
            ("len", quarters(0.5)),
            ("vel", 96i64.into()),
        ];
        Step::make(id, fields)
    });
    let steps = steps.collect();
    made.edit(steps, "Robin");
}

fn note_lines(reply: &str) -> usize {
    let is_note = |line: &&str| line.contains('|') && line.ends_with(" v96");
    reply.lines().filter(is_note).count()
}

fn notes_of(made: &Made, clip: Id) -> Vec<Id> {
    made.song().records().naming_of(clip, Kind::Note).collect()
}

fn unseen(made: &Made, seen: &Seen, clip: Id) -> usize {
    let me = who("me");
    let notes = notes_of(made, clip).into_iter();
    let unseen = |id: &Id| seen.unseen(made.song(), &me, *id, "pitch").is_some();
    notes.filter(unseen).count()
}

#[test]
fn five_copies_of_a_clip_give_its_notes_once() {
    let (made, clips) = copies(&[1, 2, 3, 4, 5]);
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &["Bass"], None).unwrap();
    assert_eq!(note_lines(&reply), 4, "{reply}");
    let same = format!("It has the same 4 notes as Bass@1 ({}) above", clips[0]);
    assert_eq!(reply.matches(&same).count(), 4, "{reply}");
    // Each has its own line, and all of its notes count as read.
    for (n, clip) in clips.iter().enumerate() {
        assert!(reply.contains(&format!("({clip}), a clip on Bass at {}|1", n + 1)));
        assert_eq!(unseen(&made, &seen, *clip), 0, "{reply}");
        assert!(seen.unseen_in(made.song(), &who("me"), *clip).is_none());
    }
}

#[test]
fn what_differs_is_told_apart() {
    let (mut made, clips) = copies(&[1, 2, 3, 4, 5]);
    // One note louder, a longer loop, and another signature. The fourth only starts later in its loop.
    let note = notes_of(&made, clips[1])[2];
    made.set(note, "vel", 97i64, "Robin");
    made.set(clips[2], "loop", quarters(8.0), "Robin");
    made.set(clips[3], "from", quarters(1.0), "Robin");
    let three_four = [
        ("at", quarters(16.0)),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    made.make(Kind::Signature, three_four);
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &["Bass"], None).unwrap();
    assert_eq!(reply.matches("It has the same").count(), 1, "{reply}");
    assert_eq!(note_lines(&reply), 4 + 3 + 4 + 4, "{reply}");
    assert!(reply.contains("v97"), "{reply}");
    let fourth = reply
        .lines()
        .find(|line| line.contains("starts 1 beat into that"));
    let fourth = fourth.unwrap();
    assert!(
        fourth.contains("It has the same 4 notes as Bass@1"),
        "{reply}"
    );
    assert!(clips.iter().all(|clip| unseen(&made, &seen, *clip) == 0));
}

#[test]
fn with_bars_it_is_the_whole_clip_that_has_to_be_the_same() {
    let (mut made, clips) = copies(&[1, 2, 3]);
    for clip in &clips {
        made.set(*clip, "loop", quarters(8.0), "Robin");
        notes(&mut made, *clip, [(4.0, 48)].into_iter());
    }
    notes(&mut made, clips[2], [(5.0, 50)].into_iter());
    let names: Vec<String> = clips.iter().map(Id::to_string).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &names, Some("1")).unwrap();
    // The third is the same in bar 1, and not after it.
    assert_eq!(note_lines(&reply), 8, "{reply}");
    let same = "It has the same 5 notes as Bass@1";
    assert!(reply.contains(same), "{reply}");
    assert!(reply.contains("above, 4 of them in bars 1"), "{reply}");
    assert_eq!(unseen(&made, &seen, clips[1]), 1, "{reply}");
}

/// So many copies that not all of their lines fit, after notes that do.
#[test]
fn a_copy_that_a_cut_reply_left_out_is_not_seen() {
    let bars: Vec<u32> = (1..=80).collect();
    let (made, clips) = copies(&bars);
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &["Bass"], None).unwrap();
    assert!(reply.contains("\nCut here, "), "{reply}");
    let said = reply.matches("It has the same 4 notes").count();
    assert!((1..79).contains(&said), "{said}: {reply}");
    let read = clips
        .iter()
        .filter(|clip| unseen(&made, &seen, **clip) == 0);
    assert_eq!(read.count(), said + 1, "{reply}");
    let half = |clip: &Id| ![0, 4].contains(&unseen(&made, &seen, *clip));
    assert!(!clips.iter().any(half), "{reply}");
}

/// The reply ends among the first clip's notes, so it never says that the other has them too.
#[test]
fn notes_that_a_cut_reply_left_out_are_not_seen_in_a_copy() {
    let (mut made, clips) = copies(&[1, 2]);
    for clip in &clips {
        let many = (0..600).map(|n| (f64::from(n) / 200.0, 60));
        notes(&mut made, *clip, many);
    }
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &["Bass"], None).unwrap();
    assert!(reply.contains("\nCut here, "), "{reply}");
    assert!(!reply.contains("It has the same"), "{reply}");
    assert!(unseen(&made, &seen, clips[0]) > 0);
    assert_eq!(unseen(&made, &seen, clips[1]), 604, "{reply}");
}
